//! What is on the panel right now: plain data that the app logic makes and the renderer draws.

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
}

/// Something under the pointer that reacts to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hit {
    /// Preview: the first line, also the empty space around the digits.
    Big,
    /// Preview: the small second line.
    Sub,
    Bell,
    /// The bell's row, when it is open.
    Test,
    Mode,
    Pin,
    Ring,
    /// A reel and the row under the pointer: 0 = the middle number, -1 / 1 = its neighbours.
    Reel(Col, i32),
    Start,
    /// The other countdown, or "+".
    Other,
    /// Index into `PRESETS_MIN`.
    Preset(usize),
    Reset,
    Plus5,
    Next,
    /// Empty space of Expanded: the panel can be dragged by it.
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub rgb: Rgb,
    pub halo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub big: String,
    pub big_ink: Ink,
    pub sub: Option<(String, Ink)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Dim,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bell {
    On,
    Off,
}

/// The bell's row when it is open or fading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tools {
    /// The volume in percent.
    pub level: i64,
    pub nonstop: bool,
    pub testing: bool,
    /// 0..=1, how far the fade has come; the ring time fades the other way.
    pub alpha: f32,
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

#[derive(Clone, Debug, PartialEq)]
pub enum Main {
    /// Nothing runs: three reels, presets and the start button.
    Pick {
        /// Position of each reel in rows; a whole number = that value is in the middle.
        reels: [f32; 3],
        edit: Option<Edit>,
        can_start: bool,
    },
    Ring {
        kind: RingKind,
        digits: String,
        /// Share of the time left, 0..=1.
        part: f32,
        /// Minutes of the next interval offered after the end.
        next: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Other {
    None,
    Plus,
    Digits(String, Tone),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expanded {
    pub main: Main,
    pub other: Other,
    pub bell: Bell,
    pub tools: Option<Tools>,
    pub pinned: bool,
    /// Clock time at which the shown countdown rings or rang.
    pub rings_at: Option<String>,
    pub hover: Option<Hit>,
    pub pressed: bool,
    /// 0..=1, how far the hover colour of the ring or the start button has come.
    pub hover_mix: f32,
}
