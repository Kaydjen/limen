//! Every size, delay and colour of the app. Sizes are logical px, times are ms.

pub type Rgb = [u8; 3];

pub const EDGE_GAP: f32 = 8.0;
pub const RADIUS: f32 = 26.0;
/// Default place: the panel's right side to the right end of the bottom edge.
pub const DEFAULT_OFFSET: f32 = 72.0;
/// Thickness of the strip at the screen edge that reveals the panel.
pub const STRIP: f32 = 4.0;
pub const DRAG_START: f32 = 4.0;
/// A panel dropped this close to the middle of an edge is centred on it.
pub const CENTER_SNAP: f32 = 12.0;

pub const SLIDE_MS: i64 = 220;
pub const FADE_MS: i64 = 130;
/// The digits leave faster than they come.
pub const PREVIEW_FADE_OUT_MS: i64 = 60;
pub const HOVER_MS: i64 = 120;
/// How far the panel travels when it comes out.
pub const SLIDE: f32 = 70.0;
/// Size from which Expanded grows, and to which a card shrinks when it gives way.
pub const GROW_FROM: f32 = 0.86;
/// cubic-bezier control points of every movement.
pub const EASE: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

/// Clicks are ignored this long after the content under the pointer changed.
pub const CLICK_GUARD_MS: i64 = 350;
pub const DWELL_MS: i64 = 150;
pub const PREVIEW_HIDE_MS: i64 = 400;
pub const EXPANDED_HIDE_MS: i64 = 1000;
/// A panel called from the tray waits this long for the pointer.
pub const CALLED_HOLD_MS: i64 = 5000;

pub const PREVIEW_W: f32 = 140.0;
pub const PREVIEW_H1: f32 = 44.0;
pub const PREVIEW_H2: f32 = 66.0;
pub const PREVIEW_GAP: f32 = 26.0;
pub const EXPANDED_W: f32 = 216.0;
pub const EXPANDED_H: f32 = 284.0;
pub const RING: f32 = 168.0;
/// Height of one row of a reel.
pub const ROW: f32 = 40.0;

pub const DEF_MAIN_SECS: i64 = 25 * 60;
pub const DEF_SECOND_SECS: i64 = 5 * 60;
pub const PRESETS_DEF: [i64; 3] = [5 * 60, 15 * 60, 25 * 60];
pub const MAX_SECS: i64 = 24 * 3600 - 1;
/// One step of the wheel on a started timer: hours, minutes, seconds.
pub const TURN_SECS: [i64; 3] = [3600, 60, 5];
/// The wheel never leaves less than this.
pub const MIN_LEFT_SECS: i64 = 5;
pub const NEXT_SHORT_MIN: i64 = 25;
pub const NEXT_LONG_MIN: i64 = 5;
/// A countdown started with at least this many minutes counts as work.
pub const LONG_FROM_MIN: i64 = 15;

pub const VOLUME_DEF: i64 = 60;
pub const VOLUME_STEP: i64 = 10;
/// The level: its middle, and the part of the card on which the pointer opens the round buttons.
pub const LEVEL_X: f32 = 30.0;
pub const LEVEL_Y: f32 = 24.0;
pub const LEVEL_ZONE_W: f32 = 68.0;
pub const LEVEL_ZONE_H: f32 = 48.0;
/// The round buttons: size, centre to the card's side, distance along a straight side,
/// how far around them the pointer still keeps them.
pub const ROUND_SIZE: f32 = 36.0;
pub const ROUND_OFF: f32 = 28.0;
pub const ROUND_STEP: f32 = 42.0;
pub const ROUND_REACH: f32 = 10.0;
/// The pointer rests on the level this long before they come out.
pub const ROUND_OPEN_MS: i64 = 80;
/// They go away this long after the pointer left.
pub const ROUND_HIDE_MS: i64 = 400;
pub const ROUND_FADE_MS: i64 = 120;
pub const ROUND_MOVE_MS: i64 = 160;
/// Each comes out this much later than the one before.
pub const ROUND_LATE_MS: i64 = 30;
/// The pointer on a dot switches to its timer after this.
pub const DOT_MS: i64 = 60;

/// A hint: when it shows; how soon after the last one it shows at once; to its button; to the
/// screen edge; its height with the gap.
pub const TIP_DELAY_MS: i64 = 400;
pub const TIP_WARM_MS: i64 = 300;
pub const TIP_FADE_MS: i64 = 100;
pub const TIP_GAP: f32 = 5.0;
pub const TIP_EDGE: f32 = 4.0;
pub const TIP_OVER: f32 = 32.0;

/// Length of the chime, and of the test of the non-stop sound.
pub const CHIME_MS: i64 = 1200;
pub const TEST_BEEPS_MS: i64 = 2000;
pub const REPEAT_MS: i64 = 30_000;
pub const REPEAT_MAX: u32 = 5;
pub const REPEAT_FACTOR: f64 = 0.6;
/// The sound goes to the output whose name starts with this; without it, to the default one.
pub const SOUND_DEVICE: &str = "Voicemeeter VAIO3";

pub const BLACK: Rgb = [0, 0, 0];
/// A background pixel is bad when its contrast to the digits is below this.
pub const MIN_CONTRAST: f32 = 3.0;
/// The background is mixed when more than this share of it is bad.
pub const MIXED_SHARE: f32 = 0.15;
/// The choice is kept within this distance of a limit, so it does not flicker.
pub const MIXED_KEEP: f32 = 0.04;

// ---- settings ----

pub const SET_W: f32 = 216.0;
pub const SET_H: f32 = 284.0;
/// Between the card and the panel.
pub const SET_GAP: f32 = 8.0;
/// Between the card and the panel when the round buttons need the place.
pub const SET_GAP_WIDE: f32 = 54.0;
/// What one notch of the wheel moves a line by.
pub const WHEEL_HUE: i32 = 5;
pub const WHEEL_STRENGTH: i32 = 5;
pub const WHEEL_GLASS: i32 = 2;
/// How long the pointer drawn on the panel stands on one thing.
pub const WALK_MS: i64 = 1100;
/// How long the drawn pointer is on its way to the next thing, and when that thing lights up.
pub const WALK_GLIDE_MS: i64 = 380;
pub const WALK_LIGHT_MS: i64 = 260;
/// The countdown that the panel shows while none runs, s.
pub const SAMPLE_LEFT: i64 = 754;
pub const SAMPLE_TOTAL: i64 = 1500;
/// How long "Taken" stays on the shortcut row after another program held the key.
pub const TAKEN_MS: i64 = 1500;

// ---- menu ----

pub const MENU_W: f32 = 148.0;
pub const MENU_ROW: f32 = 32.0;
pub const MENU_PAD: f32 = 8.0;
/// The least distance of the menu from the sides of the free screen.
pub const MENU_MARGIN: f32 = 4.0;
/// A right button this soon after the menu lost the focus is the press that took it.
pub const MENU_REOPEN_MS: i64 = 200;

// The digits of the small view: only what is behind them decides, never the chosen colours.
pub const INK_ON_DARK: Rgb = [0xff, 0xff, 0xff];
pub const DIM_ON_DARK: Rgb = [0xa6, 0xa6, 0xa6];
pub const INK_ON_LIGHT: Rgb = [0, 0, 0];
pub const DIM_ON_LIGHT: Rgb = [0x66, 0x66, 0x66];
/// A finished countdown.
pub const INK_FINISHED: Rgb = [0xe5, 0x38, 0x3b];
