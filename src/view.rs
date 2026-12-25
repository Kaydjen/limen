//! What is on the panel right now: plain data that the app logic makes and the renderer draws.

use crate::arc::Arc;
use crate::consts::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Col {
    Hours,
    Minutes,
    Seconds,
}

impl Col {
    pub const ALL: [Col; 3] = [Col::Hours, Col::Minutes, Col::Seconds];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Number of values on the reel.
    pub fn size(self) -> i64 {
        if self == Col::Hours { 24 } else { 60 }
    }

    /// Seconds in one unit.
    pub fn secs(self) -> i64 {
        [3600, 60, 1][self.index()]
    }
}

/// The round buttons beside the card, in the order in which they come out of the level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Round {
    Mute,
    Mode,
    Test,
}

impl Round {
    pub const ALL: [Round; 3] = [Round::Mute, Round::Mode, Round::Test];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Something under the pointer that reacts to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    /// Preview: the first line, also the empty space around the digits.
    Big,
    /// Preview: the small second line.
    Sub,
    /// The volume in the corner of the card.
    Level,
    Round(Round),
    /// The timer of a dot: 0 = the main one.
    Dot(usize),
    Pin,
    /// The ring of a started timer; the part whose digits are under the pointer, if any. No button: the panel is dragged by it.
    Ring(Option<Col>),
    /// A reel and the row under the pointer: 0 = the middle number, -1 / 1 = its neighbours.
    /// While the window of a preset is open, these are its reels.
    Reel(Col, i32),
    Start,
    Preset(usize),
    /// Pause or resume.
    Toggle,
    Stop,
    Next,
    Done,
    /// Back to the default of the preset whose window is open.
    PopReset,
    /// Empty space of that window.
    Pop,
    /// Empty space of Expanded: the panel can be dragged by it.
    Body,
}

impl Hit {
    pub fn is_ring(self) -> bool {
        matches!(self, Hit::Ring(_))
    }

    /// The wheel turns a value here: a reel, the digits of a started timer, or the level.
    pub fn turned_by_wheel(self) -> bool {
        matches!(self, Hit::Reel(..) | Hit::Ring(Some(_)) | Hit::Level)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub rgb: Rgb,
    pub halo: bool,
    /// Chosen for a light background.
    pub on_light: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub big: String,
    pub big_ink: Ink,
    pub sub: Option<(String, Ink)>,
}

/// The volume of the shown timer and what its round buttons say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub percent: i64,
    pub muted: bool,
    pub nonstop: bool,
    pub testing: bool,
    /// 0..=1, how far the level has grown under the pointer (eased).
    pub grown: f32,
    /// The round buttons are out; they may still be on their way.
    pub open: bool,
}

impl Sound {
    /// It will not ring.
    pub fn off(&self) -> bool {
        self.muted || self.percent == 0
    }
}

/// The round buttons with the state of their motion, one entry per `Round`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rounds {
    pub arc: Arc,
    pub sound: Sound,
    pub alpha: [f32; 3],
    /// 0 = still at the level and small, 1 = at its place (eased).
    pub out: [f32; 3],
    pub hover: Option<Round>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    Idle,
    Busy,
    Finished,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub col: Col,
    /// `None`: nothing typed yet, the number stays as it is.
    pub text: Option<String>,
    /// The bright half of the caret's blink.
    pub caret: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKind {
    Running,
    Paused,
    Finished,
}

/// The small window of a preset, over the reels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pop {
    pub preset: usize,
    pub is_default: bool,
    /// 0..=1, how far it has come (eased).
    pub shown: f32,
}

/// What the presets show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// All three are made of one unit: one number each.
    Unit(Col, [i64; 3]),
    /// Hours, minutes and seconds of each, from these seconds.
    Full([i64; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Main {
    /// Nothing runs: three reels, presets and the start button.
    Pick {
        /// Position of each reel in rows; a whole number = that value is in the middle.
        reels: [f32; 3],
        edit: Option<Edit>,
        /// Clock time at which it would ring if started now; `None` = no time is set, it cannot start.
        rings_at: Option<String>,
        presets: Faces,
        pop: Option<Pop>,
    },
    Ring {
        kind: RingKind,
        digits: String,
        /// Share of the time left, 0..=1.
        part: f32,
        /// For how long it was set, with what was added: "25 m".
        total: String,
        /// Clock time at which it rings or rang.
        rings_at: String,
        /// Minutes of the next interval offered after the end.
        next: Option<i64>,
        /// The digits that the wheel has just turned come in from this side; 1 = more.
        turned: Option<Turned>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub col: Col,
    pub dir: i64,
    /// 0..=1 (eased).
    pub t: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expanded {
    pub main: Main,
    pub sound: Sound,
    /// The level and the pin have changed places (see `Arc::mirrored`).
    pub mirrored: bool,
    pub dots: [Dot; 2],
    /// The dot of the timer that is shown.
    pub shown: usize,
    pub pinned: bool,
    /// What is under the pointer, on the card or on a round button.
    pub hover: Option<Hit>,
    pub pressed: bool,
    /// 0..=1, how far the hover colour has come.
    pub hover_mix: f32,
}
