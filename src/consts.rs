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
pub const EXPANDED_H: f32 = 296.0;
pub const RING: f32 = 168.0;
/// Height of one row of a reel.
pub const ROW: f32 = 40.0;

pub const DEF_MAIN_SECS: i64 = 25 * 60;
pub const DEF_SECOND_SECS: i64 = 5 * 60;
pub const PRESETS_MIN: [i64; 3] = [5, 15, 25];
pub const MAX_SECS: i64 = 24 * 3600 - 1;
pub const ADD_SECS: i64 = 300;
pub const NEXT_SHORT_MIN: i64 = 25;
pub const NEXT_LONG_MIN: i64 = 5;
/// A countdown started with at least this many minutes counts as work.
pub const LONG_FROM_MIN: i64 = 15;

pub const VOLUME_DEF: i64 = 60;
pub const VOLUME_STEP: i64 = 10;
/// The bell's row of tools closes this long after the pointer left its zone.
pub const ROW_HIDE_MS: i64 = 400;
pub const ROW_FADE_MS: i64 = 120;
/// The zone that keeps the row open, from the card's top left corner.
pub const ROW_ZONE_W: f32 = 108.0;
pub const ROW_ZONE_H: f32 = 46.0;
/// Length of the chime, and of the test of the non-stop sound.
pub const CHIME_MS: i64 = 1200;
pub const TEST_BEEPS_MS: i64 = 2000;
pub const REPEAT_MS: i64 = 30_000;
pub const REPEAT_MAX: u32 = 5;
pub const REPEAT_FACTOR: f64 = 0.6;
/// The sound goes to the output whose name starts with this; without it, to the default one.
pub const SOUND_DEVICE: &str = "Voicemeeter VAIO3";

pub const BLACK: Rgb = [0, 0, 0];
pub const T1: Rgb = [0xf4, 0xf4, 0xf4];
pub const T2: Rgb = [0xde, 0xde, 0xde];
pub const T3: Rgb = [0x8a, 0x8a, 0x8a];
pub const T4: Rgb = [0x5a, 0x5a, 0x5a];
pub const ACCENT: Rgb = [0xe5, 0x38, 0x3b];
pub const INK_ON_DARK: Rgb = [0xff, 0xff, 0xff];
pub const DIM_ON_DARK: Rgb = [0xa6, 0xa6, 0xa6];
pub const INK_ON_LIGHT: Rgb = [0, 0, 0];
pub const DIM_ON_LIGHT: Rgb = [0x66, 0x66, 0x66];

/// A background pixel is bad when its contrast to the digits is below this.
pub const MIN_CONTRAST: f32 = 3.0;
/// The background is mixed when more than this share of it is bad.
pub const MIXED_SHARE: f32 = 0.15;
/// The choice is kept within this distance of a limit, so it does not flicker.
pub const MIXED_KEEP: f32 = 0.04;
