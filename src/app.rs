//! The glue between the platform shell and the pure parts: the shell reports what happened as an
//! `Event`, the app answers with `Effect`s, and draws from `preview` and `expanded`.
//! All times are ms on one monotonic clock; positions are logical px of the monitor.

use crate::consts::*;
use crate::core::{self, Countdown, Id, Kind, Msg, Repeat, State};
use crate::geometry::{self, Anchor, Edge, Place, Rect, Screen, Size};
use crate::panel::{Ctx, PanelSM};
use crate::picker::{Key, Out, Picker};
use crate::view::{self, Bell, Col, Hit, Ink, Main, Other, RingKind, Tone, Tools};

pub use crate::panel::Vis;

const DAY_MS: i64 = 86_400_000;
const CARET_HALF_MS: i64 = 500;
/// Upper bound for durations read from a file.
const MAX_TOTAL_MS: i64 = 7 * DAY_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Preview,
    Expanded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// `None`: the position is unknown (locked PC, display off).
    Pointer { pos: Option<(f32, f32)>, buttons: bool },
    /// A button went down on something of the panel.
    Press(Hit),
    Click(Hit),
    /// Notches: positive = the wheel turned up (away from the user).
    Wheel(Hit, f32),
    /// The pointer is `dy` px (down is positive) from where it pressed on a reel.
    DragReel { col: Col, dy: f32, done: bool },
    /// A button went down outside the panel's windows.
    OutsidePress,
    Key(Key),
    /// The app lost the keyboard focus to another window.
    FocusLost,
    Tick,
    Front { blocked: bool, exclusive: bool, covered: bool },
    Screen { w: f32, h: f32 },
    /// The PC's clock was set: countdowns keep running, only clock times and the saved file follow it.
    Clock { wall_ms: i64 },
    /// The tray or a second start asks for the panel.
    Call,
    /// The global hotkey toggles the panel between hidden and shown.
    Toggle,
    SetPinned(bool),
    SetGamesOnce(bool),
    /// The user drags the panel by hand.
    PanelDragged(bool),
    /// The Preview rectangle where the drag ended.
    Dropped(Rect),
    /// A frame of the reel animation, `dt` ms after the previous one.
    Animate(f32),
    /// What the pointer is over inside Expanded.
    Hover(Option<Hit>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Show { card: Card, from_edge: bool },
    Hide,
    Redraw,
    /// One chime, now.
    Chime { volume: u8 },
    /// The sound that rings until it is stopped; `None` stops it. Sent only when its value changes.
    Alarm { volume: Option<u8> },
    /// The test of the shown countdown's sound: the chime once, or beeps for a short while.
    Test { volume: u8, nonstop: bool },
    StopTest,
    /// A sounding test goes on at this level.
    Level(u8),
    TakeKeyboard,
    /// `return_focus` is false when the user clicked into another window.
    GiveKeyboard { return_focus: bool },
    Save,
    KeepAwake(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Big,
    Sub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkTone {
    Normal,
    Paused,
    Finished,
}

/// Chooses the ink of a Preview line; it knows the background.
pub type Inks<'a> = &'a dyn Fn(Line, InkTone) -> Ink;

// ---- saved state ----

#[derive(Clone, Debug, PartialEq)]
pub struct SavedCd {
    pub kind: Kind,
    pub base: i64,
    pub total_ms: i64,
    pub left_ms: i64,
    /// Wall time in ms since 1970.
    pub deadline_wall: i64,
    pub ended_wall: i64,
    pub ack: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub place: Place,
    pub pinned: bool,
    pub vol: [i64; 2],
    pub muted: [bool; 2],
    pub armed: [i64; 2],
    pub cd: [SavedCd; 2],
    pub nonstop: [bool; 2],
    pub games_once: bool,
}

impl SavedCd {
    fn idle(armed: i64) -> SavedCd {
        SavedCd { kind: Kind::Idle, base: armed, total_ms: armed * 1000, left_ms: 0, deadline_wall: 0, ended_wall: 0, ack: false }
    }
}

impl Default for Saved {
    fn default() -> Saved {
        Saved {
            place: Place::default(),
            pinned: false,
            vol: [VOLUME_DEF; 2],
            muted: [false; 2],
            armed: [DEF_MAIN_SECS, DEF_SECOND_SECS],
            cd: [SavedCd::idle(DEF_MAIN_SECS), SavedCd::idle(DEF_SECOND_SECS)],
            nonstop: [false; 2],
            games_once: true,
        }
    }
}

const NAMES: [&str; 2] = ["main", "second"];

fn edge_name(e: Edge) -> &'static str {
    match e {
        Edge::Bottom => "bottom",
        Edge::Top => "top",
        Edge::Left => "left",
        Edge::Right => "right",
    }
}

fn anchor_name(a: Anchor) -> &'static str {
    match a {
        Anchor::Start => "start",
        Anchor::Center => "center",
        Anchor::End => "end",
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Idle => "idle",
        Kind::Running => "running",
        Kind::Paused => "paused",
        Kind::Finished => "finished",
    }
}

fn parse_edge(v: &str) -> Option<Edge> {
    [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].into_iter().find(|e| edge_name(*e) == v)
}

fn parse_anchor(v: &str) -> Option<Anchor> {
    [Anchor::Start, Anchor::Center, Anchor::End].into_iter().find(|a| anchor_name(*a) == v)
}

fn parse_kind(v: &str) -> Option<Kind> {
    [Kind::Idle, Kind::Running, Kind::Paused, Kind::Finished].into_iter().find(|k| kind_name(*k) == v)
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_int(v: &str, lo: i64, hi: i64) -> Option<i64> {
    v.parse::<i64>().ok().map(|n| n.clamp(lo, hi))
}

impl Saved {
    pub fn to_text(&self) -> String {
        let mut t = String::new();
        let mut line = |k: &str, v: String| t.push_str(&format!("{k} = {v}\n"));
        line("edge", edge_name(self.place.edge).into());
        line("anchor", anchor_name(self.place.anchor).into());
        line("offset", self.place.offset.to_string());
        line("pinned", self.pinned.to_string());
        line("games_once", self.games_once.to_string());
        for i in 0..2 {
            let n = NAMES[i];
            let c = &self.cd[i];
            line(&format!("{n}_volume"), self.vol[i].to_string());
            line(&format!("{n}_muted"), self.muted[i].to_string());
            line(&format!("{n}_nonstop"), self.nonstop[i].to_string());
            line(&format!("{n}_armed"), self.armed[i].to_string());
            line(&format!("{n}_kind"), kind_name(c.kind).into());
            line(&format!("{n}_base"), c.base.to_string());
            line(&format!("{n}_total_ms"), c.total_ms.to_string());
            line(&format!("{n}_left_ms"), c.left_ms.to_string());
            line(&format!("{n}_deadline"), c.deadline_wall.to_string());
            line(&format!("{n}_ended_at"), c.ended_wall.to_string());
            line(&format!("{n}_ack"), c.ack.to_string());
        }
        t
    }

    /// Never fails: an unknown key or a broken value is ignored and the default stays.
    pub fn from_text(text: &str) -> Saved {
        let mut s = Saved::default();
        for raw in text.lines() {
            if let Some((k, v)) = raw.split_once('=') {
                s.set(k.trim(), v.trim());
            }
        }
        for i in 0..2 {
            if s.cd[i].base < 1 {
                s.cd[i].base = s.armed[i];
            }
        }
        s
    }

    fn set(&mut self, key: &str, v: &str) {
        match key {
            "edge" => self.place.edge = parse_edge(v).unwrap_or(self.place.edge),
            "anchor" => self.place.anchor = parse_anchor(v).unwrap_or(self.place.anchor),
            "offset" => {
                if let Some(o) = v.parse::<f32>().ok().filter(|o| o.is_finite()) {
                    self.place.offset = o.clamp(0.0, 20_000.0);
                }
            }
            "pinned" => self.pinned = parse_bool(v).unwrap_or(self.pinned),
            "games_once" => self.games_once = parse_bool(v).unwrap_or(self.games_once),
            _ => {
                let named = key.split_once('_').and_then(|(n, f)| NAMES.iter().position(|x| *x == n).map(|i| (i, f)));
                if let Some((i, field)) = named {
                    self.set_countdown(i, field, v);
                }
            }
        }
    }

    fn set_countdown(&mut self, i: usize, field: &str, v: &str) {
        let c = &mut self.cd[i];
        match field {
            "volume" => self.vol[i] = parse_int(v, 0, 100).unwrap_or(self.vol[i]),
            "muted" => self.muted[i] = parse_bool(v).unwrap_or(self.muted[i]),
            "nonstop" => self.nonstop[i] = parse_bool(v).unwrap_or(self.nonstop[i]),
            "armed" => self.armed[i] = parse_int(v, 0, MAX_SECS).unwrap_or(self.armed[i]),
            "kind" => c.kind = parse_kind(v).unwrap_or(c.kind),
            "base" => c.base = parse_int(v, 0, MAX_SECS).unwrap_or(c.base),
            "total_ms" => c.total_ms = parse_int(v, 0, MAX_TOTAL_MS).unwrap_or(c.total_ms),
            "left_ms" => c.left_ms = parse_int(v, 0, MAX_TOTAL_MS).unwrap_or(c.left_ms),
            "deadline" => c.deadline_wall = parse_int(v, 0, i64::MAX / 4).unwrap_or(c.deadline_wall),
            "ended_at" => c.ended_wall = parse_int(v, 0, i64::MAX / 4).unwrap_or(c.ended_wall),
            "ack" => c.ack = parse_bool(v).unwrap_or(c.ack),
            _ => {}
        }
    }
}

/// The countdown as it was saved, on the monotonic clock. Also tells whether it ended while the app was off.
fn load_countdown(armed: i64, sc: &SavedCd, now: i64, wall_ms: i64) -> (Countdown, bool) {
    let mut c = Countdown::idle(armed);
    c.base = sc.base;
    c.total_ms = sc.total_ms;
    c.ack = sc.ack;
    match sc.kind {
        Kind::Running if sc.deadline_wall > wall_ms => {
            c.kind = Kind::Running;
            c.deadline = now + (sc.deadline_wall - wall_ms);
        }
        Kind::Running if sc.deadline_wall > 0 => {
            c.kind = Kind::Finished;
            c.ack = false;
            c.ended_at = now - (wall_ms - sc.deadline_wall);
            return (c, true);
        }
        Kind::Paused if sc.left_ms > 0 => {
            c.kind = Kind::Paused;
            c.left_ms = sc.left_ms;
        }
        Kind::Finished => {
            c.kind = Kind::Finished;
            c.ended_at = now - (wall_ms - sc.ended_wall).max(0);
        }
        _ => {}
    }
    (c, false)
}

fn save_countdown(c: &Countdown, now: i64, wall_ms: i64) -> SavedCd {
    let wall = |t: i64| (wall_ms + (t - now)).max(0);
    SavedCd {
        kind: c.kind,
        base: c.base,
        total_ms: c.total_ms,
        left_ms: c.left_ms,
        deadline_wall: if c.kind == Kind::Running { wall(c.deadline) } else { 0 },
        ended_wall: if c.kind == Kind::Finished { wall(c.ended_at) } else { 0 },
        ack: c.ack,
    }
}

// ---- the app ----

#[derive(Clone, Copy, Default)]
struct Front {
    blocked: bool,
    exclusive: bool,
    covered: bool,
}

/// What the saved file holds; a change of it asks for a save.
#[derive(PartialEq)]
struct Persisted {
    cd: [Countdown; 2],
    vol: [i64; 2],
    muted: [bool; 2],
    nonstop: [bool; 2],
    games_once: bool,
    pinned: bool,
    place: Place,
}

/// The row of the bell: the test and mode buttons and the level, which show while the pointer is near the bell.
#[derive(Clone, Copy, Default)]
struct Row {
    open: bool,
    /// The countdown the row was opened for.
    view: Option<Id>,
    leave_at: Option<i64>,
    from: f32,
    to: f32,
    at: i64,
    fading: bool,
}

impl Row {
    fn alpha(&self, now: i64) -> f32 {
        let t = ((now - self.at) as f32 / ROW_FADE_MS as f32).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * t
    }

    fn set(&mut self, open: bool, now: i64, instant: bool) {
        let from = self.alpha(now);
        let to = if open { 1.0 } else { 0.0 };
        *self = Row { open, view: self.view, leave_at: None, from: if instant { to } else { from }, to, at: now, fading: !instant && from != to };
    }
}

pub struct App {
    core: State,
    sm: PanelSM,
    picker: Picker,
    place: Place,
    screen: Screen,
    /// The countdown that Expanded shows.
    view: Id,
    guard_until: i64,
    row: Row,
    /// When the sound of a test ends by itself.
    test_until: Option<i64>,
    /// The alarm volume the shell was last told about.
    alarm_sent: Option<u8>,
    pointer: Option<(f32, f32)>,
    buttons: bool,
    pressed: bool,
    front: Front,
    panel_drag: bool,
    hover: Option<Hit>,
    mix_from: f32,
    mix_to: f32,
    mix_at: i64,
    caret_from: i64,
    /// `now + wall_offset` is the wall clock; only its minutes are used.
    wall_offset: i64,
    boot_waiting: bool,
    boot_rang: Vec<Id>,
    keep_awake: bool,
    keyboard: bool,
    return_focus: bool,
    dirty: bool,
}

fn fmt(sec: i64) -> String {
    let (h, m, s) = (sec / 3600, sec / 60 % 60, sec % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

fn clock(ms_of_day: i64) -> String {
    let t = ms_of_day.rem_euclid(DAY_MS) / 60_000;
    format!("{:02}:{:02}", t / 60, t % 60)
}

fn tone(c: &Countdown) -> Tone {
    match c.kind {
        Kind::Finished => Tone::Red,
        Kind::Paused => Tone::Dim,
        _ => Tone::Normal,
    }
}

fn ink_tone(c: &Countdown) -> InkTone {
    match c.kind {
        Kind::Finished => InkTone::Finished,
        Kind::Paused => InkTone::Paused,
        _ => InkTone::Normal,
    }
}

/// When the whole seconds shown of a running countdown next change.
fn next_second_change(c: &Countdown, now: i64) -> Option<i64> {
    let left = c.deadline - now;
    if c.kind != Kind::Running || left <= 0 {
        return None;
    }
    let shown = (left + 999) / 1000;
    Some(now + left - (shown - 1) * 1000)
}

impl App {
    pub fn new(saved: Saved, now: i64, wall_ms: i64) -> App {
        let mut core = State::default();
        let mut boot_rang = Vec::new();
        for id in Id::ALL {
            let i = id.index();
            let (c, passed) = load_countdown(saved.armed[i], &saved.cd[i], now, wall_ms);
            core.cd[i] = c;
            if passed {
                boot_rang.push(id);
            }
        }
        core.vol = saved.vol;
        core.muted = saved.muted;
        core.pinned = saved.pinned;
        core.nonstop = saved.nonstop;
        core.games_once = saved.games_once;
        let boot_waiting = !core::waiting_ids(&core).is_empty();
        if boot_waiting {
            core.repeat = Some(Repeat { n: 0, next: now + REPEAT_MS, gap: REPEAT_MS });
        }
        App {
            core,
            sm: PanelSM::default(),
            picker: Picker::default(),
            place: saved.place,
            screen: Screen { w: 1920.0, h: 1080.0 },
            view: Id::Main,
            guard_until: 0,
            row: Row::default(),
            test_until: None,
            alarm_sent: None,
            pointer: None,
            buttons: false,
            pressed: false,
            front: Front::default(),
            panel_drag: false,
            hover: None,
            mix_from: 0.0,
            mix_to: 0.0,
            mix_at: 0,
            caret_from: 0,
            wall_offset: wall_ms - now,
            boot_waiting,
            boot_rang,
            keep_awake: false,
            keyboard: false,
            return_focus: true,
            dirty: false,
        }
    }

    pub fn saved(&self, now: i64, wall_ms: i64) -> Saved {
        let cd = |i: usize| save_countdown(&self.core.cd[i], now, wall_ms);
        Saved {
            place: self.place,
            pinned: self.core.pinned,
            vol: self.core.vol,
            muted: self.core.muted,
            armed: [self.core.cd[0].armed, self.core.cd[1].armed],
            cd: [cd(0), cd(1)],
            nonstop: self.core.nonstop,
            games_once: self.core.games_once,
        }
    }

    pub fn vis(&self) -> Vis {
        self.sm.vis
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn state(&self) -> &State {
        &self.core
    }

    /// The Preview and Expanded rectangles at the current place.
    pub fn rects(&self) -> (Rect, Rect) {
        let preview = geometry::rect(&self.place, Size::preview(self.lines()), self.screen);
        (preview, geometry::rect(&self.place, Size::expanded(), self.screen))
    }

    /// False for a pinned or waiting Preview with nothing to wait for: the shell can stop polling the pointer.
    pub fn needs_pointer(&self) -> bool {
        self.sm.needs_pointer(&self.ctx())
    }

    /// True while a reel is still turning: the shell sends `Animate` frames.
    pub fn animating(&self) -> bool {
        self.picker.animating() || self.row.fading
    }

    // ---- what to draw ----

    /// What Preview shows, the most urgent first: finished ones, then running and paused by the time left.
    fn preview_ids(&self, now: i64) -> Vec<Id> {
        let mut act: Vec<Id> = Id::ALL.into_iter().filter(|i| core::active(self.core.get(*i))).collect();
        act.sort_by_key(|i| core::remaining(self.core.get(*i), now));
        let mut ids = core::finished_ids(&self.core);
        ids.extend(act);
        ids
    }

    /// Number of lines of Preview.
    fn lines(&self) -> usize {
        self.core.cd.iter().filter(|c| c.kind != Kind::Idle).count()
    }

    pub fn preview(&self, local_ms_of_day: i64, now: i64, inks: Inks) -> view::Preview {
        let ids = self.preview_ids(now);
        let line = |id: Id, which: Line| {
            let c = self.core.get(id);
            (fmt(core::remaining(c, now)), inks(which, ink_tone(c)))
        };
        match ids.as_slice() {
            [] => view::Preview { big: clock(local_ms_of_day), big_ink: inks(Line::Big, InkTone::Normal), sub: None },
            [a, rest @ ..] => {
                let (big, big_ink) = line(*a, Line::Big);
                view::Preview { big, big_ink, sub: rest.first().map(|b| line(*b, Line::Sub)) }
            }
        }
    }

    pub fn expanded(&self, local_ms_of_day: i64, now: i64) -> view::Expanded {
        let id = self.view;
        let c = self.core.get(id);
        let rings_at = if c.kind == Kind::Idle {
            None
        } else {
            let ring = if c.kind == Kind::Finished { c.ended_at - now } else { core::remaining_ms(c, now) };
            Some(clock(local_ms_of_day + ring))
        };
        view::Expanded {
            main: self.main_view(c, id, now),
            other: self.other_view(c, self.core.get(id.other()), now),
            bell: self.bell_view(id),
            pinned: self.core.pinned,
            rings_at,
            hover: if self.sm.vis == Vis::Expanded { self.hover } else { None },
            pressed: self.pressed,
            hover_mix: self.mix(now),
            tools: self.tools_view(id, now),
        }
    }

    fn tools_view(&self, id: Id, now: i64) -> Option<Tools> {
        let alpha = self.row.alpha(now);
        let shown = self.sm.vis == Vis::Expanded && (self.row.open || alpha > 0.0);
        shown.then(|| Tools { level: self.core.vol[id.index()], nonstop: self.core.nonstop[id.index()], testing: self.test_until.is_some(), alpha })
    }

    fn main_view(&self, c: &Countdown, id: Id, now: i64) -> Main {
        if c.kind == Kind::Idle {
            let edit = self.picker.editing().map(|e| view::Edit {
                col: e.col,
                text: e.text.clone(),
                caret: (now - self.caret_from).rem_euclid(2 * CARET_HALF_MS) < CARET_HALF_MS,
            });
            let typed = edit.as_ref().and_then(|e| e.text.as_ref()).and_then(|t| t.parse::<i64>().ok());
            return Main::Pick { reels: self.picker.reels(), edit, can_start: c.armed >= 1 || typed.is_some_and(|n| n != 0) };
        }
        let kind = match c.kind {
            Kind::Paused => RingKind::Paused,
            Kind::Finished => RingKind::Finished,
            _ => RingKind::Running,
        };
        let part = if core::active(c) && c.total_ms > 0 {
            (core::remaining_ms(c, now) as f32 / c.total_ms as f32).min(1.0)
        } else {
            0.0
        };
        let next = (c.kind == Kind::Finished && id == Id::Main).then(|| core::next_min(c));
        Main::Ring { kind, digits: fmt(core::remaining(c, now)), part, next }
    }

    fn other_view(&self, c: &Countdown, o: &Countdown, now: i64) -> Other {
        if o.kind != Kind::Idle {
            Other::Digits(fmt(core::remaining(o, now)), tone(o))
        } else if c.kind == Kind::Idle || c.kind == Kind::Finished {
            Other::None
        } else {
            Other::Plus
        }
    }

    fn bell_view(&self, id: Id) -> Bell {
        let i = id.index();
        if self.core.muted[i] || self.core.vol[i] == 0 {
            Bell::Off
        } else {
            Bell::On
        }
    }

    fn mix(&self, now: i64) -> f32 {
        let t = ((now - self.mix_at) as f32 / HOVER_MS as f32).clamp(0.0, 1.0);
        self.mix_from + (self.mix_to - self.mix_from) * t
    }

    // ---- when something changes by itself ----

    /// The earliest moment something changes by itself, if any.
    pub fn next_wake(&self, now: i64) -> Option<i64> {
        let mut at = Vec::new();
        if self.boot_waiting {
            at.push(now);
        }
        for id in Id::ALL {
            let c = self.core.get(id);
            if c.kind == Kind::Running {
                at.push(c.deadline);
            }
            if self.sm.vis != Vis::Hidden {
                at.extend(next_second_change(c, now));
            }
        }
        let waiting = !core::waiting_ids(&self.core).is_empty();
        at.extend(self.core.repeat.as_ref().filter(|r| waiting && r.n < REPEAT_MAX).map(|r| r.next));
        at.extend(self.sm.next_deadline());
        at.extend(self.clock_wake(now));
        at.extend(self.row.leave_at);
        at.extend(self.row.fading.then(|| self.row.at + ROW_FADE_MS));
        at.extend(self.test_until);
        if self.sm.vis == Vis::Expanded && self.picker.editing().is_some() {
            let phase = (now - self.caret_from).rem_euclid(2 * CARET_HALF_MS) % CARET_HALF_MS;
            at.push(now + CARET_HALF_MS - phase);
        }
        if self.mix_from != self.mix_to && self.mix(now) != self.mix_to {
            at.push(self.mix_at + HOVER_MS);
        }
        at.into_iter().min()
    }

    fn clock_wake(&self, now: i64) -> Option<i64> {
        let shown = self.sm.vis == Vis::Preview && self.lines() == 0;
        let wall = now + self.wall_offset;
        shown.then(|| now + 60_000 - wall.rem_euclid(60_000))
    }

    // ---- events ----

    fn ctx(&self) -> Ctx {
        let (pv, ex) = self.rects();
        Ctx {
            pointer: self.pointer,
            buttons: self.buttons,
            pinned: self.core.pinned,
            pending: !core::waiting_ids(&self.core).is_empty(),
            blocked: self.front.blocked,
            exclusive: self.front.exclusive,
            covered: self.front.covered,
            typing: self.picker.editing().is_some() || self.picker.dragging() || self.panel_drag,
            edge: geometry::edge_strip(&self.place, self.screen),
            strip: geometry::strip(&self.place, self.screen),
            preview_region: geometry::region(&self.place, pv, self.screen),
            expanded_region: geometry::region(&self.place, ex, self.screen),
        }
    }

    fn persisted(&self) -> Persisted {
        let c = &self.core;
        Persisted { cd: c.cd.clone(), vol: c.vol, muted: c.muted, nonstop: c.nonstop, games_once: c.games_once, pinned: c.pinned, place: self.place }
    }

    fn armed(&self) -> i64 {
        self.core.get(self.view).armed
    }

    fn idle(&self) -> bool {
        self.core.get(self.view).kind == Kind::Idle
    }

    /// Handles one event. Time is processed first, so a late call never loses an end or a repeat.
    pub fn event(&mut self, ev: Event, now: i64) -> Vec<Effect> {
        let mut fx = Vec::new();
        let before = self.persisted();
        let was_visible = self.sm.vis != Vis::Hidden;
        self.return_focus = true;
        self.dirty = false;
        self.tick(now, &mut fx);
        self.handle(ev, now, &mut fx);
        self.panel(now, &mut fx, |sm, c, now| sm.reeval(c, now));
        self.row_step(now);
        self.finish(ev, before, was_visible, &mut fx);
        fx
    }

    fn finish(&mut self, ev: Event, before: Persisted, was_visible: bool, fx: &mut Vec<Effect>) {
        if self.idle() {
            self.picker.sync(self.armed());
        }
        let typing = self.picker.editing().is_some();
        if typing != self.keyboard {
            self.keyboard = typing;
            fx.push(if typing { Effect::TakeKeyboard } else { Effect::GiveKeyboard { return_focus: self.return_focus } });
        }
        if self.persisted() != before && !fx.contains(&Effect::Save) {
            fx.push(Effect::Save);
        }
        self.sound_state(fx);
        let awake = Id::ALL.into_iter().any(|i| self.core.get(i).kind == Kind::Running);
        if awake != self.keep_awake {
            self.keep_awake = awake;
            fx.push(Effect::KeepAwake(awake));
        }
        let visible = was_visible || self.sm.vis != Vis::Hidden;
        if self.dirty || (visible && !matches!(ev, Event::Pointer { .. })) {
            fx.push(Effect::Redraw);
        }
    }

    /// Tells the shell about the alarm when its volume changed; a test never goes on under it.
    fn sound_state(&mut self, fx: &mut Vec<Effect>) {
        let alarm = core::alarm(&self.core).map(|v| v.clamp(1, 100) as u8);
        if alarm != self.alarm_sent {
            self.alarm_sent = alarm;
            fx.push(Effect::Alarm { volume: alarm });
        }
        if alarm.is_some() && self.test_until.take().is_some() {
            fx.push(Effect::StopTest);
            self.dirty = true;
        }
    }

    fn tick(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.test_until.is_some_and(|t| now >= t) {
            self.test_until = None;
            self.dirty = true;
        }
        if self.boot_waiting {
            self.boot_waiting = false;
            // what rings non-stop has its alarm instead of a chime
            let rang = std::mem::take(&mut self.boot_rang);
            let vol = rang.iter().filter(|i| !core::rings_nonstop(&self.core, **i)).map(|i| core::eff_vol(&self.core, *i)).max().unwrap_or(0);
            self.chime(vol as f64, fx);
            self.panel(now, fx, |sm, c, now| sm.on_finished(c, now));
        }
        self.dispatch(Msg::Tick, now, fx);
        self.panel(now, fx, |sm, c, now| sm.on_timer(c, now));
    }

    fn chime(&self, vol: f64, fx: &mut Vec<Effect>) {
        let volume = vol.round().clamp(0.0, 100.0) as u8;
        if volume > 0 {
            fx.push(Effect::Chime { volume });
        }
    }

    /// Runs a panel step, then does what a change of the shown card needs.
    fn panel(&mut self, now: i64, fx: &mut Vec<Effect>, f: impl FnOnce(&mut PanelSM, &Ctx, i64)) {
        let c = self.ctx();
        let before = self.sm.vis;
        f(&mut self.sm, &c, now);
        if self.sm.vis != before {
            self.vis_changed(before, now, fx);
        }
    }

    fn vis_changed(&mut self, before: Vis, now: i64, fx: &mut Vec<Effect>) {
        self.dirty = true;
        let from_edge = before == Vis::Hidden;
        match self.sm.vis {
            Vis::Hidden => fx.push(Effect::Hide),
            Vis::Preview => fx.push(Effect::Show { card: Card::Preview, from_edge }),
            Vis::Expanded => fx.push(Effect::Show { card: Card::Expanded, from_edge }),
        }
        if self.sm.vis == Vis::Expanded {
            return;
        }
        // Typing is kept on leaving; a finished countdown that was seen and left is dismissed.
        let outs = self.picker.commit(self.armed());
        self.apply(outs, now, fx);
        for id in core::finished_ids(&self.core) {
            if self.core.get(id).ack {
                self.dispatch(Msg::Dismiss(id), now, fx);
            }
        }
    }

    fn apply(&mut self, outs: Vec<Out>, now: i64, fx: &mut Vec<Effect>) {
        for o in outs {
            match o {
                Out::Arm(id, secs) => self.dispatch(Msg::Arm { id, secs }, now, fx),
                Out::Start(id) => self.dispatch(Msg::Start { id, secs: None }, now, fx),
            }
        }
    }

    fn dispatch(&mut self, msg: Msg, now: i64, fx: &mut Vec<Effect>) {
        let (state, cfx) = core::update(&self.core, msg, now);
        if state != self.core {
            self.dirty = true;
        }
        self.core = state;
        for f in cfx {
            self.apply_fx(f, now, fx);
        }
        if matches!(msg, Msg::Pin(_) | Msg::Dismiss(_) | Msg::Next(_) | Msg::Plus5(_) | Msg::Ack(_)) {
            self.panel(now, fx, |sm, c, now| sm.reeval(c, now));
        }
    }

    fn apply_fx(&mut self, f: core::Fx, now: i64, fx: &mut Vec<Effect>) {
        match f {
            core::Fx::Chime { vol, .. } => self.chime(vol, fx),
            core::Fx::Finished(_) => {
                if self.sm.vis != Vis::Hidden {
                    self.guard_until = now + CLICK_GUARD_MS;
                }
                self.panel(now, fx, |sm, c, now| sm.on_finished(c, now));
            }
        }
    }

    fn handle(&mut self, ev: Event, now: i64, fx: &mut Vec<Effect>) {
        match ev {
            Event::Pointer { pos, buttons } => self.on_pointer(pos, buttons, now, fx),
            Event::Press(hit) => self.on_press(hit),
            Event::Click(hit) => {
                self.pressed = false;
                match self.sm.vis {
                    Vis::Preview => self.click_preview(hit, now, fx),
                    Vis::Expanded => self.click_expanded(hit, now, fx),
                    Vis::Hidden => {}
                }
            }
            Event::Wheel(hit, notches) => self.on_wheel(hit, notches, now, fx),
            Event::DragReel { col, dy, done } => self.on_drag(col, dy, done, now, fx),
            Event::OutsidePress => {
                self.return_focus = false;
                self.pressed = false;
                self.panel(now, fx, |sm, c, now| sm.on_down(c, now));
            }
            Event::Key(key) => {
                let (used, outs) = self.picker.key(key, self.idle(), self.armed());
                if used {
                    self.caret_from = now;
                    self.dirty = true;
                }
                self.apply(outs, now, fx);
            }
            Event::FocusLost => {
                self.return_focus = false;
                self.pressed = false;
                self.buttons = false;
                let dropped = self.picker.drop_drag(self.view, self.armed(), now);
                self.apply(dropped, now, fx);
                let outs = self.picker.commit(self.armed());
                self.apply(outs, now, fx);
            }
            Event::Tick => {}
            Event::Animate(dt) => {
                self.picker.frame(dt);
                self.dirty = true;
            }
            Event::Hover(h) => self.on_hover(h, now),
            Event::Front { blocked, exclusive, covered } => {
                self.front = Front { blocked, exclusive, covered };
                // the sound rules know about a game before the panel reacts to it
                self.dispatch(Msg::Game(exclusive), now, fx);
                self.panel(now, fx, |sm, c, now| sm.on_front(c, now));
            }
            Event::Screen { w, h } => self.screen = Screen { w, h },
            Event::Clock { wall_ms } => {
                self.wall_offset = wall_ms - now;
                self.dirty = true;
                fx.push(Effect::Save);
            }
            Event::Call => self.panel(now, fx, |sm, c, now| sm.call(c, now)),
            Event::Toggle => self.panel(now, fx, |sm, c, now| {
                if sm.vis == Vis::Hidden { sm.call(c, now) } else { sm.close(c, now) }
            }),
            Event::SetPinned(on) => self.dispatch(Msg::Pin(on), now, fx),
            Event::SetGamesOnce(on) => self.dispatch(Msg::GamesOnce(on), now, fx),
            Event::PanelDragged(active) => self.panel_drag = active,
            Event::Dropped(r) => self.on_dropped(r, fx),
        }
    }

    fn on_hover(&mut self, h: Option<Hit>, now: i64) {
        let target = if matches!(h, Some(Hit::Ring | Hit::Start)) { 1.0 } else { 0.0 };
        if self.hover != h {
            self.dirty = true;
        }
        self.hover = h;
        if target != self.mix_to {
            self.mix_from = self.mix(now);
            self.mix_to = target;
            self.mix_at = now;
        }
    }

    fn on_pointer(&mut self, pos: Option<(f32, f32)>, buttons: bool, now: i64, fx: &mut Vec<Effect>) {
        self.pointer = pos;
        self.buttons = buttons;
        if !buttons {
            self.pressed = false;
            self.drop_drag(now, fx);
        }
    }

    fn on_press(&mut self, hit: Hit) {
        self.pressed = true;
        if let (Vis::Expanded, Hit::Reel(col, _)) = (self.sm.vis, hit) {
            self.picker.press(col);
        }
    }

    fn drop_drag(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let outs = self.picker.drop_drag(self.view, self.armed(), now);
        self.apply(outs, now, fx);
    }

    fn on_drag(&mut self, col: Col, dy: f32, done: bool, now: i64, fx: &mut Vec<Effect>) {
        if done {
            self.drop_drag(now, fx);
            return;
        }
        let outs = self.picker.drag_to(self.view, col, dy, self.armed());
        self.apply(outs, now, fx);
    }

    fn on_dropped(&mut self, r: Rect, fx: &mut Vec<Effect>) {
        self.place = geometry::snap(r, self.screen);
        self.dirty = true;
        match self.sm.vis {
            Vis::Hidden => {}
            Vis::Preview => fx.push(Effect::Show { card: Card::Preview, from_edge: false }),
            Vis::Expanded => fx.push(Effect::Show { card: Card::Expanded, from_edge: false }),
        }
    }

    fn on_wheel(&mut self, hit: Hit, notches: f32, now: i64, fx: &mut Vec<Effect>) {
        if self.sm.vis != Vis::Expanded || notches == 0.0 {
            return;
        }
        let (id, dir) = (self.view, if notches > 0.0 { 1 } else { -1 });
        let in_row = self.row.open && (matches!(hit, Hit::Test | Hit::Mode) || (hit == Hit::Body && self.in_zone()));
        match hit {
            _ if hit == Hit::Bell || in_row => self.volume(id, dir, now, fx),
            Hit::Reel(col, _) => {
                // Turning the wheel down raises the number.
                let outs = self.picker.wheel(id, col, -notches, self.armed());
                self.apply(outs, now, fx);
            }
            Hit::Ring if core::active(self.core.get(id)) => self.dispatch(Msg::WheelLeft { id, dir }, now, fx),
            _ => {}
        }
    }

    /// The level changes in silence; a sounding test follows it.
    fn volume(&mut self, id: Id, dir: i64, now: i64, fx: &mut Vec<Effect>) {
        self.dispatch(Msg::Vol { id, dir }, now, fx);
        if self.test_until.is_some() {
            fx.push(Effect::Level(self.core.vol[id.index()].clamp(0, 100) as u8));
        }
    }

    // ---- the row of the bell ----

    /// Whether the pointer is in the rectangle of the row, which stays open over the gaps between its parts.
    fn in_zone(&self) -> bool {
        let ex = self.rects().1;
        self.pointer.is_some_and(|(x, y)| x >= ex.x && x < ex.x + ROW_ZONE_W && y >= ex.y && y < ex.y + ROW_ZONE_H)
    }

    fn row_step(&mut self, now: i64) {
        let shown = self.sm.vis == Vis::Expanded;
        if self.row.open && (!shown || self.row.view != Some(self.view)) {
            self.row.set(false, now, true);
            self.dirty = true;
        }
        if !shown {
            return;
        }
        let over_bell = self.hover == Some(Hit::Bell);
        if !self.row.open {
            let busy = self.buttons || self.pressed || self.picker.dragging() || self.panel_drag;
            if over_bell && !busy {
                self.row.view = Some(self.view);
                self.row.set(true, now, false);
                self.dirty = true;
            }
        } else if over_bell || self.in_zone() {
            self.row.leave_at = None;
        } else if let Some(t) = self.row.leave_at {
            if now >= t {
                self.row.set(false, now, false);
                self.dirty = true;
            }
        } else {
            self.row.leave_at = Some(now + ROW_HIDE_MS);
        }
        if self.row.fading && now >= self.row.at + ROW_FADE_MS {
            self.row.fading = false;
            self.dirty = true;
        }
    }

    fn click_test(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.test_until.take().is_some() {
            fx.push(Effect::StopTest);
            return;
        }
        let i = self.view.index();
        // a muted bell still tests the level; a level of 0 has nothing to play
        let volume = self.core.vol[i].clamp(0, 100) as u8;
        if volume == 0 {
            return;
        }
        let nonstop = self.core.nonstop[i];
        self.test_until = Some(now + if nonstop { TEST_BEEPS_MS } else { CHIME_MS });
        fx.push(Effect::Test { volume, nonstop });
    }

    /// Looking at a countdown: a finished one stops repeating.
    fn look_at(&mut self, id: Id, now: i64, fx: &mut Vec<Effect>) {
        self.view = id;
        self.dispatch(Msg::Ack(id), now, fx);
    }

    fn click_preview(&mut self, hit: Hit, now: i64, fx: &mut Vec<Effect>) {
        if now < self.guard_until {
            return;
        }
        self.guard_until = now + CLICK_GUARD_MS;
        self.dispatch(Msg::Hush, now, fx);
        let ids = self.preview_ids(now);
        let pick = if hit == Hit::Sub { ids.get(1) } else { ids.first() };
        self.view = pick.copied().unwrap_or(Id::Main);
        self.panel(now, fx, |sm, c, now| sm.expand(c, now));
        self.look_at(self.view, now, fx);
    }

    fn click_expanded(&mut self, hit: Hit, now: i64, fx: &mut Vec<Effect>) {
        if now < self.guard_until {
            return;
        }
        self.dispatch(Msg::Hush, now, fx);
        self.caret_from = now;
        if let Hit::Reel(col, row) = hit {
            self.click_reel(col, row, now, fx);
            return;
        }
        if matches!(hit, Hit::Body | Hit::Big | Hit::Sub) {
            return;
        }
        if matches!(hit, Hit::Preset(_)) {
            self.picker.discard_edit();
        } else {
            let outs = self.picker.commit(self.armed());
            self.apply(outs, now, fx);
        }
        let id = self.view;
        let msg = match hit {
            Hit::Start => Msg::Start { id, secs: None },
            Hit::Pin => Msg::Pin(!self.core.pinned),
            Hit::Bell => Msg::Mute(id),
            Hit::Test => {
                self.click_test(now, fx);
                return;
            }
            Hit::Mode => Msg::Mode(id),
            Hit::Ring => match self.core.get(id).kind {
                Kind::Running => Msg::Pause(id),
                Kind::Paused => Msg::Resume(id),
                Kind::Finished => Msg::Dismiss(id),
                Kind::Idle => return,
            },
            Hit::Other => {
                self.look_at(id.other(), now, fx);
                return;
            }
            Hit::Preset(i) => match PRESETS_MIN.get(i) {
                Some(m) => Msg::Arm { id, secs: m * 60 },
                None => return,
            },
            Hit::Plus5 if self.core.get(id).kind == Kind::Finished => Msg::Plus5(id),
            Hit::Plus5 => Msg::Add5(id),
            Hit::Reset => Msg::Reset(id),
            Hit::Next => Msg::Next(id),
            _ => return,
        };
        self.dispatch(msg, now, fx);
    }

    fn click_reel(&mut self, col: Col, row: i32, now: i64, fx: &mut Vec<Effect>) {
        // The click that ends a drag must not turn the reel once more.
        if self.picker.dropped_at().is_some_and(|t| now - t < 50) {
            return;
        }
        let outs = self.picker.click(self.view, col, row, self.idle(), self.armed());
        self.apply(outs, now, fx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRIP: (f32, f32) = (1550.0, 958.0);
    const IN_PREVIEW: (f32, f32) = (1550.0, 910.0);
    const IN_EXPANDED: (f32, f32) = (1500.0, 700.0);
    const FAR: (f32, f32) = (300.0, 300.0);
    const WALL: i64 = 1_800_000_000_000;

    fn app() -> App {
        let mut a = App::new(Saved::default(), 0, WALL);
        a.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
        a
    }

    fn point(a: &mut App, p: (f32, f32), now: i64) -> Vec<Effect> {
        a.event(Event::Pointer { pos: Some(p), buttons: false }, now)
    }

    /// Hover the strip, wait out the dwell, click the Preview: Expanded is open at `now` 1000.
    fn open_expanded(a: &mut App) -> i64 {
        point(a, STRIP, 0);
        a.event(Event::Tick, DWELL_MS);
        assert_eq!(a.vis(), Vis::Preview);
        point(a, IN_PREVIEW, 500);
        a.event(Event::Click(Hit::Big), 1000);
        assert_eq!(a.vis(), Vis::Expanded);
        point(a, IN_EXPANDED, 1001);
        1001
    }

    fn click(a: &mut App, hit: Hit, now: i64) -> Vec<Effect> {
        a.event(Event::Click(hit), now)
    }

    fn start_preset(a: &mut App, i: usize, now: i64) {
        click(a, Hit::Preset(i), now);
        click(a, Hit::Start, now);
    }

    fn state_of(a: &App, id: Id) -> Countdown {
        a.state().get(id).clone()
    }

    fn ink(_: Line, t: InkTone) -> Ink {
        Ink { rgb: if t == InkTone::Finished { ACCENT } else { INK_ON_DARK }, halo: false }
    }

    #[test]
    fn hover_reveals_and_a_click_expands() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let (pv, ex) = a.rects();
        assert_eq!((pv.x, pv.y, ex.x, ex.y), (1495.0, 890.0, 1419.0, 656.0));
        assert!(a.next_wake(t).is_none() || a.vis() == Vis::Expanded);
    }

    #[test]
    fn show_effects_come_from_the_edge_only_when_hidden() {
        let mut a = app();
        point(&mut a, STRIP, 0);
        let fx = a.event(Event::Tick, DWELL_MS);
        assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
        point(&mut a, IN_PREVIEW, 200);
        let fx = click(&mut a, Hit::Big, 300);
        assert!(fx.contains(&Effect::Show { card: Card::Expanded, from_edge: false }));
    }

    #[test]
    fn a_preset_sets_the_time_and_only_start_runs_it() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let fx = click(&mut a, Hit::Preset(1), t + 400);
        let c = state_of(&a, Id::Main);
        assert_eq!((c.kind, c.armed), (Kind::Idle, 15 * 60));
        assert_eq!(a.picker.reels(), [0.0, 15.0, 0.0]);
        assert!(fx.contains(&Effect::Save));
        click(&mut a, Hit::Preset(0), t + 500);
        click(&mut a, Hit::Start, t + 600);
        let c = state_of(&a, Id::Main);
        assert_eq!((c.kind, c.total_ms), (Kind::Running, 300_000));
    }

    #[test]
    fn a_preset_wins_over_typing() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
        a.event(Event::Key(Key::Digit(3)), t + 500);
        let fx = click(&mut a, Hit::Preset(0), t + 600);
        assert!(fx.iter().any(|f| matches!(f, Effect::GiveKeyboard { .. })));
        let c = state_of(&a, Id::Main);
        assert_eq!((c.kind, c.armed), (Kind::Idle, 300));
    }

    #[test]
    fn both_countdowns_end_together_and_come_out_once() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        click(&mut a, Hit::Other, t + 800);
        start_preset(&mut a, 0, t + 1200);
        let end = t + 400 + 300_000;
        let fx = a.event(Event::Tick, end + 800);
        assert!(fx.iter().filter(|f| matches!(f, Effect::Chime { .. })).count() >= 1);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
        assert_eq!(state_of(&a, Id::Second).kind, Kind::Finished);
    }

    #[test]
    fn swap_shows_the_other_countdown_and_silences_a_finished_one() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        assert!(matches!(a.expanded(0, t + 400).other, Other::Plus));
        click(&mut a, Hit::Other, t + 800);
        assert_eq!(a.view, Id::Second);
        assert!(matches!(a.expanded(0, t + 800).main, Main::Pick { .. }));
        assert!(matches!(a.expanded(0, t + 800).other, Other::Digits(..)));
    }

    #[test]
    fn click_guard_ignores_clicks_after_the_content_changed() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        let end = t + 400 + 300_000;
        a.event(Event::Tick, end);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
        click(&mut a, Hit::Plus5, end + 100);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
        click(&mut a, Hit::Plus5, end + CLICK_GUARD_MS);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
    }

    #[test]
    fn plus5_after_the_end_keeps_the_base_so_25_still_offers_5() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Start, t + 400);
        let end = t + 400 + 25 * 60_000;
        a.event(Event::Tick, end);
        click(&mut a, Hit::Plus5, end + 400);
        assert_eq!(state_of(&a, Id::Main).base, 25 * 60);
        let end2 = end + 400 + 300_000;
        a.event(Event::Tick, end2);
        match a.expanded(0, end2).main {
            Main::Ring { next, kind, .. } => assert_eq!((next, kind), (Some(5), RingKind::Finished)),
            m => panic!("{m:?}"),
        }
    }

    #[test]
    fn opening_a_finished_one_silences_it_and_leaving_dismisses_it() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        point(&mut a, FAR, t + 500);
        a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Hidden);
        let end = t + 400 + 300_000;
        a.event(Event::Tick, end);
        assert_eq!(a.vis(), Vis::Preview);
        assert!(!core::waiting_ids(a.state()).is_empty());
        point(&mut a, IN_PREVIEW, end + 500);
        click(&mut a, Hit::Big, end + 600);
        assert_eq!(a.vis(), Vis::Expanded);
        assert!(core::waiting_ids(a.state()).is_empty());
        assert!(a.state().repeat.is_none());
        point(&mut a, FAR, end + 700);
        a.event(Event::Tick, end + 700 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Hidden);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
    }

    #[test]
    fn pinned_expanded_closes_on_leaving_and_on_an_outside_press() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Pin, t + 400);
        assert!(a.state().pinned);
        point(&mut a, FAR, t + 500);
        a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Preview);
        assert!(!a.needs_pointer());
        point(&mut a, IN_PREVIEW, t + 2000);
        click(&mut a, Hit::Big, t + 2500);
        assert_eq!(a.vis(), Vis::Expanded);
        assert!(a.needs_pointer());
        point(&mut a, FAR, t + 2600);
        let fx = a.event(Event::OutsidePress, t + 2601);
        assert_eq!(a.vis(), Vis::Preview);
        assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: false }));
    }

    #[test]
    fn typing_takes_the_keyboard_and_enter_starts() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let fx = click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
        assert!(fx.contains(&Effect::TakeKeyboard));
        for k in [Key::Digit(9), Key::Digit(0)] {
            a.event(Event::Key(k), t + 500);
        }
        assert_eq!(state_of(&a, Id::Main).armed, 90 * 60);
        a.event(Event::Key(Key::Digit(0)), t + 600);
        a.event(Event::Key(Key::Digit(5)), t + 600);
        let fx = a.event(Event::Key(Key::Enter), t + 700);
        assert!(fx.contains(&Effect::GiveKeyboard { return_focus: true }));
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
        assert_eq!(state_of(&a, Id::Main).armed, 90 * 60 + 5);
        assert!(fx.contains(&Effect::KeepAwake(true)));
    }

    #[test]
    fn an_outside_press_commits_typing_and_does_not_return_the_focus() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
        a.event(Event::Key(Key::Digit(7)), t + 500);
        point(&mut a, FAR, t + 600);
        let fx = a.event(Event::OutsidePress, t + 601);
        assert!(fx.contains(&Effect::GiveKeyboard { return_focus: false }));
        assert_eq!(state_of(&a, Id::Main).armed, 7 * 60);
        assert_eq!(a.vis(), Vis::Hidden);
    }

    #[test]
    fn zero_does_not_start() {
        let mut a = app();
        let t = open_expanded(&mut a);
        for _ in 0..25 {
            click(&mut a, Hit::Reel(Col::Minutes, -1), t + 400);
        }
        assert_eq!(state_of(&a, Id::Main).armed, 0);
        click(&mut a, Hit::Start, t + 500);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
        let ex = a.expanded(0, t + 500);
        assert!(matches!(ex.main, Main::Pick { can_start: false, .. }));
        assert_eq!(ex.rings_at, None);
    }

    const IN_ZONE: (f32, f32) = (1450.0, 670.0);
    const OUT_OF_ZONE: (f32, f32) = (1650.0, 850.0);

    fn hover(a: &mut App, hit: Option<Hit>, now: i64) -> Vec<Effect> {
        a.event(Event::Hover(hit), now)
    }

    fn alpha(a: &App, now: i64) -> f32 {
        a.expanded(0, now).tools.map_or(0.0, |t| t.alpha)
    }

    /// Expanded is open and the row of the bell is open and faded in; returns the time.
    fn open_row(a: &mut App) -> i64 {
        let t = open_expanded(a) + 400;
        point(a, IN_ZONE, t);
        hover(a, Some(Hit::Bell), t);
        a.event(Event::Tick, t + ROW_FADE_MS);
        t + ROW_FADE_MS
    }

    fn non_stop_main(a: &mut App, t: i64) -> i64 {
        click(a, Hit::Mode, t);
        assert!(a.state().nonstop[0]);
        click(a, Hit::Start, t + 10);
        t + 10 + 25 * 60_000
    }

    fn count(fx: &[Effect], f: impl Fn(&Effect) -> bool) -> usize {
        fx.iter().filter(|e| f(e)).count()
    }

    #[test]
    fn the_row_opens_on_the_bell_and_fades_in() {
        let mut a = app();
        let t = open_expanded(&mut a) + 400;
        assert!(a.expanded(0, t).tools.is_none());
        hover(&mut a, Some(Hit::Bell), t);
        let tools = a.expanded(0, t).tools.unwrap();
        assert_eq!((tools.level, tools.nonstop, tools.testing), (60, false, false));
        assert_eq!(alpha(&a, t), 0.0);
        assert!(a.animating());
        assert!((alpha(&a, t + ROW_FADE_MS / 2) - 0.5).abs() < 0.01);
        assert_eq!(a.next_wake(t), Some(t + ROW_FADE_MS));
        a.event(Event::Tick, t + ROW_FADE_MS);
        assert!(!a.animating());
        assert_eq!(alpha(&a, t + ROW_FADE_MS), 1.0);
    }

    #[test]
    fn the_row_does_not_open_while_a_button_is_held() {
        let mut a = app();
        let t = open_expanded(&mut a) + 400;
        a.event(Event::Pointer { pos: Some(IN_ZONE), buttons: true }, t);
        hover(&mut a, Some(Hit::Bell), t);
        assert!(a.expanded(0, t + 500).tools.is_none());
    }

    #[test]
    fn the_row_stays_over_a_gap_and_closes_400_ms_after_leaving() {
        let mut a = app();
        let t = open_row(&mut a);
        hover(&mut a, Some(Hit::Body), t + 10);
        a.event(Event::Tick, t + 3000);
        assert_eq!(alpha(&a, t + 3000), 1.0, "over a gap of the zone");
        point(&mut a, OUT_OF_ZONE, t + 4000);
        hover(&mut a, Some(Hit::Body), t + 4000);
        assert_eq!(a.next_wake(t + 4000), Some(t + 4000 + ROW_HIDE_MS));
        a.event(Event::Tick, t + 4000 + ROW_HIDE_MS - 1);
        assert_eq!(alpha(&a, t + 4000 + ROW_HIDE_MS - 1), 1.0);
        a.event(Event::Tick, t + 4000 + ROW_HIDE_MS);
        assert!(alpha(&a, t + 4000 + ROW_HIDE_MS + 60) < 1.0);
        a.event(Event::Tick, t + 4000 + ROW_HIDE_MS + ROW_FADE_MS);
        assert!(a.expanded(0, t + 5000).tools.is_none());
    }

    #[test]
    fn coming_back_within_400_ms_keeps_the_row() {
        let mut a = app();
        let t = open_row(&mut a);
        point(&mut a, OUT_OF_ZONE, t + 1000);
        a.event(Event::Tick, t + 1300);
        point(&mut a, IN_ZONE, t + 1300);
        a.event(Event::Tick, t + 2000);
        assert_eq!(alpha(&a, t + 2000), 1.0);
        assert_eq!(a.next_wake(t + 2000), None);
    }

    #[test]
    fn the_row_closes_at_once_with_the_card_or_another_countdown() {
        let mut a = app();
        let t = open_row(&mut a);
        hover(&mut a, Some(Hit::Other), t + 90);
        click(&mut a, Hit::Other, t + 100);
        assert!(a.expanded(0, t + 100).tools.is_none());
        let mut b = app();
        let t = open_row(&mut b);
        point(&mut b, FAR, t + 10);
        b.event(Event::Tick, t + 10 + EXPANDED_HIDE_MS);
        assert_eq!(b.vis(), Vis::Hidden);
        assert!(b.expanded(0, t + 10 + EXPANDED_HIDE_MS).tools.is_none());
    }

    #[test]
    fn the_wheel_over_the_row_changes_the_level_in_silence() {
        let mut a = app();
        let t = open_row(&mut a);
        for hit in [Hit::Bell, Hit::Test, Hit::Mode, Hit::Body] {
            let fx = a.event(Event::Wheel(hit, 1.0), t + 10);
            assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. } | Effect::Test { .. } | Effect::Level(_))), "{hit:?}");
        }
        assert_eq!(a.state().vol[0], 100);
        assert_eq!(a.expanded(0, t + 20).tools.unwrap().level, 100);
        a.event(Event::Wheel(Hit::Test, -1.0), t + 30);
        assert_eq!(a.state().vol[0], 90);
    }

    #[test]
    fn the_wheel_on_the_body_outside_the_zone_does_nothing() {
        let mut a = app();
        let t = open_row(&mut a);
        point(&mut a, OUT_OF_ZONE, t + 10);
        a.event(Event::Wheel(Hit::Body, 1.0), t + 20);
        assert_eq!(a.state().vol[0], VOLUME_DEF);
    }

    #[test]
    fn the_test_plays_the_chime_once_and_ends_by_itself() {
        let mut a = app();
        let t = open_row(&mut a);
        let fx = click(&mut a, Hit::Test, t);
        assert!(fx.contains(&Effect::Test { volume: 60, nonstop: false }));
        assert!(a.expanded(0, t).tools.unwrap().testing);
        assert_eq!(a.next_wake(t), Some(t + CHIME_MS));
        a.event(Event::Tick, t + CHIME_MS);
        assert!(!a.expanded(0, t + CHIME_MS).tools.unwrap().testing);
    }

    #[test]
    fn the_test_of_a_non_stop_sound_plays_beeps_for_two_seconds() {
        let mut a = app();
        let t = open_row(&mut a);
        click(&mut a, Hit::Mode, t);
        let fx = click(&mut a, Hit::Test, t + 10);
        assert!(fx.contains(&Effect::Test { volume: 60, nonstop: true }));
        assert_eq!(a.next_wake(t + 10), Some(t + 10 + TEST_BEEPS_MS));
    }

    #[test]
    fn a_click_on_a_sounding_test_stops_it_and_the_wheel_moves_its_level() {
        let mut a = app();
        let t = open_row(&mut a);
        click(&mut a, Hit::Test, t);
        let fx = a.event(Event::Wheel(Hit::Body, 1.0), t + 100);
        assert!(fx.contains(&Effect::Level(70)));
        let fx = click(&mut a, Hit::Test, t + 200);
        assert!(fx.contains(&Effect::StopTest));
        assert!(!a.expanded(0, t + 200).tools.unwrap().testing);
        let fx = a.event(Event::Wheel(Hit::Body, 1.0), t + 300);
        assert!(!fx.iter().any(|f| matches!(f, Effect::Level(_))));
    }

    #[test]
    fn a_muted_bell_still_tests_the_level_and_a_level_of_zero_plays_nothing() {
        let mut a = app();
        let t = open_row(&mut a);
        click(&mut a, Hit::Bell, t);
        assert_eq!(a.expanded(0, t).bell, Bell::Off);
        let fx = click(&mut a, Hit::Test, t + 10);
        assert!(fx.contains(&Effect::Test { volume: 60, nonstop: false }));
        click(&mut a, Hit::Test, t + 20);
        for _ in 0..8 {
            a.event(Event::Wheel(Hit::Bell, -1.0), t + 30);
        }
        assert_eq!(a.state().vol[0], 0);
        let fx = click(&mut a, Hit::Test, t + 40);
        assert!(!fx.iter().any(|f| matches!(f, Effect::Test { .. })));
    }

    #[test]
    fn a_non_stop_end_rings_the_alarm_once_and_one_click_clears_it() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let end = non_stop_main(&mut a, t + 400);
        point(&mut a, FAR, t + 500);
        a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
        let fx = a.event(Event::Tick, end);
        assert_eq!(count(&fx, |f| matches!(f, Effect::Alarm { .. })), 1);
        assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
        assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. })), "the alarm takes the chime's place");
        let fx = a.event(Event::Tick, end + 500);
        assert!(!fx.iter().any(|f| matches!(f, Effect::Alarm { .. })), "sent only when it changes");
        point(&mut a, IN_PREVIEW, end + 600);
        let fx = click(&mut a, Hit::Big, end + 700);
        assert!(fx.contains(&Effect::Alarm { volume: None }));
    }

    #[test]
    fn one_click_on_the_preview_hushes_both_ended_countdowns() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let end = non_stop_main(&mut a, t + 400);
        click(&mut a, Hit::Other, t + 500);
        click(&mut a, Hit::Mode, t + 520);
        click(&mut a, Hit::Preset(2), t + 540);
        click(&mut a, Hit::Start, t + 560);
        point(&mut a, FAR, t + 600);
        a.event(Event::Tick, t + 600 + EXPANDED_HIDE_MS);
        let fx = a.event(Event::Tick, end + 100_000);
        assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
        assert_eq!(state_of(&a, Id::Second).kind, Kind::Finished);
        point(&mut a, IN_PREVIEW, end + 100_500);
        let fx = click(&mut a, Hit::Big, end + 100_600);
        assert!(fx.contains(&Effect::Alarm { volume: None }));
        assert_eq!(core::alarm(a.state()), None);
    }

    #[test]
    fn any_accepted_click_in_expanded_hushes_the_alarm() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let end = non_stop_main(&mut a, t + 400);
        let fx = a.event(Event::Tick, end);
        assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
        let fx = click(&mut a, Hit::Body, end + 100);
        assert!(!fx.contains(&Effect::Alarm { volume: None }), "a click inside the guard time is not accepted");
        let fx = click(&mut a, Hit::Body, end + CLICK_GUARD_MS);
        assert!(fx.contains(&Effect::Alarm { volume: None }));
    }

    #[test]
    fn the_alarm_follows_the_level_and_the_mode_while_it_rings() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let end = non_stop_main(&mut a, t + 400);
        a.event(Event::Tick, end);
        let fx = a.event(Event::Wheel(Hit::Bell, -1.0), end + 10);
        assert!(fx.contains(&Effect::Alarm { volume: Some(50) }));
        let fx = click(&mut a, Hit::Mode, end + CLICK_GUARD_MS);
        assert!(fx.contains(&Effect::Alarm { volume: None }));
    }

    #[test]
    fn an_alarm_that_starts_ends_a_test() {
        let mut a = app();
        let t = open_expanded(&mut a);
        let end = non_stop_main(&mut a, t + 400);
        click(&mut a, Hit::Test, end - 500);
        let fx = a.event(Event::Tick, end);
        assert!(fx.contains(&Effect::StopTest));
        assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
        assert!(!a.expanded(0, end).tools.is_some_and(|t| t.testing));
    }

    #[test]
    fn after_a_boot_an_end_that_passed_rings_the_alarm_and_no_extra_chime() {
        let mut a = app();
        let t = open_expanded(&mut a);
        non_stop_main(&mut a, t + 400);
        let saved = a.saved(t + 410, WALL + 410);
        let mut b = App::new(saved, 10, WALL + 410 + 26 * 60_000);
        assert!(core::rings_nonstop(b.state(), Id::Main));
        let mut fx = b.event(Event::Screen { w: 1707.0, h: 960.0 }, 10);
        fx.extend(b.event(Event::Tick, 11));
        assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
        assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. })));
    }

    #[test]
    fn an_exclusive_game_tells_the_sound_rules_before_the_panel() {
        let mut a = app();
        let fx = a.event(Event::Front { blocked: false, exclusive: true, covered: false }, 10);
        assert!(a.state().game);
        assert!(!fx.iter().any(|f| matches!(f, Effect::Alarm { .. })));
        a.event(Event::Front { blocked: false, exclusive: false, covered: false }, 20);
        assert!(!a.state().game);
    }

    #[test]
    fn the_games_setting_is_saved_and_a_click_saves_the_mode() {
        let mut a = app();
        let fx = a.event(Event::SetGamesOnce(false), 5);
        assert!(!a.state().games_once);
        assert!(fx.contains(&Effect::Save));
        let t = open_expanded(&mut a);
        let fx = click(&mut a, Hit::Mode, t + 400);
        assert!(fx.contains(&Effect::Save));
        let text = a.saved(t + 500, WALL + 500).to_text();
        assert!(text.contains("main_nonstop = true") && text.contains("second_nonstop = false") && text.contains("games_once = false"));
        let b = App::new(Saved::from_text(&text), 0, WALL);
        assert_eq!((b.state().nonstop, b.state().games_once), ([true, false], false));
        assert!(Saved::from_text("").games_once);
        assert!(Saved::from_text("games_once = maybe").games_once);
    }

    #[test]
    fn caret_blinks_with_a_one_second_period() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
        let caret = |a: &App, at: i64| match a.expanded(0, at).main {
            Main::Pick { edit: Some(e), .. } => e.caret,
            m => panic!("{m:?}"),
        };
        assert!(caret(&a, t + 400));
        assert!(caret(&a, t + 899));
        assert!(!caret(&a, t + 900));
        assert!(caret(&a, t + 1400));
    }

    #[test]
    fn saved_text_round_trips() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 1, t + 400);
        click(&mut a, Hit::Other, t + 800);
        click(&mut a, Hit::Start, t + 1200);
        click(&mut a, Hit::Pin, t + 1600);
        a.event(Event::Wheel(Hit::Bell, -1.0), t + 2000);
        let s = a.saved(t + 3000, WALL + 3000);
        assert_eq!(Saved::from_text(&s.to_text()), s);
        assert!(s.to_text().contains("main_kind = running"));
        let place = Saved { place: Place { edge: Edge::Left, anchor: Anchor::Center, offset: 0.0 }, ..Saved::default() };
        assert_eq!(Saved::from_text(&place.to_text()), place);
    }

    #[test]
    fn broken_text_keeps_defaults_and_never_panics() {
        let junk = "edge = sideways\noffset = nan\nmain_armed = 99999999999999999999\nsecond_armed = -5\n\
                    pinned = maybe\nmain_volume = 900\nunknown = 1\n= =\nmain_kind = flying\n\u{0}\u{1}\nmain_deadline = x\nsecond_ = 1\n_main = 2";
        let s = Saved::from_text(junk);
        let d = Saved::default();
        assert_eq!(s.place, d.place);
        assert!(!s.pinned);
        assert_eq!(s.armed, [DEF_MAIN_SECS, 0]);
        assert_eq!(s.vol, [100, VOLUME_DEF]);
        assert_eq!(s.cd[0].kind, Kind::Idle);
        let _ = App::new(s, 0, WALL);
        for text in ["", "\n\n", "main_kind = running", "main_kind = paused\nmain_left_ms = 0", "main_armed = 1e9"] {
            let _ = App::new(Saved::from_text(text), 5, WALL);
        }
        let a = Saved::from_text("main_armed = 99999999");
        assert_eq!(a.armed[0], MAX_SECS);
    }

    #[test]
    fn a_deadline_that_passed_while_off_is_finished_and_waiting() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        let saved = a.saved(t + 400, WALL + 400);
        let off_for = 400_000;
        let mut b = App::new(saved, 10, WALL + 400 + off_for);
        let c = state_of(&b, Id::Main);
        assert_eq!(c.kind, Kind::Finished);
        assert!(!c.ack);
        assert_eq!(c.ended_at, 10 - (off_for - 300_000));
        assert_eq!(core::waiting_ids(b.state()), vec![Id::Main]);
        assert_eq!(b.next_wake(10), Some(10));
        let mut fx = b.event(Event::Screen { w: 1707.0, h: 960.0 }, 10);
        fx.extend(b.event(Event::Tick, 11));
        assert_eq!(b.vis(), Vis::Preview);
        assert!(fx.iter().any(|f| matches!(f, Effect::Chime { volume: 60 })));
    }

    #[test]
    fn a_running_deadline_in_the_future_is_kept_to_the_second() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 2, t + 400);
        let saved = a.saved(t + 400, WALL + 400);
        let b = App::new(saved, 77, WALL + 400 + 60_000);
        assert_eq!(core::remaining(b.state().get(Id::Main), 77), 25 * 60 - 60);
    }

    #[test]
    fn wake_times_while_hidden_are_the_ends_and_the_repeat_only() {
        let mut a = app();
        assert_eq!(a.next_wake(0), None);
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        click(&mut a, Hit::Other, t + 800);
        start_preset(&mut a, 1, t + 1200);
        point(&mut a, FAR, t + 1300);
        a.event(Event::Tick, t + 1300 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Hidden);
        let now = t + 3000;
        // no second boundaries, no clock: only the earlier end
        assert_eq!(a.next_wake(now), Some(t + 400 + 300_000));
        let end = t + 400 + 300_000;
        a.event(Event::Tick, end);
        assert_eq!(a.vis(), Vis::Preview);
        assert!(a.next_wake(end).is_some());
    }

    #[test]
    fn wake_times_while_visible_include_seconds_and_the_clock() {
        let mut a = app();
        point(&mut a, STRIP, 0);
        a.event(Event::Tick, DWELL_MS);
        // Preview with nothing running: the clock changes by the minute
        assert_eq!(a.next_wake(DWELL_MS), Some(60_000 - WALL.rem_euclid(60_000)));
        let t = open_expanded(&mut a);
        // Expanded with nothing running: no time to ring at, nothing changes by itself
        assert_eq!(a.expanded(0, t).rings_at, None);
        assert_eq!(a.next_wake(t), None);
        click(&mut a, Hit::Start, t + 400);
        assert_eq!(a.expanded(0, t + 400).rings_at.as_deref(), Some("00:25"));
        let started = t + 400;
        // the seconds of the running countdown
        assert_eq!(a.next_wake(started + 250), Some(started + 1000));
        assert_eq!(a.next_wake(started + 1000), Some(started + 2000));
    }

    #[test]
    fn a_called_panel_waits_for_the_pointer() {
        let mut a = app();
        point(&mut a, FAR, 0);
        let fx = a.event(Event::Call, 100);
        assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
        a.event(Event::Tick, 3000);
        assert_eq!(a.vis(), Vis::Preview);
        assert_eq!(a.next_wake(3000), Some(100 + CALLED_HOLD_MS));
        a.event(Event::Tick, 100 + CALLED_HOLD_MS);
        assert_eq!(a.vis(), Vis::Preview);
        a.event(Event::Tick, 100 + CALLED_HOLD_MS + PREVIEW_HIDE_MS);
        assert_eq!(a.vis(), Vis::Hidden);
    }

    #[test]
    fn toggle_shows_when_hidden_and_closes_when_visible() {
        let mut a = app();
        point(&mut a, FAR, 0);
        let fx = a.event(Event::Toggle, 100);
        assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
        assert_eq!(a.vis(), Vis::Preview);
        let fx = a.event(Event::Toggle, 200);
        assert!(fx.contains(&Effect::Hide));
        assert_eq!(a.vis(), Vis::Hidden);
    }

    #[test]
    fn drop_snaps_to_a_new_place_and_saves() {
        let mut a = app();
        let fx = a.event(Event::Dropped(Rect { x: 10.0, y: 400.0, w: PREVIEW_W, h: PREVIEW_H1 }), 5);
        assert!(fx.contains(&Effect::Save));
        assert_eq!(a.place().edge, Edge::Left);
        let s = geometry::strip(&a.place(), Screen { w: 1707.0, h: 960.0 });
        assert_eq!((s.x0, s.x1), (0.0, crate::consts::STRIP));
    }

    #[test]
    fn preview_shows_the_clock_or_the_countdowns_most_urgent_first() {
        let mut a = app();
        let p = a.preview(14 * 3_600_000 + 32 * 60_000, 0, &ink);
        assert_eq!((p.big.as_str(), p.sub.is_none()), ("14:32", true));
        let t = open_expanded(&mut a);
        start_preset(&mut a, 2, t + 400);
        click(&mut a, Hit::Other, t + 800);
        start_preset(&mut a, 0, t + 1200);
        let p = a.preview(0, t + 1200, &ink);
        assert_eq!(p.big, "5:00");
        assert_eq!(p.sub.map(|s| s.0), Some("25:00".to_string()));
        assert_eq!(a.rects().0.h, PREVIEW_H2);
    }

    #[test]
    fn pause_and_resume_through_the_ring() {
        let mut a = app();
        let t = open_expanded(&mut a);
        click(&mut a, Hit::Start, t + 400);
        click(&mut a, Hit::Ring, t + 5400);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Paused);
        let p = a.preview(0, t + 9000, &|_, tone| Ink { rgb: if tone == InkTone::Paused { DIM_ON_DARK } else { INK_ON_DARK }, halo: false });
        assert_eq!(p.big_ink.rgb, DIM_ON_DARK);
        click(&mut a, Hit::Ring, t + 9400);
        assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
    }

    #[test]
    fn exclusive_full_screen_holds_the_panel_back_until_it_is_left() {
        let mut a = app();
        let t = open_expanded(&mut a);
        start_preset(&mut a, 0, t + 400);
        point(&mut a, FAR, t + 500);
        a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
        a.event(Event::Front { blocked: false, exclusive: true, covered: false }, t + 3000);
        let end = t + 400 + 300_000;
        let fx = a.event(Event::Tick, end);
        assert_eq!(a.vis(), Vis::Hidden);
        assert!(fx.iter().any(|f| matches!(f, Effect::Chime { .. })));
        a.event(Event::Front { blocked: false, exclusive: false, covered: false }, end + 5000);
        assert_eq!(a.vis(), Vis::Preview);
    }

    #[test]
    fn setting_the_clock_moves_the_saved_deadline_but_not_the_countdown() {
        let mut app = App::new(Saved::default(), 1000, WALL);
        app.core.cd[0] = Countdown { kind: Kind::Running, deadline: 61_000, ..Countdown::idle(60) };
        let hour = 3_600_000;
        let fx = app.event(Event::Clock { wall_ms: WALL + hour }, 1000);
        assert!(fx.contains(&Effect::Save));
        assert_eq!(app.state().cd[0].deadline, 61_000);
        assert_eq!(app.saved(1000, WALL + hour).cd[0].deadline_wall, WALL + hour + 60_000);
    }
}
