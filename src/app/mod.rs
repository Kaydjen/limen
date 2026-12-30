//! The glue between the platform shell and the pure parts: the shell reports what happened as an
//! `Event`, the app answers with `Effect`s, and draws from `preview`, `expanded` and `rounds`.
//! All times are ms on one monotonic clock; positions are logical px of the monitor.

mod menu;
mod motion;
mod presets;
mod rounds;
mod saved;
mod settings;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
mod tip;

use crate::consts::*;
use crate::core::{self, Countdown, Id, Kind, Msg, Repeat, State};
use crate::geometry::{self, Place, Rect, Screen, Size};
use crate::hotkey::{Hotkey, Record};
use crate::look::{self, Look};
use crate::panel::{Ctx, PanelSM};
use crate::picker::{self, Key, Out, Picker};
use crate::ui;
use crate::view::{self, Col, Hit, Ink, Main, RingKind, SetHit};

use motion::{Notch, Tween};
use presets::Presets;
use rounds::RoundsState;
use saved::{load_countdown, save_countdown};
use tip::{TipTimer, Words};

pub use crate::panel::Vis;
pub use menu::{MenuItem, Spot, menu_rect};
pub use settings::{CardPlace, card_place};
pub use saved::{Saved, SavedCd};

const DAY_MS: i64 = 86_400_000;
const CARET_HALF_MS: i64 = 500;
/// How long the digits turned by the wheel take to come in.
const TURN_MS: i64 = 140;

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
    /// The global hotkey: shows a hidden panel, opens a small one that would not go away, closes any
    /// other; while a finished countdown waits, it opens the panel on that one and silences it.
    Toggle,
    /// The user drags the panel by hand.
    PanelDragged(bool),
    /// The Preview rectangle where the drag ended.
    Dropped(Rect),
    /// A frame of the reel animation, `dt` ms after the previous one.
    Animate(f32),
    /// What the pointer is over on the card or on a round button.
    Hover(Option<Hit>),
    /// The right button went down, on something of ours or on the tray icon.
    RightPress,
    /// The right button came up over what it went down on; `spot` says where a menu would stand.
    RightClick { hit: Hit, spot: Spot },
    /// The tray icon was clicked with the right button.
    TrayMenu(Spot),
    MenuHover(Option<MenuItem>),
    MenuClick(MenuItem),
    /// What the pointer is over on the settings card; `None` = it left the card.
    SettingsHover(Option<SetHit>),
    /// The left button went down on the card; `along` is the place on a line, 0 at its left end and 1 at its right.
    SettingsPress { hit: SetHit, along: f32 },
    /// The pointer moved while the button that went down on a line is held.
    SettingsDrag { along: f32 },
    SettingsRelease,
    SettingsClick(SetHit),
    /// Notches, as in `Wheel`.
    SettingsWheel(SetHit, f32),
    /// Whether the system starts the program with itself.
    Autostart(bool),
    /// The accent colour of the system, at the start and when it changes; `None` = it cannot be read.
    WindowsColour(Option<Rgb>),
    /// The PC is locked or goes to sleep, or the display goes off.
    Suspend,
    /// The PC was locked or unlocked. Nobody plays on a locked one: its sounds are not cut down as in a game.
    Lock(bool),
    /// The system shows clock times with 12 hours or with 24.
    TimeFormat { h12: bool },
    /// A key pressed while recording a new shortcut.
    Record(Record),
    /// Whether the system let us register a shortcut that was tried.
    HotkeyTried { key: Hotkey, free: bool },
    /// Another program holds the chosen shortcut, or it let it go.
    HotkeyRefused(bool),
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
    TakeKeyboard(KeyboardFor),
    /// `return_focus` is false when the user clicked into another window.
    GiveKeyboard { return_focus: bool },
    Save,
    KeepAwake(bool),
    /// The colours changed: `look` says which are worn now.
    Recolour,
    /// The settings were opened: `Autostart` is to be answered.
    ReadAutostart,
    /// Turn starting with the system on or off, then answer with `Autostart`.
    ToggleAutostart,
    /// Check whether the system lets us register this global shortcut; `HotkeyTried` answers.
    TryHotkey(Hotkey),
    /// A drag of the panel or of a line ends without its release.
    EndDrag,
    Quit,
}

/// Which window of ours the keyboard is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardFor {
    Panel,
    Menu,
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
    presets: [i64; 3],
    look: Look,
    hotkey: Option<Hotkey>,
}

/// Switching the countdown by resting the pointer on its dot.
#[derive(Clone, Copy, Default)]
struct Dots {
    /// The pointer was off the dots since Expanded opened.
    armed: bool,
    /// The dot under the pointer and since when.
    waiting: Option<(usize, i64)>,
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
    rounds: RoundsState,
    presets: Presets,
    look: Look,
    hotkey: Option<Hotkey>,
    /// Another program holds the shortcut, so it does nothing now.
    hotkey_refused: bool,
    tip: TipTimer,
    dots: Dots,
    /// The wheel over the volume.
    level_turn: Notch,
    /// The wheel over the ring, and the part of the time it turns.
    ring_turn: Notch,
    ring_col: Col,
    /// The digits just turned: the part, 1 = more, and how far they have come in.
    turned: Option<(Col, i64, Tween)>,
    /// When the sound of a test ends by itself.
    test_until: Option<i64>,
    /// The alarm volume the shell was last told about.
    alarm_sent: Option<u8>,
    pointer: Option<(f32, f32)>,
    buttons: bool,
    pressed: bool,
    front: Front,
    locked: bool,
    panel_drag: bool,
    hover: Option<Hit>,
    hover_mix: Tween,
    h12: bool,
    /// The time of the latest event.
    now: i64,
    caret_from: i64,
    /// `now + wall_offset` is the wall clock; only its minutes are used.
    wall_offset: i64,
    boot_waiting: bool,
    boot_rang: Vec<Id>,
    keep_awake: bool,
    keyboard: Option<KeyboardFor>,
    return_focus: bool,
    menu: Option<menu::Open>,
    /// The latest press of the right button closed a menu, so its release opens none.
    press_closed_menu: bool,
    /// When the menu lost the focus.
    menu_lost_at: Option<i64>,
    settings: Option<settings::Settings>,
    /// The accent colour of the system.
    windows: Option<Rgb>,
    dirty: bool,
}

fn fmt(sec: i64) -> String {
    let (h, m, s) = (sec / 3600, sec / 60 % 60, sec % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The time of day; with 12 hours, `half` adds AM or PM.
fn clock(ms_of_day: i64, h12: bool, half: bool) -> String {
    let t = ms_of_day.rem_euclid(DAY_MS) / 60_000;
    let (h, m) = (t / 60, t % 60);
    if !h12 {
        return format!("{h:02}:{m:02}");
    }
    let text = format!("{}:{m:02}", (h + 11) % 12 + 1);
    match (half, h < 12) {
        (false, _) => text,
        (true, true) => text + " AM",
        (true, false) => text + " PM",
    }
}

/// For how long, in words: "25 m", "1 h 9 m".
fn total_words(secs: i64) -> String {
    let named = picker::parts(secs).into_iter().zip(["h", "m", "s"]).filter(|(n, _)| *n != 0);
    named.map(|(n, unit)| format!("{n} {unit}")).collect::<Vec<_>>().join(" ")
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
            rounds: RoundsState::default(),
            presets: Presets::new(saved.presets),
            look: saved.look,
            hotkey: saved.hotkey,
            hotkey_refused: false,
            tip: TipTimer::default(),
            dots: Dots::default(),
            level_turn: Notch::default(),
            ring_turn: Notch::default(),
            ring_col: Col::Minutes,
            turned: None,
            test_until: None,
            alarm_sent: None,
            pointer: None,
            buttons: false,
            pressed: false,
            front: Front::default(),
            locked: false,
            panel_drag: false,
            hover: None,
            hover_mix: Tween::linear(HOVER_MS),
            h12: false,
            now,
            caret_from: 0,
            wall_offset: wall_ms - now,
            boot_waiting,
            boot_rang,
            keep_awake: false,
            keyboard: None,
            return_focus: true,
            menu: None,
            press_closed_menu: false,
            menu_lost_at: None,
            settings: None,
            windows: None,
            dirty: false,
        }
    }

    /// The colours that are worn: the chosen ones, or what the settings try under the pointer.
    pub fn look(&self) -> &Look {
        self.settings.as_ref().and_then(|s| s.tried.as_ref()).unwrap_or(&self.look)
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
            presets: self.presets.kept(),
            look: self.kept_look(),
            hotkey: self.hotkey,
        }
    }

    pub fn hotkey(&self) -> Option<Hotkey> {
        self.hotkey
    }

    pub fn hotkey_refused(&self) -> bool {
        self.hotkey_refused
    }

    pub fn recording(&self) -> bool {
        self.settings.as_ref().is_some_and(|s| s.recording())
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

    /// True while something moves: the shell sends `Animate` frames.
    pub fn animating(&self) -> bool {
        let now = self.now;
        self.picker.animating()
            || self.rounds.moving(now)
            || self.presets.moving(now)
            || self.hover_mix.moving(now)
            || self.turned.is_some_and(|(_, _, t)| t.moving(now))
            || self.settings_tweens().any(|t| t.moving(now))
    }

    /// The button whose tip is to be shown now.
    pub fn tip(&self) -> Option<Hit> {
        self.tip.shown()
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
            [] => view::Preview { big: clock(local_ms_of_day, self.h12, false), big_ink: inks(Line::Big, InkTone::Normal), sub: None },
            [a, rest @ ..] => {
                let (big, big_ink) = line(*a, Line::Big);
                view::Preview { big, big_ink, sub: rest.first().map(|b| line(*b, Line::Sub)) }
            }
        }
    }

    pub fn expanded(&self, local_ms_of_day: i64, now: i64) -> view::Expanded {
        let c = self.shown_countdown(now);
        let shown = self.sm.vis == Vis::Expanded;
        let main = self.main_view(&c, local_ms_of_day, now);
        let hot = self.hot_group(matches!(main, Main::Pick { .. }));
        let lit = self.walked(&main, now);
        let (shade, lit_mix, ghost) = self.settings_picture(lit, now);
        view::Expanded {
            hot,
            shade,
            lit,
            lit_mix,
            ghost,
            main,
            sound: self.sound(now),
            mirrored: self.arc().mirrored,
            dots: Id::ALL.map(|i| match self.core.get(i).kind {
                Kind::Idle => view::Dot::Idle,
                Kind::Finished => view::Dot::Finished,
                Kind::Running | Kind::Paused => view::Dot::Busy,
            }),
            shown: self.view.index(),
            pinned: self.core.pinned,
            hover: if shown { self.hover } else { None },
            pressed: self.pressed,
            hover_mix: self.hover_mix.value(now),
        }
    }

    fn sound(&self, now: i64) -> view::Sound {
        let i = self.view.index();
        view::Sound {
            percent: self.core.vol[i],
            muted: self.core.muted[i],
            nonstop: self.core.nonstop[i],
            testing: self.test_until.is_some(),
            grown: self.rounds.grown(now),
            open: self.rounds.open,
        }
    }

    fn main_view(&self, c: &Countdown, local_ms_of_day: i64, now: i64) -> Main {
        if c.kind == Kind::Idle {
            let edit = self.picker.editing().map(|e| view::Edit {
                col: e.col,
                text: e.text.clone(),
                caret: (now - self.caret_from).rem_euclid(2 * CARET_HALF_MS) < CARET_HALF_MS,
            });
            // a stand-in shows the time of the last start, the reels of the picker are not its own
            let stood = self.stands_in();
            let secs = self.start_secs();
            return Main::Pick {
                reels: if stood { picker::parts(c.armed).map(|v| v as f32) } else { self.picker.reels() },
                edit,
                rings_at: (secs > 0).then(|| clock(local_ms_of_day + secs * 1000, self.h12, true)),
                presets: self.presets.faces(),
                pop: if stood { None } else { self.presets.pop(now) },
            };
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
        let ring = if c.kind == Kind::Finished { c.ended_at - now } else { core::remaining_ms(c, now) };
        Main::Ring {
            kind,
            digits: fmt(core::remaining(c, now)),
            part,
            total: total_words(c.total_ms / 1000),
            rings_at: clock(local_ms_of_day + ring, self.h12, true),
            next: (c.kind == Kind::Finished && c.base >= 1).then_some(c.base),
            turned: self.turned.filter(|(_, _, t)| t.moving(now)).map(|(col, dir, t)| view::Turned { col, dir, t: t.value(now) }),
        }
    }

    /// How long a start would set it for: a number being typed counts, a preset being changed does not.
    fn start_secs(&self) -> i64 {
        if self.presets.window.is_some() {
            return self.armed();
        }
        let mut v = picker::parts(self.armed());
        if let Some(e) = self.picker.editing()
            && let Some(n) = e.text.as_deref().and_then(|t| t.parse::<i64>().ok())
        {
            v[e.col.index()] = n;
        }
        (v[0] * 3600 + v[1] * 60 + v[2]).min(MAX_SECS)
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
        at.extend(self.rounds.wakes(now));
        at.extend(self.presets.end(now));
        at.extend(self.hover_mix.end(now));
        at.extend(self.turned.and_then(|(_, _, t)| t.end(now)));
        at.extend(self.dots.waiting.map(|(_, since)| since + DOT_MS));
        at.extend(self.tip.due());
        at.extend(self.walk_wake(now));
        at.extend(self.shortcut_wake());
        at.extend(self.settings_tweens().filter_map(|t| t.end(now)));
        at.extend(self.test_until);
        if self.sm.vis == Vis::Expanded && self.picker.editing().is_some() {
            let phase = (now - self.caret_from).rem_euclid(2 * CARET_HALF_MS) % CARET_HALF_MS;
            at.push(now + CARET_HALF_MS - phase);
        }
        at.into_iter().min()
    }

    /// When a clock time on the screen next changes by itself.
    fn clock_wake(&self, now: i64) -> Option<i64> {
        // how far ahead of the clock the shown time is
        let ahead = match self.sm.vis {
            Vis::Preview if self.lines() == 0 => 0,
            Vis::Expanded => {
                let c = self.shown_countdown(now);
                match c.kind {
                    Kind::Idle if self.start_secs() > 0 => self.start_secs() * 1000,
                    Kind::Paused => c.left_ms,
                    // a countdown that only stands in does not get nearer to its end
                    Kind::Running if self.stands_in() => c.deadline - now,
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(now + 60_000 - (now + self.wall_offset + ahead).rem_euclid(60_000))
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
            typing: self.picker.editing().is_some() || self.picker.dragging() || self.panel_drag || self.settings.is_some() || self.menu.is_some(),
            beside: self.rounds.open && self.holds_rounds() || self.holds_settings(),
            edge: geometry::edge_strip(&self.place, self.screen),
            strip: geometry::strip(&self.place, self.screen),
            preview_region: geometry::region(&self.place, pv, self.screen),
            expanded_region: geometry::region(&self.place, ex, self.screen),
        }
    }

    fn persisted(&self) -> Persisted {
        let c = &self.core;
        Persisted { cd: c.cd.clone(), vol: c.vol, muted: c.muted, nonstop: c.nonstop, games_once: c.games_once, pinned: c.pinned, place: self.place, presets: self.presets.kept(), look: self.kept_look(), hotkey: self.hotkey }
    }

    /// The chosen colours, as long as a line is dragged the ones from before it: they are written on release.
    fn kept_look(&self) -> Look {
        self.settings.as_ref().and_then(|s| s.held).map_or(self.look, |(_, before)| before)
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
        let colours = (*self.look(), self.windows);
        let was_visible = self.sm.vis != Vis::Hidden;
        self.return_focus = true;
        // what was moving gets one more frame, the one at its end
        self.dirty = self.animating();
        self.now = now;
        self.tick(now, &mut fx);
        self.handle(ev, now, &mut fx);
        self.panel(now, &mut fx, |sm, c, now| sm.reeval(c, now));
        self.settle(now, &mut fx);
        if colours != (*self.look(), self.windows) {
            fx.push(Effect::Recolour);
            self.dirty = true;
        }
        self.finish(ev, before, was_visible, &mut fx);
        fx
    }

    /// What follows from the pointer and the time: the dots, the round buttons and the tip.
    fn settle(&mut self, now: i64, fx: &mut Vec<Effect>) {
        self.dots_step(now, fx);
        if self.rounds_step(now) {
            self.dirty = true;
            self.panel(now, fx, |sm, c, now| sm.reeval(c, now));
        }
        self.settings_motion(now);
        let before = self.tip.shown();
        let words = self.words(self.tip.hover(), now);
        self.tip.step(words, now);
        if self.tip.shown() != before {
            self.dirty = true;
        }
    }

    /// The words of the tip of a button that is on the screen.
    fn words(&self, hit: Option<Hit>, now: i64) -> Words {
        // the panel is a picture while the settings are open, and a menu is above it
        let hit = hit.filter(|_| self.settings.is_none() && self.menu.is_none())?;
        let v = self.expanded(0, now);
        ui::button(&v, &self.arc(), hit)?;
        ui::tip_text(hit, &v)
    }

    fn dots_step(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.sm.vis != Vis::Expanded {
            self.dots = Dots::default();
            return;
        }
        if !self.dots.armed {
            let v = self.expanded(0, now);
            let on_dot = self.pointer_on_card().is_some_and(|(x, y)| matches!(ui::hit_expanded(&v, x, y), Some(Hit::Dot(_))));
            self.dots.armed = !on_dot;
        }
        if let Some((i, since)) = self.dots.waiting
            && now >= since + DOT_MS
        {
            self.dots.waiting = None;
            if !self.buttons {
                self.switch_to(i, now, fx);
            }
        }
    }

    /// Shows the countdown of a dot.
    fn switch_to(&mut self, i: usize, now: i64, fx: &mut Vec<Effect>) {
        let Some(&id) = Id::ALL.get(i) else { return };
        self.dots.waiting = None;
        if id == self.view {
            return;
        }
        self.close_preset(now, fx);
        let outs = self.picker.commit(self.armed());
        self.apply(outs, now, fx);
        self.turned = None;
        self.ring_turn.clear();
        self.look_at(id, now, fx);
        self.dirty = true;
    }

    fn finish(&mut self, ev: Event, before: Persisted, was_visible: bool, fx: &mut Vec<Effect>) {
        if self.idle() {
            self.picker.sync(self.value());
        }
        let wanted = if self.menu.is_some() {
            Some(KeyboardFor::Menu)
        } else if self.picker.editing().is_some() || self.settings.as_ref().is_some_and(|s| !s.away) {
            Some(KeyboardFor::Panel)
        } else {
            None
        };
        if wanted != self.keyboard {
            self.keyboard = wanted;
            fx.push(match wanted {
                Some(window) => Effect::TakeKeyboard(window),
                None => Effect::GiveKeyboard { return_focus: self.return_focus },
            });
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
        self.shortcut_tick(now);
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
        self.close_settings(fx);
        // Typing and a changed preset are kept on leaving; a finished countdown that was seen and left is dismissed.
        self.close_preset(now, fx);
        self.presets.vanish();
        self.rounds.reset();
        self.tip = TipTimer::default();
        self.hover = None;
        self.hover_mix.jump(0.0);
        self.turned = None;
        self.ring_turn.clear();
        self.level_turn.clear();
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
                Out::Arm(_, secs) if self.presets.window.is_some() => self.put_preset(secs, now, fx),
                Out::Arm(id, secs) => self.dispatch(Msg::Arm { id, secs }, now, fx),
                // Enter in the window of a preset closes it and starts nothing
                Out::Start(_) if self.presets.window.is_some() => self.close_preset(now, fx),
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
        if matches!(msg, Msg::Pin(_) | Msg::Dismiss(_) | Msg::Next(_) | Msg::WheelLeft { .. } | Msg::Ack(_)) {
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
            Event::Press(hit) => {
                self.tip.dismiss(now);
                self.close_menu();
                self.come_back();
                self.cancel_recording();
                self.on_press(hit);
            }
            Event::Click(hit) => {
                self.tip.dismiss(now);
                self.pressed = false;
                self.cancel_recording();
                match self.sm.vis {
                    Vis::Preview => self.click_preview(hit, now, fx),
                    Vis::Expanded => self.click_expanded(hit, now, fx),
                    Vis::Hidden => {}
                }
            }
            Event::RightPress => self.right_press(now),
            Event::RightClick { hit, spot } => {
                self.come_back();
                self.cancel_recording();
                self.tip.dismiss(now);
                let closed = std::mem::take(&mut self.press_closed_menu);
                self.right_click(hit, spot, closed, now, fx);
            }
            Event::TrayMenu(spot) => {
                if !std::mem::take(&mut self.press_closed_menu) && !self.front.exclusive {
                    self.open_menu(spot, now);
                }
            }
            Event::MenuHover(item) => self.hover_menu(item),
            Event::MenuClick(item) => self.click_menu(item, now, fx),
            Event::SettingsHover(hit) => self.hover_settings(hit),
            Event::SettingsPress { hit, along } => {
                self.close_menu();
                self.press_settings(hit, along);
            }
            Event::SettingsDrag { along } => self.drag_settings(along),
            Event::SettingsRelease => self.release_settings(),
            Event::SettingsClick(hit) => self.click_settings(hit, now, fx),
            Event::SettingsWheel(hit, notches) => self.wheel_settings(hit, notches),
            Event::Autostart(on) => self.set_autostart(on),
            Event::WindowsColour(colour) => self.windows = colour,
            Event::Suspend => {
                self.close_menu();
                self.close_settings(fx);
            }
            Event::Wheel(hit, notches) => {
                self.tip.dismiss(now);
                self.on_wheel(hit, notches, now, fx);
            }
            Event::DragReel { col, dy, done } => {
                self.tip.dismiss(now);
                self.on_drag(col, dy, done, now, fx);
            }
            Event::TimeFormat { h12 } => {
                self.h12 = h12;
                self.dirty = true;
            }
            Event::OutsidePress => {
                self.return_focus = false;
                self.pressed = false;
                self.cancel_recording();
                // the press may be the right button's, whose own news comes a moment later
                if self.close_menu() {
                    self.menu_lost_at = Some(now);
                }
                // a click outside ends the settings and then does to the panel what it always does; the
                // strip between the panel and the edge of the screen is not outside
                let c = self.ctx();
                if !self.sm.in_region(&c) {
                    self.close_settings(fx);
                }
                self.panel(now, fx, |sm, c, now| sm.on_down(c, now));
            }
            Event::Record(rec) => self.record_shortcut(rec, fx),
            Event::HotkeyTried { key, free } => self.hotkey_tried(key, free, now),
            Event::HotkeyRefused(refused) => {
                self.hotkey_refused = refused;
                self.dirty |= self.settings.is_some();
            }
            Event::Key(key) if self.menu.is_some() => {
                if key == Key::Escape {
                    self.close_menu();
                }
            }
            Event::Key(key) if self.settings.is_some() => {
                if key == Key::Escape && !self.cancel_recording() {
                    self.close_settings(fx);
                }
            }
            Event::Key(key) => {
                let (used, outs) = self.picker.key(key, self.idle(), self.value());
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
                if self.close_menu() {
                    self.menu_lost_at = Some(now);
                }
                self.leave_settings(fx);
                let dropped = self.picker.drop_drag(self.view, self.value(), now);
                self.apply(dropped, now, fx);
                let outs = self.picker.commit(self.value());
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
                if exclusive {
                    self.close_menu();
                    self.close_settings(fx);
                }
                // the sound rules know about a game before the panel reacts to it
                self.dispatch(Msg::Game(exclusive && !self.locked), now, fx);
                self.panel(now, fx, |sm, c, now| sm.on_front(c, now));
            }
            Event::Lock(on) => {
                self.locked = on;
                self.dispatch(Msg::Game(self.front.exclusive && !on), now, fx);
            }
            Event::Screen { w, h } => {
                // a drag to another monitor keeps the settings, a change of the display ends them
                if !self.panel_drag {
                    self.close_settings(fx);
                }
                self.screen = Screen { w, h };
            }
            Event::Clock { wall_ms } => {
                self.wall_offset = wall_ms - now;
                self.dirty = true;
                fx.push(Effect::Save);
            }
            Event::Call => self.panel(now, fx, |sm, c, now| sm.call(c, now)),
            Event::Toggle => self.toggle(now, fx),
            Event::PanelDragged(active) => {
                self.panel_drag = active;
                if active {
                    self.come_back();
                    self.tip.dismiss(now);
                    self.dots.waiting = None;
                }
            }
            Event::Dropped(r) => self.on_dropped(r, fx),
        }
    }

    /// The pointer is on something of the open panel.
    pub fn hovers(&self) -> bool {
        self.sm.vis == Vis::Expanded && self.hover.is_some()
    }

    fn on_hover(&mut self, h: Option<Hit>, now: i64) {
        if self.sm.vis != Vis::Expanded {
            return;
        }
        if self.hover != h {
            self.dirty = true;
            self.hover_mix.jump(0.0);
            if h.is_some() {
                self.hover_mix.set(1.0, now, 0);
            }
        }
        self.hover = h;
        let words = self.words(h, now);
        self.tip.over(h, words, now);
        let free = self.settings.is_none() && self.dots.armed && !self.buttons && !self.picker.dragging() && !self.panel_drag;
        self.dots.waiting = match h {
            Some(Hit::Dot(i)) if free => self.dots.waiting.filter(|(d, _)| *d == i).or(Some((i, now))),
            _ => None,
        };
    }

    fn on_pointer(&mut self, pos: Option<(f32, f32)>, buttons: bool, now: i64, fx: &mut Vec<Effect>) {
        self.pointer = pos;
        self.buttons = buttons;
        if buttons {
            self.tip.dismiss(now);
            self.dots.waiting = None;
        } else {
            self.pressed = false;
            self.drop_drag(now, fx);
        }
    }

    fn on_press(&mut self, hit: Hit) {
        self.pressed = true;
        if let (Vis::Expanded, Hit::Reel(col, _), None) = (self.sm.vis, hit, &self.settings) {
            self.picker.press(col);
        }
    }

    fn drop_drag(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let outs = self.picker.drop_drag(self.view, self.value(), now);
        self.apply(outs, now, fx);
    }

    fn on_drag(&mut self, col: Col, dy: f32, done: bool, now: i64, fx: &mut Vec<Effect>) {
        if self.settings.is_some() {
            return;
        }
        if done {
            self.drop_drag(now, fx);
            return;
        }
        let outs = self.picker.drag_to(self.view, col, dy, self.value());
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
        let (id, window) = (self.view, self.presets.window.is_some());
        // what stands in for the countdown is not turned; the rest turns as ever
        if self.stands_in() && !matches!(hit, Hit::Level | Hit::Round(_)) {
            return;
        }
        match hit {
            Hit::Level | Hit::Round(_) => {
                if let Some(dir) = self.level_turn.add(notches) {
                    self.volume(id, dir, now, fx);
                }
            }
            Hit::Reel(col, _) if !window || now >= self.guard_until => {
                // Turning the wheel down raises the number.
                let outs = self.picker.wheel(id, col, -notches, self.value());
                self.apply(outs, now, fx);
            }
            Hit::Ring(col) if !self.idle() && now >= self.guard_until => self.turn_time(col.unwrap_or(Col::Minutes), -notches, now, fx),
            _ => {}
        }
    }

    /// The wheel on the ring adds time (`notches` > 0) or takes it away, in the step of one part.
    fn turn_time(&mut self, col: Col, notches: f32, now: i64, fx: &mut Vec<Effect>) {
        if col != self.ring_col {
            self.ring_col = col;
            self.ring_turn.clear();
        }
        let Some(dir) = self.ring_turn.add(notches) else { return };
        let id = self.view;
        let before = self.core.get(id).clone();
        self.dispatch(Msg::WheelLeft { id, secs: dir * TURN_SECS[col.index()] }, now, fx);
        if *self.core.get(id) != before {
            let mut t = Tween::eased(TURN_MS);
            t.set(1.0, now, 0);
            self.turned = Some((col, dir, t));
        }
    }

    /// The level changes in silence; a sounding test follows it.
    fn volume(&mut self, id: Id, dir: i64, now: i64, fx: &mut Vec<Effect>) {
        self.dispatch(Msg::Vol { id, dir }, now, fx);
        if self.test_until.is_some() {
            fx.push(Effect::Level(self.core.vol[id.index()].clamp(0, 100) as u8));
        }
    }

    fn click_test(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.test_until.take().is_some() {
            fx.push(Effect::StopTest);
            return;
        }
        let i = self.view.index();
        // a muted sound still tests the level; a level of 0 has nothing to play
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

    fn toggle(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let waiting = core::waiting_ids(&self.core);
        let id = if waiting.contains(&self.view) { Some(self.view) } else { waiting.first().copied() };
        let id = match (id, self.sm.vis) {
            (Some(id), _) => id,
            (None, Vis::Preview) if self.core.pinned => self.preview_ids(now).first().copied().unwrap_or(Id::Main),
            (None, Vis::Hidden) => return self.panel(now, fx, |sm, c, now| sm.call(c, now)),
            (None, _) => return self.panel(now, fx, |sm, c, now| sm.close(c, now)),
        };
        self.close_menu();
        self.close_settings(fx);
        self.dispatch(Msg::Hush, now, fx);
        self.switch_to(id.index(), now, fx);
        self.panel(now, fx, |sm, c, now| sm.open(c, now));
        self.look_at(id, now, fx);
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
        if self.settings.is_some() {
            if now >= self.guard_until {
                self.dispatch(Msg::Hush, now, fx);
            }
            return self.choose_from_panel(now);
        }
        // A click anywhere but in the window of a preset closes it and then does its own work.
        if !matches!(hit, Hit::Pop | Hit::PopReset | Hit::Reel(..)) {
            self.close_preset(now, fx);
        }
        if now < self.guard_until {
            return;
        }
        self.dispatch(Msg::Hush, now, fx);
        self.caret_from = now;
        let id = self.view;
        match hit {
            Hit::Reel(col, row) => return self.click_reel(col, row, now, fx),
            Hit::Preset(i) => {
                self.picker.discard_edit();
                if let Some(secs) = self.presets.secs(i) {
                    self.dispatch(Msg::Arm { id, secs }, now, fx);
                }
                return;
            }
            // nothing to press: the ring and empty space
            Hit::Big | Hit::Sub | Hit::Level | Hit::Ring(_) | Hit::Pop | Hit::Body => return,
            _ => {}
        }
        let outs = self.picker.commit(self.value());
        self.apply(outs, now, fx);
        let msg = match hit {
            Hit::Start => Msg::Start { id, secs: None },
            Hit::Pin => Msg::Pin(!self.core.pinned),
            Hit::Round(view::Round::Mute) => Msg::Mute(id),
            Hit::Round(view::Round::Mode) => Msg::Mode(id),
            Hit::Round(view::Round::Test) => return self.click_test(now, fx),
            Hit::Toggle => match self.core.get(id).kind {
                Kind::Running => Msg::Pause(id),
                Kind::Paused => Msg::Resume(id),
                _ => return,
            },
            Hit::Stop => Msg::Reset(id),
            Hit::Done => Msg::Dismiss(id),
            Hit::Next => Msg::Next(id),
            Hit::Dot(i) => return self.switch_to(i, now, fx),
            Hit::PopReset => return self.reset_preset(now, fx),
            _ => return,
        };
        self.dispatch(msg, now, fx);
    }

    /// Opens or closes the window of a preset; on the rest of both cards it asks for the menu.
    fn right_click(&mut self, hit: Hit, spot: Spot, menu_closed: bool, now: i64, fx: &mut Vec<Effect>) {
        if self.sm.vis == Vis::Hidden || now < self.guard_until {
            return;
        }
        if self.sm.vis == Vis::Preview {
            if !menu_closed {
                self.open_menu(spot, now);
            }
            return;
        }
        let open = self.presets.window.map(|w| w.preset);
        let picture = self.settings.is_some();
        match hit {
            Hit::Pop | Hit::PopReset | Hit::Reel(..) if open.is_some() => {}
            Hit::Preset(i) if open != Some(i) && !picture => self.open_preset(i, now, fx),
            _ if open.is_some() => self.close_preset(now, fx),
            Hit::Reel(..) | Hit::Round(_) => {}
            _ if !menu_closed => self.open_menu(spot, now),
            _ => {}
        }
    }

    fn click_reel(&mut self, col: Col, row: i32, now: i64, fx: &mut Vec<Effect>) {
        // The click that ends a drag must not turn the reel once more.
        if self.picker.dropped_at().is_some_and(|t| now - t < 50) {
            return;
        }
        let outs = self.picker.click(self.view, col, row, self.idle(), self.value());
        self.apply(outs, now, fx);
    }
}
