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
    /// Seconds it was started with; offered for a repeat after the end.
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
    /// A finished countdown of this kind rings until somebody looks at it.
    pub nonstop: [bool; 2],
    /// In a game: one chime and no repeats.
    pub games_once: bool,
    /// A game is in front: nothing rings non-stop.
    pub game: bool,
    /// A click has quieted the non-stop ringing; the next end rings again.
    pub hushed: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            cd: [Countdown::idle(DEF_MAIN_SECS), Countdown::idle(DEF_SECOND_SECS)],
            vol: [VOLUME_DEF; 2],
            muted: [false; 2],
            pinned: false,
            repeat: None,
            nonstop: [false; 2],
            games_once: true,
            game: false,
            hushed: false,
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
    Reset(Id),
    Arm { id: Id, secs: i64 },
    /// The wheel on the ring: `secs` more or less of the time left.
    WheelLeft { id: Id, secs: i64 },
    Next(Id),
    Dismiss(Id),
    Ack(Id),
    Vol { id: Id, dir: i64 },
    Mute(Id),
    Pin(bool),
    /// Flips the non-stop sound of a countdown.
    Mode(Id),
    GamesOnce(bool),
    Game(bool),
    /// A click on the panel: the non-stop ringing stops.
    Hush,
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

/// Finished, not seen, set to non-stop, and neither a game nor a click has quieted it.
pub fn rings_nonstop(s: &State, id: Id) -> bool {
    let c = s.get(id);
    c.kind == Kind::Finished && !c.ack && s.nonstop[id.index()] && !s.game && !s.hushed
}

/// The loudest volume among the countdowns that ring non-stop; `None` is no alarm.
pub fn alarm(s: &State) -> Option<i64> {
    Id::ALL.into_iter().filter(|i| rings_nonstop(s, *i)).map(|i| eff_vol(s, i)).max().filter(|v| *v > 0)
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

/// A step that would leave less than the minimum or pass the limit does nothing. After the end,
/// more time lets the countdown go on; its base stays.
fn wheel_left(s: &mut State, id: Id, secs: i64, now: i64) {
    let c = &mut s.cd[id.index()];
    if active(c) {
        let left = remaining_ms(c, now) + secs * 1000;
        if !(MIN_LEFT_SECS * 1000..=MAX_SECS * 1000).contains(&left) {
            return;
        }
        c.total_ms += secs * 1000;
        if c.kind == Kind::Running {
            c.deadline = now + left;
        } else {
            c.left_ms = left;
        }
    } else if c.kind == Kind::Finished && secs > 0 {
        let total = c.total_ms + secs * 1000;
        run(c, secs, now);
        c.total_ms = total;
        end_repeat_if_done(s);
    }
}

/// A countdown whose time is up ends: it is finished and waits for a look.
fn end(s: &mut State, id: Id, now: i64, fx: &mut Vec<Fx>) {
    s.hushed = false;
    let c = &mut s.cd[id.index()];
    c.kind = Kind::Finished;
    c.ack = false;
    c.ended_at = now;
    c.deadline = 0;
    c.left_ms = 0;
    if !rings_nonstop(s, id) {
        fx.push(Fx::Chime { kind: ChimeKind::Finish, vol: eff_vol(s, id) as f64, ids: vec![id] });
    }
    fx.push(Fx::Finished(id));
    s.repeat = Some(Repeat { n: 0, next: now + REPEAT_MS, gap: REPEAT_MS });
}

/// True when the state changed without an effect (a repeat that stayed quiet).
fn tick(s: &mut State, now: i64, fx: &mut Vec<Fx>) -> bool {
    let mut quiet = false;
    for id in Id::ALL {
        let c = &s.cd[id.index()];
        if c.kind == Kind::Running && now >= c.deadline {
            end(s, id, now, fx);
        }
    }
    let waiting = waiting_ids(s);
    let due = s.repeat.as_ref().is_some_and(|r| !waiting.is_empty() && now >= r.next && r.n < REPEAT_MAX);
    if due {
        let silent = Id::ALL.into_iter().any(|i| rings_nonstop(s, i)) || (s.game && s.games_once);
        if silent {
            if let Some(r) = s.repeat.as_mut() {
                r.next = now + r.gap;
            }
            quiet = true;
        } else {
            // One shared repeat, at the louder volume; a long gap (sleep) rings once and replays nothing.
            let v = waiting.iter().map(|i| eff_vol(s, *i)).max().unwrap_or(0);
            fx.push(Fx::Chime { kind: ChimeKind::Repeat, vol: v as f64 * REPEAT_FACTOR, ids: waiting.clone() });
            if let Some(r) = s.repeat.as_mut() {
                r.n += 1;
                r.next = now + r.gap;
            }
        }
    }
    if s.repeat.is_some() && waiting.is_empty() {
        s.repeat = None;
    }
    quiet
}

fn hush(s: &mut State, now: i64) {
    let loud = Id::ALL.into_iter().any(|i| {
        let c = s.get(i);
        c.kind == Kind::Finished && !c.ack && s.nonstop[i.index()]
    });
    if loud {
        s.hushed = true;
        if let Some(r) = s.repeat.as_mut() {
            r.next = now + r.gap;
        }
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
        Msg::WheelLeft { id, secs } => wheel_left(&mut s, id, secs, now),
        Msg::Next(id) => {
            let c = &mut s.cd[id.index()];
            if c.kind == Kind::Finished && c.base >= 1 {
                let secs = c.base;
                run(c, secs, now);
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
        }
        Msg::Mute(id) => s.muted[id.index()] = !s.muted[id.index()],
        Msg::Pin(on) => s.pinned = on,
        Msg::Mode(id) => s.nonstop[id.index()] = !s.nonstop[id.index()],
        Msg::GamesOnce(on) => s.games_once = on,
        Msg::Game(on) => s.game = on,
        Msg::Hush => hush(&mut s, now),
        Msg::Tick => {
            let quiet = tick(&mut s, now, &mut fx);
            if fx.is_empty() && !quiet {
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

    fn turn(s: &State, secs: i64, now: i64) -> State {
        update(s, Msg::WheelLeft { id: MAIN, secs }, now).0
    }

    #[test]
    fn time_after_the_end_lets_it_go_on_and_keeps_the_base() {
        let end = 25 * 60_000;
        let s = start(&State::default(), MAIN, 25 * 60, 0);
        let (s, _) = update(&s, Msg::Tick, end);
        assert!(s.repeat.is_some());
        let s = turn(&s, 60, end + 10);
        assert_eq!(s.get(MAIN).kind, Kind::Running);
        assert_eq!((s.get(MAIN).base, s.get(MAIN).total_ms), (25 * 60, 26 * 60_000));
        assert_eq!(remaining(s.get(MAIN), end + 10), 60);
        assert!(s.repeat.is_none(), "nothing waits any more");
        let (s, _) = update(&s, Msg::Tick, end + 60_010);
        let (s, _) = update(&s, Msg::Next(MAIN), end + 60_020);
        assert_eq!((s.get(MAIN).base, remaining(s.get(MAIN), end + 60_020)), (25 * 60, 25 * 60));
    }

    #[test]
    fn less_time_after_the_end_does_nothing() {
        let s = start(&State::default(), MAIN, 10, 0);
        let (s, _) = update(&s, Msg::Tick, 10_000);
        assert_eq!(turn(&s, -5, 11_000), s);
        assert_eq!(turn(&State::default(), 60, 0), State::default(), "nothing on an idle one");
    }

    #[test]
    fn next_repeats_initial_duration_on_both_timers() {
        let s = start(&State::default(), MAIN, 45, 0);
        let (s, _) = update(&s, Msg::Tick, 45_000);
        let (s, _) = update(&s, Msg::Next(MAIN), 46_000);
        assert_eq!((s.get(MAIN).kind, s.get(MAIN).base, remaining(s.get(MAIN), 46_000)), (Kind::Running, 45, 45));

        let s = start(&State::default(), Id::Second, 300, 0);
        let (s, _) = update(&s, Msg::Tick, 300_000);
        let (s, _) = update(&s, Msg::Next(Id::Second), 301_000);
        assert_eq!((s.get(Id::Second).kind, s.get(Id::Second).base, remaining(s.get(Id::Second), 301_000)), (Kind::Running, 300, 300));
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
        let s = turn(&s, 300, 90_000);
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
    fn the_wheel_never_leaves_less_than_the_minimum() {
        let s = start(&State::default(), MAIN, 65, 0);
        let s = turn(&s, -60, 0);
        assert_eq!(remaining(s.get(MAIN), 0), MIN_LEFT_SECS);
        assert_eq!(s.get(MAIN).total_ms, MIN_LEFT_SECS * 1000);
        assert_eq!(turn(&s, -5, 0), s);
        assert_eq!(turn(&s, -60, 1), s);
        assert_eq!(remaining(turn(&s, 3600, 0).get(MAIN), 0), 3600 + MIN_LEFT_SECS);
    }

    #[test]
    fn the_wheel_never_passes_the_limit() {
        let s = start(&State::default(), MAIN, MAX_SECS - 60, 0);
        assert_eq!(turn(&s, 3600, 0), s);
        let s = turn(&s, 60, 0);
        assert_eq!(remaining(s.get(MAIN), 0), MAX_SECS);
        assert_eq!(turn(&s, 5, 0), s);
    }

    #[test]
    fn volume_unmutes_and_clamps() {
        let (s, _) = update(&State::default(), Msg::Mute(MAIN), 0);
        assert_eq!(eff_vol(&s, MAIN), 0);
        let (s, fx) = update(&s, Msg::Vol { id: MAIN, dir: 1 }, 0);
        assert_eq!(eff_vol(&s, MAIN), 70);
        assert!(fx.is_empty());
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

    fn finished_at(modes: [bool; 2], secs: i64) -> State {
        let mut s = start(&State::default(), MAIN, secs, 0);
        s.nonstop = modes;
        s
    }

    fn chimes(fx: &[Fx], kind: ChimeKind) -> usize {
        fx.iter().filter(|f| matches!(f, Fx::Chime { kind: k, .. } if *k == kind)).count()
    }

    #[test]
    fn a_normal_end_chimes_and_a_non_stop_end_rings() {
        let (s, fx) = update(&finished_at([false; 2], 10), Msg::Tick, 10_000);
        assert_eq!(chimes(&fx, ChimeKind::Finish), 1);
        assert_eq!(alarm(&s), None);
        let (s, fx) = update(&finished_at([true, false], 10), Msg::Tick, 10_000);
        assert_eq!(chimes(&fx, ChimeKind::Finish), 0);
        assert!(fx.contains(&Fx::Finished(MAIN)));
        assert_eq!(alarm(&s), Some(VOLUME_DEF));
    }

    #[test]
    fn the_alarm_is_the_loudest_ringing_volume_and_none_when_silent() {
        let mut s = start(&start(&State::default(), MAIN, 10, 0), SECOND, 10, 0);
        s.nonstop = [true; 2];
        s.vol = [30, 80];
        let (s, _) = update(&s, Msg::Tick, 10_000);
        assert_eq!(alarm(&s), Some(80));
        let (s, _) = update(&s, Msg::Mute(SECOND), 10_001);
        assert_eq!(alarm(&s), Some(30));
        let (s, _) = update(&s, Msg::Mute(MAIN), 10_002);
        assert_eq!(alarm(&s), None);
        assert!(rings_nonstop(&s, MAIN), "ringing without a sound is still ringing");
    }

    #[test]
    fn in_a_game_nothing_rings_non_stop() {
        for once in [true, false] {
            let mut s = finished_at([true, false], 10);
            s.games_once = once;
            let (s, _) = update(&s, Msg::Game(true), 5);
            let (s, fx) = update(&s, Msg::Tick, 10_000);
            assert_eq!(chimes(&fx, ChimeKind::Finish), 1, "the chime is given in a game");
            assert_eq!(alarm(&s), None);
            let (s, fx) = update(&s, Msg::Tick, 10_000 + REPEAT_MS);
            if once {
                assert_eq!(chimes(&fx, ChimeKind::Repeat), 0);
                assert_eq!(s.repeat.as_ref().map(|r| (r.n, r.next)), Some((0, 10_000 + 2 * REPEAT_MS)));
            } else {
                assert_eq!(chimes(&fx, ChimeKind::Repeat), 1);
            }
            let (s, _) = update(&s, Msg::Game(false), 10_000 + REPEAT_MS + 1);
            assert_eq!(alarm(&s), Some(VOLUME_DEF), "after the game the mode goes on");
        }
    }

    #[test]
    fn a_ringing_countdown_keeps_the_repeat_quiet() {
        let (s, _) = update(&finished_at([true, false], 10), Msg::Tick, 10_000);
        let (s2, fx) = update(&s, Msg::Tick, 10_000 + REPEAT_MS);
        assert!(fx.is_empty());
        assert_eq!(s2.repeat.as_ref().map(|r| (r.n, r.next)), Some((0, 10_000 + 2 * REPEAT_MS)));
    }

    #[test]
    fn hush_quiets_the_alarm_and_delays_the_repeat() {
        let (s, _) = update(&finished_at([true, false], 10), Msg::Tick, 10_000);
        let (s, fx) = update(&s, Msg::Hush, 15_000);
        assert!(fx.is_empty());
        assert!(s.hushed);
        assert_eq!(alarm(&s), None);
        assert_eq!(s.repeat.as_ref().map(|r| r.next), Some(15_000 + REPEAT_MS));
        let (s, fx) = update(&s, Msg::Tick, 15_000 + REPEAT_MS - 1);
        assert!(fx.is_empty(), "not right after the click");
        let (_, fx) = update(&s, Msg::Tick, 15_000 + REPEAT_MS);
        assert_eq!(chimes(&fx, ChimeKind::Repeat), 1, "then the quiet repeats go on");
    }

    #[test]
    fn hush_does_nothing_without_a_non_stop_ring() {
        let (s, _) = update(&finished_at([false; 2], 10), Msg::Tick, 10_000);
        let (s2, _) = update(&s, Msg::Hush, 11_000);
        assert_eq!(s, s2);
        let (s3, _) = update(&State::default(), Msg::Hush, 0);
        assert_eq!(s3, State::default());
    }

    #[test]
    fn a_new_end_rings_again_after_a_hush() {
        let mut s = start(&start(&State::default(), MAIN, 10, 0), SECOND, 20, 0);
        s.nonstop = [true; 2];
        let (s, _) = update(&s, Msg::Tick, 10_000);
        let (s, _) = update(&s, Msg::Hush, 11_000);
        assert_eq!(alarm(&s), None);
        let (s, fx) = update(&s, Msg::Tick, 20_000);
        assert!(!s.hushed);
        assert_eq!(chimes(&fx, ChimeKind::Finish), 0);
        assert_eq!(alarm(&s), Some(VOLUME_DEF));
    }

    #[test]
    fn switching_the_mode_while_ringing_works_at_once() {
        let (s, _) = update(&finished_at([true, false], 10), Msg::Tick, 10_000);
        let (s, _) = update(&s, Msg::Mode(MAIN), 11_000);
        assert!(!s.nonstop[0]);
        assert_eq!(alarm(&s), None);
        let (s, _) = update(&s, Msg::Mode(MAIN), 12_000);
        assert_eq!(alarm(&s), Some(VOLUME_DEF));
        let (s, _) = update(&s, Msg::Ack(MAIN), 13_000);
        assert_eq!(alarm(&s), None);
    }

    #[test]
    fn the_new_settings_have_their_defaults() {
        let s = State::default();
        assert_eq!((s.nonstop, s.games_once, s.game, s.hushed), ([false; 2], true, false, false));
        let (s, _) = update(&s, Msg::GamesOnce(false), 0);
        assert!(!s.games_once);
    }
}
