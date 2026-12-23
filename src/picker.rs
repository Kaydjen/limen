//! Setting the time: three reels turned by wheel, drag or a click on a neighbour, and typing.
//! A reel has a position in rows; the value changes at once and the position follows.

use crate::consts::*;
use crate::core::Id;
use crate::view::Col;

/// What the app must do with the countdown after a picker call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Arm(Id, i64),
    Start(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Backspace,
    Left,
    Right,
    Up,
    Down,
    Tab,
    ShiftTab,
    Colon,
    Space,
    Enter,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reel {
    pub pos: f32,
    pub to: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    pub col: Col,
    pub text: Option<String>,
    /// The armed time to come back to on Escape.
    pub was: i64,
    pub id: Id,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    col: Col,
    from: f32,
    moved: bool,
}

/// The armed seconds as the picker sees them while it works, and what it asked for so far.
struct Work {
    armed: i64,
    outs: Vec<Out>,
}

impl Work {
    fn new(armed: i64) -> Work {
        Work { armed, outs: Vec::new() }
    }

    fn arm(&mut self, id: Id, secs: i64) {
        self.armed = secs.clamp(0, MAX_SECS);
        self.outs.push(Out::Arm(id, secs));
    }
}

pub fn parts(armed: i64) -> [i64; 3] {
    [armed / 3600, armed / 60 % 60, armed % 60]
}

fn compose(v: [i64; 3]) -> i64 {
    v[0] * 3600 + v[1] * 60 + v[2]
}

fn modulo(v: i64, n: i64) -> i64 {
    v.rem_euclid(n)
}

/// JavaScript-style rounding: halves go up.
fn round(v: f32) -> i64 {
    (v + 0.5).floor() as i64
}

#[derive(Clone, Debug, Default)]
pub struct Picker {
    reels: [Reel; 3],
    wheel_sum: f32,
    drag: Option<Drag>,
    edit: Option<Editing>,
    dropped_at: Option<i64>,
}

impl Default for Reel {
    fn default() -> Reel {
        Reel { pos: 0.0, to: 0.0 }
    }
}

impl Picker {
    pub fn reels(&self) -> [f32; 3] {
        [self.reels[0].pos, self.reels[1].pos, self.reels[2].pos]
    }

    pub fn editing(&self) -> Option<&Editing> {
        self.edit.as_ref()
    }

    /// A drag that has moved counts as typing: the panel stays open.
    pub fn dragging(&self) -> bool {
        self.drag.is_some_and(|d| d.moved)
    }

    pub fn dropped_at(&self) -> Option<i64> {
        self.dropped_at
    }

    /// The reels follow a value that was changed from outside (typed, reset, the other countdown): no turning.
    pub fn sync(&mut self, armed: i64) {
        let v = parts(armed);
        for col in Col::ALL {
            let r = &mut self.reels[col.index()];
            if modulo(round(r.to), col.size()) != v[col.index()] {
                r.pos = v[col.index()] as f32;
                r.to = r.pos;
            }
        }
    }

    /// Shows another value without turning.
    pub fn jump(&mut self, secs: i64) {
        self.reels = parts(secs).map(|v| Reel { pos: v as f32, to: v as f32 });
        self.wheel_sum = 0.0;
    }

    /// Turns each reel to this value the short way; arming it is up to the caller.
    pub fn turn_to(&mut self, secs: i64) {
        let v = parts(secs);
        for col in Col::ALL {
            let r = &mut self.reels[col.index()];
            let (at, size) = (round(r.to), col.size());
            let d = modulo(v[col.index()] - at, size);
            r.to = (at + if d > size / 2 { d - size } else { d }) as f32;
        }
    }

    pub fn animating(&self) -> bool {
        self.reels.iter().any(|r| (r.to - r.pos).abs() > 0.004)
    }

    /// One animation frame after `dt` ms; false when every reel has arrived.
    pub fn frame(&mut self, dt: f32) -> bool {
        let k = 1.0 - (-dt.clamp(0.0, 50.0) / 45.0).exp();
        let mut moving = false;
        for r in &mut self.reels {
            let d = r.to - r.pos;
            if d.abs() > 0.004 {
                r.pos += d * k;
                moving = true;
            } else {
                r.pos = r.to;
            }
        }
        moving
    }

    fn turn(&mut self, w: &mut Work, id: Id, col: Col, to: f32) {
        self.reels[col.index()].to = to;
        let mut v = parts(w.armed);
        v[col.index()] = modulo(round(to), col.size());
        w.arm(id, compose(v));
    }

    fn step_in(&mut self, w: &mut Work, id: Id, col: Col, dir: i64) {
        self.commit_in(w);
        let to = round(self.reels[col.index()].to) + dir;
        self.turn(w, id, col, to as f32);
    }

    pub fn step(&mut self, id: Id, col: Col, dir: i64, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        self.step_in(&mut w, id, col, dir);
        w.outs
    }

    /// `notches` > 0 turns the value up. A full notch is one row; smaller steps add up and a
    /// change of direction starts again.
    pub fn wheel(&mut self, id: Id, col: Col, notches: f32, armed: i64) -> Vec<Out> {
        let same = notches.signum() == self.wheel_sum.signum() && self.wheel_sum != 0.0;
        self.wheel_sum = if same { self.wheel_sum + notches } else { notches };
        if self.wheel_sum.abs() < 1.0 - 1e-4 {
            return Vec::new();
        }
        let dir = if self.wheel_sum > 0.0 { 1 } else { -1 };
        self.wheel_sum = 0.0;
        self.step(id, col, dir, armed)
    }

    pub fn press(&mut self, col: Col) {
        self.drag = Some(Drag { col, from: self.reels[col.index()].to, moved: false });
    }

    /// The pointer moved `dy` px (down is positive) since the press.
    pub fn drag_to(&mut self, id: Id, col: Col, dy: f32, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        if self.drag.is_none() {
            self.press(col);
        }
        let Some(mut d) = self.drag else { return w.outs };
        if !d.moved && dy.abs() < DRAG_START {
            return w.outs;
        }
        if !d.moved {
            d.moved = true;
            self.drag = Some(d);
            self.commit_in(&mut w);
        }
        let to = d.from - dy / ROW;
        self.reels[d.col.index()].pos = to;
        self.turn(&mut w, id, d.col, to);
        w.outs
    }

    pub fn drop_drag(&mut self, id: Id, armed: i64, now: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        let Some(d) = self.drag.take() else { return w.outs };
        if d.moved {
            let to = round(self.reels[d.col.index()].to) as f32;
            self.turn(&mut w, id, d.col, to);
            self.dropped_at = Some(now);
        }
        w.outs
    }

    /// A click on a reel: a neighbour turns it, the middle number starts typing.
    pub fn click(&mut self, id: Id, col: Col, row: i32, idle: bool, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        if row != 0 && self.edit.is_none() {
            self.step_in(&mut w, id, col, row.signum() as i64);
        } else {
            self.edit_in(&mut w, id, col, idle);
        }
        w.outs
    }

    pub fn edit(&mut self, id: Id, col: Col, idle: bool, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        self.edit_in(&mut w, id, col, idle);
        w.outs
    }

    fn edit_in(&mut self, w: &mut Work, id: Id, col: Col, idle: bool) {
        if !idle {
            return;
        }
        self.commit_in(w);
        self.edit = Some(Editing { col, text: None, was: w.armed, id });
    }

    /// 90 typed as minutes = 1:30:00.
    fn commit_in(&mut self, w: &mut Work) {
        let Some(e) = self.edit.take() else { return };
        let typed = e.text.as_deref().filter(|t| !t.is_empty());
        if let Some(n) = typed.and_then(|t| t.parse::<i64>().ok()) {
            let mut v = parts(w.armed);
            v[e.col.index()] = n;
            w.arm(e.id, compose(v));
        }
    }

    pub fn commit(&mut self, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        self.commit_in(&mut w);
        w.outs
    }

    /// Drop what was typed without arming it.
    pub fn discard_edit(&mut self) {
        self.edit = None;
    }

    pub fn cancel(&mut self, armed: i64) -> Vec<Out> {
        let mut w = Work::new(armed);
        if let Some(e) = self.edit.take() {
            w.arm(e.id, e.was);
        }
        w.outs
    }

    /// Typing. Returns whether the key was used, and what to do with the countdown.
    pub fn key(&mut self, key: Key, idle: bool, armed: i64) -> (bool, Vec<Out>) {
        let mut w = Work::new(armed);
        let Some(e) = self.edit.clone() else { return (false, w.outs) };
        let used = self.key_in(&mut w, e, key, idle);
        (used, w.outs)
    }

    fn go(&mut self, w: &mut Work, e: &Editing, d: i64, idle: bool) {
        let col = Col::ALL[modulo(e.col.index() as i64 + d, 3) as usize];
        self.edit_in(w, e.id, col, idle);
        if let Some(n) = self.edit.as_mut() {
            n.was = e.was;
        }
    }

    fn key_in(&mut self, w: &mut Work, e: Editing, key: Key, idle: bool) -> bool {
        match key {
            Key::Digit(n) => self.digit(w, e, n, idle),
            Key::Backspace => self.backspace(w.armed),
            Key::Left | Key::ShiftTab => self.go(w, &e, -1, idle),
            Key::Right | Key::Tab | Key::Colon | Key::Space => self.go(w, &e, 1, idle),
            Key::Up | Key::Down => {
                self.step_in(w, e.id, e.col, if key == Key::Up { 1 } else { -1 });
                self.go(w, &e, 0, idle);
            }
            Key::Enter => {
                self.commit_in(w);
                w.outs.push(Out::Start(e.id));
            }
            Key::Escape => {
                self.edit = None;
                w.arm(e.id, e.was);
            }
        }
        true
    }

    fn digit(&mut self, w: &mut Work, e: Editing, n: u8, idle: bool) {
        let typed = e.text.clone().unwrap_or_default();
        let text = if typed.len() < 2 { format!("{typed}{n}") } else { n.to_string() };
        let full = text.len() == 2;
        if let Some(cur) = self.edit.as_mut() {
            cur.text = Some(text.clone());
        }
        if full && e.col != Col::Seconds {
            let moved = Editing { text: Some(text), ..e };
            self.go(w, &moved, 1, idle);
        }
    }

    fn backspace(&mut self, armed: i64) {
        let Some(cur) = self.edit.as_mut() else { return };
        let mut t = cur.text.clone().unwrap_or_else(|| parts(armed)[cur.col.index()].to_string());
        t.pop();
        cur.text = Some(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Id = Id::Main;

    /// A picker wired to a number that plays the part of the countdown's armed time.
    struct Rig {
        p: Picker,
        armed: i64,
    }

    impl Rig {
        fn new(armed: i64) -> Rig {
            let mut r = Rig { p: Picker::default(), armed };
            r.p.sync(armed);
            r
        }

        fn apply(&mut self, outs: Vec<Out>) -> bool {
            let mut started = false;
            for o in outs {
                match o {
                    Out::Arm(_, s) => self.armed = s.clamp(0, MAX_SECS),
                    Out::Start(_) => started = true,
                }
            }
            self.p.sync(self.armed);
            started
        }

        fn key(&mut self, k: Key) -> bool {
            let (_, outs) = self.p.key(k, true, self.armed);
            self.apply(outs)
        }

        fn click(&mut self, col: Col, row: i32) {
            let outs = self.p.click(ID, col, row, true, self.armed);
            self.apply(outs);
        }

        fn type_digits(&mut self, ds: &[u8]) {
            for d in ds {
                self.key(Key::Digit(*d));
            }
        }
    }

    #[test]
    fn a_click_on_a_neighbour_turns_the_reel() {
        let mut r = Rig::new(25 * 60);
        r.click(Col::Minutes, 1);
        assert_eq!(r.armed, 26 * 60);
        r.click(Col::Minutes, -1);
        r.click(Col::Minutes, -1);
        assert_eq!(r.armed, 24 * 60);
    }

    #[test]
    fn reels_wrap_without_carrying() {
        let mut r = Rig::new(59);
        r.click(Col::Seconds, 1);
        assert_eq!(r.armed, 0);
        r.click(Col::Seconds, -1);
        assert_eq!(r.armed, 59);
        let mut r = Rig::new(0);
        r.click(Col::Hours, -1);
        assert_eq!(r.armed, 23 * 3600);
    }

    #[test]
    fn small_wheel_steps_add_up_and_a_change_of_direction_resets() {
        let mut r = Rig::new(10 * 60);
        for _ in 0..3 {
            let o = r.p.wheel(ID, Col::Minutes, 0.3, r.armed);
            r.apply(o);
        }
        assert_eq!(r.armed, 10 * 60);
        let o = r.p.wheel(ID, Col::Minutes, 0.3, r.armed);
        r.apply(o);
        assert_eq!(r.armed, 11 * 60);
        let o = r.p.wheel(ID, Col::Minutes, 0.6, r.armed);
        r.apply(o);
        let o = r.p.wheel(ID, Col::Minutes, -0.6, r.armed);
        r.apply(o);
        assert_eq!(r.armed, 11 * 60);
        let o = r.p.wheel(ID, Col::Minutes, -1.0, r.armed);
        r.apply(o);
        assert_eq!(r.armed, 10 * 60);
    }

    #[test]
    fn frames_move_the_reel_toward_the_target_and_stop() {
        let mut r = Rig::new(0);
        r.click(Col::Minutes, 1);
        assert!(r.p.animating());
        let mut frames = 0;
        while r.p.frame(16.0) {
            frames += 1;
            assert!(frames < 200);
        }
        assert_eq!(r.p.reels()[1], 1.0);
        assert!(!r.p.animating());
        let mut r = Rig::new(0);
        r.click(Col::Minutes, 1);
        r.p.frame(45.0);
        let pos = r.p.reels()[1];
        assert!((pos - (1.0 - (-1.0f32).exp())).abs() < 1e-5, "{pos}");
    }

    #[test]
    fn drag_turns_and_snaps_on_drop() {
        let mut r = Rig::new(10 * 60);
        r.p.press(Col::Minutes);
        let o = r.p.drag_to(ID, Col::Minutes, -2.0, r.armed);
        assert!(o.is_empty() && !r.p.dragging());
        let o = r.p.drag_to(ID, Col::Minutes, -ROW * 2.4, r.armed);
        r.apply(o);
        assert!(r.p.dragging());
        assert_eq!(r.armed, 12 * 60);
        let o = r.p.drop_drag(ID, r.armed, 500);
        r.apply(o);
        assert!((r.p.reels()[1] - 12.4).abs() < 1e-4);
        assert_eq!(r.p.dropped_at(), Some(500));
        assert!(!r.p.dragging());
    }

    #[test]
    fn typing_two_digits_goes_on_to_the_next_column() {
        let mut r = Rig::new(0);
        r.p.edit(ID, Col::Hours, true, 0);
        r.type_digits(&[1, 2]);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Minutes));
        r.type_digits(&[3, 4]);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Seconds));
        r.type_digits(&[5, 6]);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Seconds));
        r.key(Key::Enter);
        assert_eq!(r.armed, 12 * 3600 + 34 * 60 + 56);
    }

    #[test]
    fn ninety_minutes_is_one_thirty() {
        let mut r = Rig::new(0);
        r.p.edit(ID, Col::Minutes, true, 0);
        r.type_digits(&[9, 0]);
        assert_eq!(r.armed, 90 * 60);
        assert_eq!(parts(r.armed), [1, 30, 0]);
    }

    #[test]
    fn values_clamp_to_the_maximum() {
        let mut r = Rig::new(0);
        r.p.edit(ID, Col::Hours, true, 0);
        r.type_digits(&[9, 9]);
        assert_eq!(r.armed, MAX_SECS);
    }

    #[test]
    fn tab_colon_space_arrows_move_and_shift_tab_goes_back() {
        let mut r = Rig::new(0);
        r.p.edit(ID, Col::Hours, true, 0);
        for k in [Key::Tab, Key::Colon, Key::Space] {
            r.key(k);
        }
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Hours));
        r.key(Key::ShiftTab);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Seconds));
        r.key(Key::Right);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Hours));
        r.key(Key::Left);
        assert_eq!(r.p.editing().map(|e| e.col), Some(Col::Seconds));
    }

    #[test]
    fn up_and_down_change_the_value_and_keep_typing() {
        let mut r = Rig::new(5 * 60);
        r.p.edit(ID, Col::Minutes, true, r.armed);
        r.key(Key::Up);
        assert_eq!(r.armed, 6 * 60);
        assert_eq!(r.p.editing().map(|e| (e.col, e.text.clone())), Some((Col::Minutes, None)));
        r.key(Key::Down);
        r.key(Key::Down);
        assert_eq!(r.armed, 4 * 60);
    }

    #[test]
    fn backspace_cuts_the_shown_number() {
        let mut r = Rig::new(25 * 60);
        r.p.edit(ID, Col::Minutes, true, r.armed);
        r.key(Key::Backspace);
        assert_eq!(r.p.editing().and_then(|e| e.text.clone()), Some("2".into()));
        r.key(Key::Backspace);
        r.key(Key::Backspace);
        assert_eq!(r.p.editing().and_then(|e| e.text.clone()), Some(String::new()));
        let o = r.p.commit(r.armed);
        assert!(o.is_empty());
    }

    #[test]
    fn escape_restores_the_old_time_also_after_moving_between_columns() {
        let mut r = Rig::new(25 * 60);
        r.p.edit(ID, Col::Minutes, true, r.armed);
        r.type_digits(&[1, 0]);
        r.type_digits(&[3, 3]);
        assert_ne!(r.armed, 25 * 60);
        r.key(Key::Escape);
        assert_eq!(r.armed, 25 * 60);
        assert!(r.p.editing().is_none());
    }

    #[test]
    fn enter_starts_and_ignored_keys_are_not_used_without_typing() {
        let mut r = Rig::new(60);
        assert_eq!(r.p.key(Key::Enter, true, 60), (false, vec![]));
        r.p.edit(ID, Col::Minutes, true, 60);
        assert!(r.key(Key::Enter));
        assert!(r.p.editing().is_none());
    }

    #[test]
    fn jump_shows_a_value_at_once_and_turn_to_goes_the_short_way() {
        let mut p = Picker::default();
        p.jump(3600 + 55 * 60);
        assert_eq!(p.reels(), [1.0, 55.0, 0.0]);
        assert!(!p.animating());
        p.turn_to(5 * 60);
        assert!(p.animating());
        while p.frame(16.0) {}
        assert_eq!(p.reels(), [0.0, 65.0, 0.0]);
    }

    #[test]
    fn editing_is_refused_when_not_idle() {
        let mut p = Picker::default();
        p.edit(ID, Col::Minutes, false, 60);
        assert!(p.editing().is_none());
    }
}
