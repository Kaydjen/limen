//! The settings of the colours: what is chosen, what is only tried, where the card
//! stands, and what of them and of the panel is to be drawn. The panel is their picture while they are open.

use std::borrow::Cow;

use super::motion::{Notch, Tween};
use super::*;
use crate::look::{Choice, GROUPS, Group, Line as LookLine, MAX_GLASS, MAX_HUE, MAX_STRENGTH, READY};
use crate::view::{Face, SetHit, SetLine, Tab};

/// Where in a thing the drawn pointer stands, in shares of its width and height.
const GHOST_AT: (f32, f32) = (0.62, 0.55);

/// State of the shortcut row while settings are open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    Rest,
    Recording,
    Taken { until: i64 },
}

/// What the settings keep while they are open.
pub(super) struct Settings {
    tab: Tab,
    /// The chosen look with what is under the pointer put on; it is worn and never saved.
    pub(super) tried: Option<Look>,
    /// The line being dragged and the look as it was when the button went down on it.
    pub(super) held: Option<(LookLine, Look)>,
    /// The sign under the pointer.
    point: Option<Tab>,
    hover: Option<SetHit>,
    /// What the system says about starting with Windows.
    autostart: bool,
    shortcut: Shortcut,
    /// A window of another program has the keyboard.
    pub(super) away: bool,
    /// The wheel over a line.
    turn: Notch,
    turned_line: LookLine,
    /// How far the things of each group of the panel are dimmed.
    shade: [Tween; GROUPS],
    /// The drawn pointer: what it goes to and where it is.
    ghost: Option<(Hit, Tween, Tween)>,
    /// How far the thing under the drawn pointer has lit up.
    lit: Tween,
}

impl Settings {
    fn new() -> Settings {
        Settings {
            tab: Tab::Themes,
            tried: None,
            held: None,
            point: None,
            hover: None,
            autostart: false,
            shortcut: Shortcut::Rest,
            away: false,
            turn: Notch::default(),
            turned_line: LookLine::Glass,
            shade: [Tween::eased(HOVER_MS); GROUPS],
            ghost: None,
            lit: Tween::eased(HOVER_MS),
        }
    }

    pub(super) fn recording(&self) -> bool {
        self.shortcut == Shortcut::Recording
    }
}

// ---- places ----

/// Where the card stands: at the side of the panel that has room, as high as the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPlace {
    pub rect: Rect,
    pub right: bool,
    /// The round buttons have no room above the panel, they stand between it and the card.
    pub wide: bool,
}

pub fn card_place(place: &Place, screen: Screen) -> CardPlace {
    let panel = geometry::rect(place, Size::expanded(), screen);
    let right = panel.right() + SET_GAP + SET_W + EDGE_GAP <= screen.w;
    let wide = !right && panel.y < ROUND_OFF + ROUND_SIZE / 2.0 + 2.0 + TIP_OVER;
    let gap = if wide { SET_GAP_WIDE } else { SET_GAP };
    let x = if right { panel.right() + gap } else { panel.x - gap - SET_W };
    CardPlace { rect: Rect { x, y: panel.y, w: SET_W, h: SET_H }, right, wide }
}

/// A countdown as if it ran: its own when there is one, else a sample.
fn running(c: &Countdown, now: i64) -> Countdown {
    let mut r = c.clone();
    match c.kind {
        Kind::Paused => r.deadline = now + c.left_ms,
        Kind::Idle => (r.total_ms, r.deadline) = (SAMPLE_TOTAL * 1000, now + SAMPLE_LEFT * 1000),
        _ => return r,
    }
    r.kind = Kind::Running;
    r
}

fn inside(r: Rect, (x, y): (f32, f32)) -> bool {
    x >= r.x && x < r.right() && y >= r.y && y < r.bottom()
}

fn line_max(line: LookLine) -> i32 {
    match line {
        LookLine::Hue => i32::from(MAX_HUE),
        LookLine::Strength => i32::from(MAX_STRENGTH),
        LookLine::Glass => i32::from(MAX_GLASS),
    }
}

impl App {
    /// The card at the left side of the panel leaves no room for the round buttons there.
    pub(super) fn takes_left(&self) -> bool {
        self.settings.is_some() && {
            let card = card_place(&self.place, self.screen);
            !card.right && !card.wide
        }
    }

    /// The pointer is on the card, on the panel or between them.
    pub(super) fn holds_settings(&self) -> bool {
        if self.settings.is_none() {
            return false;
        }
        let (a, b) = (card_place(&self.place, self.screen).rect, self.rects().1);
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        let both = Rect { x, y, w: a.right().max(b.right()) - x, h: a.bottom().max(b.bottom()) - y };
        self.pointer.is_some_and(|p| inside(both, p))
    }

    // ---- opening and ending ----

    /// Opens from any state of the panel; not over a game.
    pub(super) fn open_settings(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.front.exclusive || self.settings.is_some() {
            return;
        }
        self.close_preset(now, fx);
        let outs = self.picker.commit(self.armed());
        self.apply(outs, now, fx);
        self.tip = TipTimer::default();
        self.dots.waiting = None;
        let from = self.sm.vis;
        if from == Vis::Preview {
            self.view = self.preview_ids(now).first().copied().unwrap_or(Id::Main);
        }
        // already there, so that the panel does not start to leave
        self.settings = Some(Settings::new());
        self.dirty = true;
        if from != Vis::Expanded {
            self.panel(now, fx, |sm, c, now| sm.show(c, now));
            self.look_at(self.view, now, fx);
        }
        fx.push(Effect::ReadAutostart);
    }

    /// Ends the settings, what is tried and a drag in progress.
    pub(super) fn close_settings(&mut self, fx: &mut Vec<Effect>) {
        let Some(s) = self.settings.take() else { return };
        if s.held.is_some() || self.panel_drag {
            self.panel_drag = false;
            fx.push(Effect::EndDrag);
        }
        self.dirty = true;
    }

    /// Another window has the keyboard: the settings stay, what is tried and held ends.
    pub(super) fn leave_settings(&mut self, fx: &mut Vec<Effect>) {
        let Some(s) = self.settings.as_mut() else { return };
        s.away = true;
        s.tried = None;
        s.point = None;
        if s.recording() {
            s.shortcut = Shortcut::Rest;
        }
        if s.held.take().is_some() {
            fx.push(Effect::EndDrag);
        }
        self.dirty = true;
    }

    /// Ends recording a shortcut without changing what is saved; returns whether it was recording.
    pub(super) fn cancel_recording(&mut self) -> bool {
        let Some(s) = self.settings.as_mut().filter(|s| s.recording()) else { return false };
        s.shortcut = Shortcut::Rest;
        self.dirty = true;
        true
    }

    pub(super) fn record_shortcut(&mut self, rec: Record, fx: &mut Vec<Effect>) {
        let Some(s) = self.settings.as_mut().filter(|s| s.recording()) else { return };
        match rec {
            Record::Cancel => {
                s.shortcut = Shortcut::Rest;
                self.dirty = true;
            }
            Record::Clear => {
                self.hotkey = None;
                self.hotkey_refused = false;
                s.shortcut = Shortcut::Rest;
                self.dirty = true;
            }
            Record::Key(key) => fx.push(Effect::TryHotkey(key)),
        }
    }

    pub(super) fn hotkey_tried(&mut self, key: Hotkey, free: bool, now: i64) {
        let Some(s) = self.settings.as_mut().filter(|s| s.recording()) else { return };
        if free {
            self.hotkey = Some(key);
            self.hotkey_refused = false;
            s.shortcut = Shortcut::Rest;
        } else {
            s.shortcut = Shortcut::Taken { until: now + TAKEN_MS };
        }
        self.dirty = true;
    }

    pub(super) fn shortcut_wake(&self) -> Option<i64> {
        match self.settings.as_ref()?.shortcut {
            Shortcut::Taken { until } => Some(until),
            _ => None,
        }
    }

    pub(super) fn shortcut_tick(&mut self, now: i64) {
        if let Some(s) = self.settings.as_mut()
            && matches!(s.shortcut, Shortcut::Taken { until } if now >= until)
        {
            s.shortcut = Shortcut::Rest;
            self.dirty = true;
        }
    }

    /// A button went down on the card or on the panel: the user is back.
    pub(super) fn come_back(&mut self) {
        if let Some(s) = self.settings.as_mut() {
            s.away = false;
        }
    }

    // ---- the card ----

    pub(super) fn hover_settings(&mut self, hit: Option<SetHit>) {
        let buttons = self.buttons;
        let Some(s) = self.settings.as_ref() else { return };
        let (tab, held, leaves) = (s.tab, buttons || s.held.is_some(), hit.is_none());
        // no preview while a button is held; a pointer that left takes it along
        let tried = if held && !leaves { s.tried } else { self.try_on(tab, hit) };
        let point = match hit {
            Some(SetHit::Tab(t)) if !held => Some(t),
            _ => None,
        };
        if let Some(s) = self.settings.as_mut() {
            self.dirty |= s.hover != hit || s.point != point || s.tried != tried;
            (s.hover, s.point, s.tried) = (hit, point, tried);
        }
    }

    /// The look with what is under the pointer put on; `None` = it is what is chosen already.
    fn try_on(&self, tab: Tab, hit: Option<SetHit>) -> Option<Look> {
        let mut look = self.look;
        match (hit?, tab) {
            (SetHit::Theme(i), Tab::Themes) if i != look.circle() => look.dress(i),
            (SetHit::Swatch(choice), Tab::Group(g)) if choice != look.groups[g as usize].choice => look.wear(g, choice, self.windows),
            (SetHit::Same, Tab::Group(g)) if g.can_follow() && look.groups[g as usize].choice != Choice::Same => {
                look.wear(g, Choice::Same, self.windows);
            }
            _ => return None,
        }
        (look != self.look).then_some(look)
    }

    pub(super) fn click_settings(&mut self, hit: SetHit, now: i64, fx: &mut Vec<Effect>) {
        if hit != SetHit::Hotkey {
            self.cancel_recording();
        }
        let windows = self.windows;
        let Some(s) = self.settings.as_mut() else { return };
        // a line has its own events, empty space does nothing
        if matches!(hit, SetHit::Line(_) | SetHit::Body) {
            return;
        }
        s.tried = None;
        self.dirty = true;
        match (hit, s.tab) {
            (SetHit::Tab(t), _) => {
                s.tab = t;
                s.turn.clear();
            }
            (SetHit::Theme(i), Tab::Themes) => self.look.dress(i),
            (SetHit::Swatch(choice), Tab::Group(g)) => self.look.wear(g, choice, windows),
            (SetHit::Same, Tab::Group(g)) if g.can_follow() => self.look.wear(g, Choice::Same, windows),
            (SetHit::Games, _) => self.dispatch(Msg::GamesOnce(!self.core.games_once), now, fx),
            (SetHit::Autostart, _) => fx.push(Effect::ToggleAutostart),
            (SetHit::Hotkey, _) => {
                s.shortcut = match s.shortcut {
                    Shortcut::Recording => Shortcut::Rest,
                    Shortcut::Rest | Shortcut::Taken { .. } => Shortcut::Recording,
                };
            }
            _ => {}
        }
    }

    /// The group whose colour a line changes; the lines of a colour are only on the tab of a group.
    fn line_group(&self, line: LookLine) -> Option<Group> {
        match (self.settings.as_ref()?.tab, line) {
            (Tab::Group(g), _) => Some(g),
            (Tab::Themes, LookLine::Glass) => Some(Group::Ground),
            (Tab::Themes, _) => None,
        }
    }

    pub(super) fn press_settings(&mut self, hit: SetHit, along: f32) {
        self.come_back();
        // a press on the shortcut row itself lets its click toggle recording
        if hit != SetHit::Hotkey {
            self.cancel_recording();
        }
        let SetHit::Line(line) = hit else { return };
        if self.line_group(line).is_none() {
            return;
        }
        let before = self.look;
        if let Some(s) = self.settings.as_mut() {
            (s.held, s.tried) = (Some((line, before)), None);
        }
        self.drag_settings(along);
    }

    pub(super) fn drag_settings(&mut self, along: f32) {
        let Some((line, _)) = self.settings.as_ref().and_then(|s| s.held) else { return };
        let max = line_max(line);
        self.slide_line(line, (along * max as f32 + 0.5).floor().clamp(0.0, max as f32) as i32);
    }

    pub(super) fn release_settings(&mut self) {
        if let Some(s) = self.settings.as_mut() {
            self.dirty |= s.held.take().is_some();
        }
    }

    fn slide_line(&mut self, line: LookLine, value: i32) {
        let Some(group) = self.line_group(line) else { return };
        self.look.slide(group, line, value, self.windows);
        self.dirty = true;
    }

    /// The wheel over a line moves it by its step.
    pub(super) fn wheel_settings(&mut self, hit: SetHit, notches: f32) {
        let SetHit::Line(line) = hit else { return };
        let Some(group) = self.line_group(line) else { return };
        let (hue, strength) = self.look.lines(group, self.windows);
        let glass = self.look.glass;
        let Some(s) = self.settings.as_mut() else { return };
        if s.turned_line != line {
            s.turned_line = line;
            s.turn.clear();
        }
        let Some(dir) = s.turn.add(notches) else { return };
        let (at, step) = match line {
            LookLine::Hue => (i32::from(hue), WHEEL_HUE),
            LookLine::Strength => (i32::from(strength), WHEEL_STRENGTH),
            LookLine::Glass => (i32::from(glass), WHEEL_GLASS),
        };
        self.slide_line(line, (at + dir as i32 * step).clamp(0, line_max(line)));
    }

    pub(super) fn set_autostart(&mut self, on: bool) {
        if let Some(s) = self.settings.as_mut() {
            self.dirty |= s.autostart != on;
            s.autostart = on;
        }
    }

    // ---- the panel as their picture ----

    /// A click on the panel chooses the group of what is under the pointer and does nothing else there.
    pub(super) fn choose_from_panel(&mut self, now: i64) {
        let Some((x, y)) = self.pointer_on_card() else { return };
        let group = ui::group_at(&self.expanded(0, now), &self.arc(), x, y);
        if let Some(s) = self.settings.as_mut() {
            (s.tab, s.tried) = (Tab::Group(group), None);
            s.turn.clear();
            self.dirty = true;
        }
    }

    /// True when the panel shows something else than what there is, to show what the tab colours:
    /// under Running a running timer, under Presets the screen before the start.
    pub(super) fn stands_in(&self) -> bool {
        let Some(s) = self.settings.as_ref() else { return false };
        let kind = self.core.get(self.view).kind;
        match s.tab {
            Tab::Group(Group::Arc) => matches!(kind, Kind::Idle | Kind::Paused),
            Tab::Group(Group::Presets) => kind != Kind::Idle,
            _ => false,
        }
    }

    /// The countdown as the panel shows it. Nothing of the real one is started or stopped.
    pub(super) fn shown_countdown(&self, now: i64) -> Cow<'_, Countdown> {
        let c = self.core.get(self.view);
        if !self.stands_in() {
            return Cow::Borrowed(c);
        }
        let arc = self.settings.as_ref().is_some_and(|s| s.tab == Tab::Group(Group::Arc));
        Cow::Owned(if arc { running(c, now) } else { Countdown { kind: Kind::Idle, ..c.clone() } })
    }

    pub(super) fn hot_group(&self, idle: bool) -> Option<Group> {
        let Some(Tab::Group(g)) = self.settings.as_ref()?.point else { return None };
        // what is not on the panel now cannot be the only bright thing there
        let absent = if idle { Group::Arc } else { Group::Presets };
        (g != Group::Hover && g != absent).then_some(g)
    }

    /// Under Hover a pointer walks over the panel, unless the real one is there.
    pub(super) fn walked(&self, main: &Main, now: i64) -> Option<Hit> {
        let s = self.settings.as_ref()?;
        if s.point.unwrap_or(s.tab) != Tab::Group(Group::Hover) || self.panel_drag || self.pointer_over_panel() {
            return None;
        }
        let start = matches!(main, Main::Pick { .. }).then_some(Hit::Start);
        let things: Vec<Hit> = ui::row_hits(main).into_iter().chain(start).chain([Hit::Pin, Hit::Level]).collect();
        Some(things[now.div_euclid(WALK_MS) as usize % things.len()])
    }

    fn pointer_over_panel(&self) -> bool {
        let ex = self.rects().1;
        let on_round = self.rounds.open && self.pointer_on_card().is_some_and(|(x, y)| self.arc().hit(x, y).is_some());
        self.pointer.is_some_and(|p| inside(ex, p)) || on_round
    }

    /// When the drawn pointer steps on.
    pub(super) fn walk_wake(&self, now: i64) -> Option<i64> {
        self.settings.as_ref()?;
        let v = self.expanded(0, now);
        v.lit.map(|_| (now.div_euclid(WALK_MS) + 1) * WALK_MS)
    }

    // ---- motion on the panel ----

    /// Sends the dimming and the drawn pointer on their way to what is wanted now.
    pub(super) fn settings_motion(&mut self, now: i64) {
        if self.settings.is_none() {
            return;
        }
        let v = self.expanded(0, now);
        let arc = self.arc();
        // the buttons with a ground of their own change at once, as they do without the settings
        let ring = matches!(v.main, Main::Ring { .. });
        let at = v.lit.and_then(|hit| {
            let r = ui::button(&v, &arc, hit)?;
            Some((hit, r.x + r.w * GHOST_AT.0, r.y + r.h * GHOST_AT.1))
        });
        let Some(s) = self.settings.as_mut() else { return };
        for group in [Group::Accent, Group::Arc, Group::Presets, Group::Controls, Group::Labels] {
            let want = if v.hot.is_some_and(|hot| hot != group) { 1.0 } else { 0.0 };
            let tween = &mut s.shade[group as usize];
            if tween.target() == want {
                continue;
            }
            if group == Group::Presets || (group == Group::Controls && ring) {
                tween.jump(want);
            } else {
                tween.set(want, now, 0);
            }
            self.dirty = true;
        }
        let Some((hit, x, y)) = at else {
            if s.ghost.take().is_some() {
                self.dirty = true;
            }
            return;
        };
        match &mut s.ghost {
            Some((on, gx, gy)) if *on == hit => {
                if (gx.target(), gy.target()) != (x, y) {
                    gx.jump(x);
                    gy.jump(y);
                    self.dirty = true;
                }
                return;
            }
            Some((on, gx, gy)) => {
                *on = hit;
                gx.set(x, now, 0);
                gy.set(y, now, 0);
            }
            none => {
                let mut to = (Tween::eased(WALK_GLIDE_MS), Tween::eased(WALK_GLIDE_MS));
                to.0.jump(x);
                to.1.jump(y);
                *none = Some((hit, to.0, to.1));
            }
        }
        s.lit.jump(0.0);
        s.lit.set(1.0, now, WALK_LIGHT_MS);
        self.dirty = true;
    }

    /// The parts of the picture of the panel that move: what is dimmed, how lit the thing under the drawn
    /// pointer is, and where that pointer stands.
    pub(super) fn settings_picture(&self, lit: Option<Hit>, now: i64) -> ([f32; GROUPS], f32, Option<(f32, f32)>) {
        let Some(s) = &self.settings else { return ([0.0; GROUPS], 0.0, None) };
        let shade = s.shade.map(|t| t.value(now));
        match &s.ghost {
            Some((on, x, y)) => (shade, if lit == Some(*on) { s.lit.value(now) } else { 0.0 }, Some((x.value(now), y.value(now)))),
            None => (shade, 0.0, None),
        }
    }

    /// Those of them that are still on their way.
    pub(super) fn settings_tweens(&self) -> impl Iterator<Item = &Tween> {
        let walk = self.settings.iter().filter_map(|s| s.ghost.as_ref().map(|(_, x, y)| [x, y, &s.lit])).flatten();
        self.settings.iter().flat_map(|s| s.shade.iter()).chain(walk)
    }

    // ---- what to draw ----

    /// The card of the settings, while they are open.
    pub fn settings(&self) -> Option<view::Settings> {
        let s = self.settings.as_ref()?;
        let (worn, chosen, windows) = (*self.look(), self.look, self.windows);
        let place = card_place(&self.place, self.screen);
        let name = s.point.unwrap_or(s.tab);

        let mut themes = Vec::new();
        let mut swatches = Vec::new();
        let mut lines = Vec::new();
        let (mut same, mut mark, mut hue) = (None, None, 0);
        let glass = SetLine { line: LookLine::Glass, at: f32::from(worn.glass) / f32::from(MAX_GLASS), rest: false };
        match s.tab {
            Tab::Themes => {
                themes = (0..READY).map(|i| [Group::Ground, Group::Arc, Group::Accent].map(|g| g.ready()[i])).collect();
                themes.extend(chosen.mix_face(windows));
            }
            Tab::Group(g) => {
                let choices = (0..READY as u8).map(Choice::Ready).chain([Choice::Windows, Choice::Own]);
                swatches = choices
                    .map(|choice| {
                        let mut one = worn;
                        one.groups[g as usize].choice = choice;
                        let face = match one.pick(g, windows) {
                            _ if choice == Choice::Own => None,
                            colour => colour,
                        };
                        (choice, face.map_or(Face::Wheel, |c| Face::Colour(look::bytes(c))))
                    })
                    .collect();
                mark = Some(chosen.groups[g as usize].choice);
                same = (g.can_follow() && name == s.tab).then_some(chosen.groups[g as usize].choice == Choice::Same);
                let (h, strength) = worn.lines(g, windows);
                hue = h;
                let rest = worn.groups[g as usize].choice != Choice::Own;
                lines.push(SetLine { line: LookLine::Hue, at: f32::from(h) / f32::from(MAX_HUE), rest });
                lines.push(SetLine { line: LookLine::Strength, at: f32::from(strength) / f32::from(MAX_STRENGTH), rest });
            }
        }
        lines.push(glass);

        Some(view::Settings {
            rect: place.rect,
            right: place.right,
            tab: s.tab,
            name,
            same,
            faint: Group::ALL.map(|g| worn.faint(g, windows)),
            // a ground of his own is the wheel, as its circle among the colours is
            ground: match worn.groups[Group::Ground as usize].choice {
                Choice::Own => Face::Wheel,
                _ => Face::Colour(look::bytes(worn.picked(windows).ground)),
            },
            themes,
            ring: chosen.circle(),
            swatches,
            chosen: mark,
            lines,
            hue,
            games: self.core.games_once,
            autostart: s.autostart,
            shortcut: match s.shortcut {
                Shortcut::Rest if self.hotkey_refused => view::Shortcut::Taken,
                Shortcut::Rest => view::Shortcut::Is(self.hotkey.map(Hotkey::label)),
                Shortcut::Recording => view::Shortcut::Recording,
                Shortcut::Taken { .. } => view::Shortcut::Taken,
            },
            hover: s.hover,
            held: s.held.map(|(line, _)| line),
        })
    }
}
