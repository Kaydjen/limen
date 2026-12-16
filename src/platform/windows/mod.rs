//! Windows building blocks: windows, input events, timers, pointer, what is in front, the
//! keyboard hand-over, screen reading, sound, tray and system services.

pub mod front;
pub mod input;
pub mod keyboard;
pub mod layer;
pub mod pointer;
pub mod screen;
pub mod sound;
pub mod system;
pub mod timers;
pub mod tray;
mod util;

pub use front::{Front, GameGate};
pub use input::{Event, Hub, WinId};
pub use layer::{Layer, frame};
pub use screen::{Monitor, ReadResult, Rect, ScreenReader, Side, Taskbar};
pub use tray::{Tray, TrayAction, TrayMenu};
