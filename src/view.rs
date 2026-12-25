//! What is on the panel right now: plain data that the app logic makes and the renderer draws.

use crate::arc::Arc;
use crate::consts::Rgb;
use crate::geometry::Rect;
use crate::look::{Choice, GROUPS, Group, Line};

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
    /// The only group that stays bright while the others are dimmed.
    pub hot: Option<Group>,
    /// 0..=1, how far the things of each group are dimmed, in the order of `Group::ALL`.
    pub shade: [f32; GROUPS],
    /// What the pointer drawn on the panel stands on, to show the colour of what is under a pointer.
    pub lit: Option<Hit>,
    /// 0..=1, how far that thing has lit up.
    pub lit_mix: f32,
    /// Where the drawn pointer is now: the top left of its square on the card.
    pub ghost: Option<(f32, f32)>,
}

// ---- the menu ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Show,
    Pin,
    Settings,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// Logical px of the monitor the menu is on.
    pub rect: Rect,
    /// The items and their places on that monitor, top first.
    pub rows: Vec<(MenuItem, Rect)>,
    /// The dot at Pin.
    pub pinned: bool,
    pub hover: Option<MenuItem>,
}

// ---- the settings card and the small view ----

/// The signs at the top of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Themes,
    Group(Group),
}

/// Something of the settings card under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetHit {
    Tab(Tab),
    /// "Same as Time" beside the name.
    Same,
    /// A circle of the colours of one group.
    Swatch(Choice),
    /// A circle of the themes; the one after the last theme is the mixture.
    Theme(u8),
    Line(Line),
    Games,
    Autostart,
    Body,
}

/// What a circle of the colours is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Colour(Rgb),
    /// All hues around: the colour of one's own.
    Wheel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetLine {
    pub line: Line,
    /// Where the handle stands, 0..=1.
    pub at: f32,
    /// The colour is a ready one: the line only shows where it would start.
    pub rest: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Logical px of the panel's monitor.
    pub rect: Rect,
    /// The card stands right of the panel.
    pub right: bool,
    pub tab: Tab,
    /// Whose name is written: the sign under the pointer, else the chosen one.
    pub name: Tab,
    /// "Same as Time" is beside the name; `true` = it is what is chosen.
    pub same: Option<bool>,
    /// The groups whose colour is hardly seen on the card, in the order of `Group::ALL`.
    pub faint: [bool; GROUPS],
    /// The fill of the sign of the panel.
    pub ground: Face,
    /// Card, arc and time of each circle of the themes tab; a sixth is the mixture.
    pub themes: Vec<[Rgb; 3]>,
    /// The circle of the theme that is chosen.
    pub ring: u8,
    /// The colours of the group of the tab; empty on the themes tab.
    pub swatches: Vec<(Choice, Face)>,
    /// The circle that is chosen among them.
    pub chosen: Option<Choice>,
    pub lines: Vec<SetLine>,
    /// The hue under the lines, for the track of the strength.
    pub hue: u16,
    pub games: bool,
    pub autostart: bool,
    pub hover: Option<SetHit>,
    /// The line that is being dragged.
    pub held: Option<Line>,
}

/// The small view beside the card: how Preview would look over the screen there.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// Logical px of the panel's monitor.
    pub rect: Rect,
    pub preview: Preview,
}
