//! The two countdowns. Pure: `update` takes the state, a message and the time (ms on a monotonic
//! clock that counts sleep) and returns the new state and what the shell must do.

use crate::consts::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Main,
    Second,
}

impl Id {
    pub const ALL: [Id; 2] = [Id::Main, Id::Second];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn other(self) -> Id {
        if self == Id::Main { Id::Second } else { Id::Main }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Countdown {
    pub kind: Kind,
    /// Seconds set for the next start.
    pub armed: i64,
    /// Seconds it was started with; decides which interval is offered after the end.
    pub base: i64,
    /// A finished countdown the user has seen: it stops repeating.
    pub ack: bool,
    pub total_ms: i64,
    /// When it ends (running only).
    pub deadline: i64,
    /// Time left (paused only).
    pub left_ms: i64,
    pub ended_at: i64,
}

impl Countdown {
    pub fn idle(armed: i64) -> Countdown {
        Countdown {
            kind: Kind::Idle,
            armed,
            base: armed,
            ack: false,
            total_ms: armed * 1000,
            deadline: 0,
            left_ms: 0,
            ended_at: 0,
        }
    }
}

/// The repeat that rings while something waits finished.
#[derive(Clone, Debug, PartialEq)]
pub struct Repeat {
    pub n: u32,
    pub next: i64,
    pub gap: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub cd: [Countdown; 2],
    pub vol: [i64; 2],
    pub muted: [bool; 2],
    pub pinned: bool,
    pub repeat: Option<Repeat>,
}

impl Default for State {
    fn default() -> State {
        State {
            cd: [Countdown::idle(DEF_MAIN_SECS), Countdown::idle(DEF_SECOND_SECS)],
            vol: [VOLUME_DEF; 2],
            muted: [false; 2],
            pinned: false,
            repeat: None,
        }
    }
}

impl State {
    pub fn get(&self, id: Id) -> &Countdown {
        &self.cd[id.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    /// Only from idle; `None` starts the armed time.
    Start { id: Id, secs: Option<i64> },
    Pause(Id),
    Resume(Id),
    Add5(Id),
    Reset(Id),
    Arm { id: Id, secs: i64 },
    /// The wheel on the ring: one minute more or less of the time left.
    WheelLeft { id: Id, dir: i64 },
    Next(Id),
    Plus5(Id),
    Dismiss(Id),
    Ack(Id),
    Vol { id: Id, dir: i64 },
    Mute(Id),
    Pin(bool),
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChimeKind {
    Finish,
    Repeat,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fx {
    Chime { kind: ChimeKind, vol: f64, ids: Vec<Id> },
    Finished(Id),
    /// The volume was changed: sound the new level once the wheel has settled.
    PreviewChime(Id),
}

pub fn remaining_ms(c: &Countdown, now: i64) -> i64 {
    match c.kind {
        Kind::Running => (c.deadline - now).max(0),
        Kind::Paused => c.left_ms,
        Kind::Idle => c.armed * 1000,
        Kind::Finished => 0,
    }
}

/// Whole seconds shown: rounded up, so 0:00 appears only at the end.
pub fn remaining(c: &Countdown, now: i64) -> i64 {
    (remaining_ms(c, now) + 999).div_euclid(1000)
}

pub fn eff_vol(s: &State, id: Id) -> i64 {
    if s.muted[id.index()] { 0 } else { s.vol[id.index()] }
}

pub fn active(c: &Countdown) -> bool {
    matches!(c.kind, Kind::Running | Kind::Paused)
}

/// Finished countdowns, the one that ended first first.
pub fn finished_ids(s: &State) -> Vec<Id> {
    let mut ids: Vec<Id> = Id::ALL.into_iter().filter(|i| s.get(*i).kind == Kind::Finished).collect();
    ids.sort_by(|a, b| {
        let (ea, eb) = (s.get(*a).ended_at, s.get(*b).ended_at);
        ea.cmp(&eb).then(if *a == Id::Main { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater })
    });
    ids
}

/// Finished and not yet seen by the user.
pub fn waiting_ids(s: &State) -> Vec<Id> {
    finished_ids(s).into_iter().filter(|i| !s.get(*i).ack).collect()
}

/// Minutes offered after the end, by the duration it was started with, so +5 on a work
/// interval still leads to a break.
pub fn next_min(c: &Countdown) -> i64 {
    if c.base >= LONG_FROM_MIN * 60 { NEXT_LONG_MIN } else { NEXT_SHORT_MIN }
}

fn run(c: &mut Countdown, secs: i64, now: i64) {
    c.kind = Kind::Running;
    c.deadline = now + secs * 1000;
    c.total_ms = secs * 1000;
    c.left_ms = 0;
}

fn end_repeat_if_done(s: &mut State) {
    if waiting_ids(s).is_empty() {
        s.repeat = None;
    }
}

fn wheel_left(c: &mut Countdown, dir: i64, now: i64) {
    if !active(c) {
        return;
    }
    let left = remaining_ms(c, now);
    let new_left = if dir > 0 {
        (left + 60_000).min(left.max(MAX_SECS * 1000))
    } else if left - 60_000 >= 60_000 {
        left - 60_000
    } else {
        left.min(60_000)
    };
    c.total_ms += new_left - left;
    if c.kind == Kind::Running {
        c.deadline = now + new_left;
    } else {
        c.left_ms = new_left;
    }
}

fn tick(s: &mut State, now: i64, fx: &mut Vec<Fx>) {
    for id in Id::ALL {
        let c = &mut s.cd[id.index()];
        if c.kind == Kind::Running && now >= c.deadline {
            c.kind = Kind::Finished;
            c.ack = false;
            c.ended_at = now;
            c.deadline = 0;
            c.left_ms = 0;
            fx.push(Fx::Chime { kind: ChimeKind::Finish, vol: eff_vol(s, id) as f64, ids: vec![id] });
            fx.push(Fx::Finished(id));
            s.repeat = Some(Repeat { n: 0, next: now + REPEAT_MS, gap: REPEAT_MS });
        }
    }
    let waiting = waiting_ids(s);
    let due = s.repeat.as_ref().is_some_and(|r| !waiting.is_empty() && now >= r.next && r.n < REPEAT_MAX);
    if due {
        // One shared repeat, at the louder volume; a long gap (sleep) rings once and replays nothing.
        let v = waiting.iter().map(|i| eff_vol(s, *i)).max().unwrap_or(0);
        fx.push(Fx::Chime { kind: ChimeKind::Repeat, vol: v as f64 * REPEAT_FACTOR, ids: waiting.clone() });
        if let Some(r) = s.repeat.as_mut() {
            r.n += 1;
            r.next = now + r.gap;
        }
    }
    if s.repeat.is_some() && waiting.is_empty() {
        s.repeat = None;
    }
}

pub fn update(s0: &State, msg: Msg, now: i64) -> (State, Vec<Fx>) {
    let mut s = s0.clone();
    let mut fx = Vec::new();
    match msg {
        Msg::Start { id, secs } => {
            let c = &mut s.cd[id.index()];
            let secs = secs.unwrap_or(c.armed);
            if c.kind == Kind::Idle && secs >= 1 {
                run(c, secs, now);
                c.armed = secs;
                c.base = secs;
            }
        }
        Msg::Pause(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Running {
                c.left_ms = remaining_ms(c, now);
                c.kind = Kind::Paused;
                c.deadline = 0;
            }
        }
        Msg::Resume(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Paused {
                c.kind = Kind::Running;
                c.deadline = now + c.left_ms;
            }
        }
        Msg::Add5(id) => {
            let c = &mut s.cd[id.index()];
            match c.kind {
                Kind::Running => {
                    c.deadline += ADD_SECS * 1000;
                    c.total_ms += ADD_SECS * 1000;
                }
                Kind::Paused => {
                    c.left_ms += ADD_SECS * 1000;
                    c.total_ms += ADD_SECS * 1000;
                }
                _ => {}
            }
        }
        Msg::Reset(id) => {
            let c = &mut s.cd[id.index()];
            if active(c) {
                c.kind = Kind::Idle;
                c.deadline = 0;
                c.left_ms = 0;
            }
        }
        Msg::Arm { id, secs } => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Idle {
                c.armed = secs.clamp(0, MAX_SECS);
            }
        }
        Msg::WheelLeft { id, dir } => wheel_left(&mut s.cd[id.index()], dir, now),
        Msg::Next(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Finished && id == Id::Main {
                let secs = next_min(c) * 60;
                run(c, secs, now);
                c.base = secs;
                end_repeat_if_done(&mut s);
            }
        }
        Msg::Plus5(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Finished {
                run(c, ADD_SECS, now);
                end_repeat_if_done(&mut s);
            }
        }
        Msg::Dismiss(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Finished {
                c.kind = Kind::Idle;
                end_repeat_if_done(&mut s);
            }
        }
        Msg::Ack(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Finished {
                c.ack = true;
                end_repeat_if_done(&mut s);
            }
        }
        Msg::Vol { id, dir } => {
            let i = id.index();
            s.vol[i] = (s.vol[i] + dir * VOLUME_STEP).clamp(0, 100);
            s.muted[i] = false;
            fx.push(Fx::PreviewChime(id));
        }
        Msg::Mute(id) => s.muted[id.index()] = !s.muted[id.index()],
        Msg::Pin(on) => s.pinned = on,
        Msg::Tick => {
            tick(&mut s, now, &mut fx);
            if fx.is_empty() {
                return (s0.clone(), fx);
            }
        }
    }
    (s, fx)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Id = Id::Main;
    const SECOND: Id = Id::Second;

    fn start(s: &State, id: Id, secs: i64, now: i64) -> State {
        update(s, Msg::Start { id, secs: Some(secs) }, now).0
    }

    #[test]
    fn both_end_together() {
        let s = start(&start(&State::default(), MAIN, 60, 0), SECOND, 60, 0);
        let (s, fx) = update(&s, Msg::Tick, 60_000);
        assert_eq!(s.get(MAIN).kind, Kind::Finished);
        assert_eq!(s.get(SECOND).kind, Kind::Finished);
        let finished: Vec<_> = fx.iter().filter(|f| matches!(f, Fx::Finished(_))).collect();
        assert_eq!(finished.len(), 2);
        assert_eq!(finished_ids(&s), vec![MAIN, SECOND]);
        assert_eq!(waiting_ids(&s), vec![MAIN, SECOND]);
    }

    #[test]
    fn plus5_after_the_end_keeps_the_base() {
        let s = start(&State::default(), MAIN, 25 * 60, 0);
        let (s, _) = update(&s, Msg::Tick, 25 * 60_000);
        let (s, _) = update(&s, Msg::Plus5(MAIN), 25 * 60_000 + 10);
        assert_eq!(s.get(MAIN).kind, Kind::Running);
        assert_eq!(s.get(MAIN).base, 25 * 60);
        assert_eq!(remaining(s.get(MAIN), 25 * 60_000 + 10), 300);
        let (s, _) = update(&s, Msg::Tick, 30 * 60_000 + 10);
        assert_eq!(next_min(s.get(MAIN)), 5);
        let (s, _) = update(&s, Msg::Next(MAIN), 30 * 60_000 + 20);
        assert_eq!(remaining(s.get(MAIN), 30 * 60_000 + 20), 300);
        assert_eq!(s.get(MAIN).base, 300);
    }

    #[test]
    fn break_leads_back_to_work() {
        let s = start(&State::default(), MAIN, 300, 0);
        let (s, _) = update(&s, Msg::Tick, 300_000);
        assert_eq!(next_min(s.get(MAIN)), 25);
    }

    #[test]
    fn running_cannot_be_started_again() {
        let s = start(&State::default(), MAIN, 60, 0);
        let s2 = start(&s, MAIN, 600, 5);
        assert_eq!(s, s2);
        let (s3, _) = update(&s, Msg::Start { id: MAIN, secs: Some(0) }, 5);
        assert_eq!(s, s3);
    }

    #[test]
    fn zero_does_not_start() {
        let (s, _) = update(&State::default(), Msg::Arm { id: MAIN, secs: 0 }, 0);
        let (s2, _) = update(&s, Msg::Start { id: MAIN, secs: None }, 1);
        assert_eq!(s2.get(MAIN).kind, Kind::Idle);
    }

    #[test]
    fn pause_resume_and_add() {
        let s = start(&State::default(), MAIN, 100, 0);
        let (s, _) = update(&s, Msg::Pause(MAIN), 40_000);
        assert_eq!(remaining(s.get(MAIN), 90_000), 60);
        let (s, _) = update(&s, Msg::Add5(MAIN), 90_000);
        let (s, _) = update(&s, Msg::Resume(MAIN), 100_000);
        assert_eq!(remaining(s.get(MAIN), 100_000), 360);
        assert_eq!(s.get(MAIN).total_ms, 400_000);
    }

    #[test]
    fn long_gap_rings_once_and_replays_nothing() {
        let s = start(&State::default(), MAIN, 10, 0);
        let (s, _) = update(&s, Msg::Tick, 10_000);
        let (s, fx) = update(&s, Msg::Tick, 10_000 + 10 * REPEAT_MS);
        let repeats = fx.iter().filter(|f| matches!(f, Fx::Chime { kind: ChimeKind::Repeat, .. })).count();
        assert_eq!(repeats, 1);
        assert_eq!(s.repeat.as_ref().map(|r| r.n), Some(1));
    }

    #[test]
    fn five_repeats_then_silence_and_ack_stops() {
        let s = start(&State::default(), MAIN, 10, 0);
        let (mut s, _) = update(&s, Msg::Tick, 10_000);
        let mut rings = 0;
        for i in 1..=8 {
            let (n, fx) = update(&s, Msg::Tick, 10_000 + i * REPEAT_MS);
            s = n;
            rings += fx.len();
        }
        assert_eq!(rings as u32, REPEAT_MAX);
        let (s, _) = update(&s, Msg::Ack(MAIN), 400_000);
        assert!(s.repeat.is_none());
    }

    #[test]
    fn wheel_left_never_goes_under_a_minute() {
        let s = start(&State::default(), MAIN, 90, 0);
        let (s, _) = update(&s, Msg::WheelLeft { id: MAIN, dir: -1 }, 0);
        assert_eq!(remaining(s.get(MAIN), 0), 60);
        let (s, _) = update(&s, Msg::WheelLeft { id: MAIN, dir: -1 }, 0);
        assert_eq!(remaining(s.get(MAIN), 0), 60);
        let (s, _) = update(&s, Msg::WheelLeft { id: MAIN, dir: 1 }, 0);
        assert_eq!(remaining(s.get(MAIN), 0), 120);
    }

    #[test]
    fn volume_unmutes_and_clamps() {
        let (s, _) = update(&State::default(), Msg::Mute(MAIN), 0);
        assert_eq!(eff_vol(&s, MAIN), 0);
        let (s, fx) = update(&s, Msg::Vol { id: MAIN, dir: 1 }, 0);
        assert_eq!(eff_vol(&s, MAIN), 70);
        assert_eq!(fx, vec![Fx::PreviewChime(MAIN)]);
        let mut s = s;
        for _ in 0..10 {
            s = update(&s, Msg::Vol { id: MAIN, dir: 1 }, 0).0;
        }
        assert_eq!(s.vol[0], 100);
    }

    #[test]
    fn remaining_rounds_up() {
        let s = start(&State::default(), MAIN, 10, 0);
        assert_eq!(remaining(s.get(MAIN), 1), 10);
        assert_eq!(remaining(s.get(MAIN), 9_001), 1);
        assert_eq!(remaining(s.get(MAIN), 10_000), 0);
    }
}
