//! The state file: what the app saves plus the monitor the panel lives on.

use crate::app::Saved;
use crate::consts::DEFAULT_OFFSET;
use crate::platform::windows::screen::{Side, Taskbar};

/// The shortest time between two writes.
pub const WRITE_GAP_MS: i64 = 300;
/// Room between the panel and a taskbar on the same side (logical px).
const TASKBAR_GAP: f32 = 16.0;
const MONITOR_KEY: &str = "monitor";

pub fn compose(saved: &Saved, monitor: &str) -> String {
    format!("{}{MONITOR_KEY} = {monitor}\n", with_newline(saved.to_text()))
}

fn with_newline(mut s: String) -> String {
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// A missing or broken text gives the defaults and no monitor.
pub fn parse(text: &str) -> (Saved, Option<String>) {
    let monitor = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == MONITOR_KEY)
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty());
    (Saved::from_text(text), monitor)
}

/// Where the panel sits on a first start: clear of a taskbar on the right.
pub fn first_offset(taskbar: Option<Taskbar>, scale: f32) -> f32 {
    match taskbar {
        Some(t) if t.side == Side::Right => (t.thickness as f32 / scale + TASKBAR_GAP).round().max(DEFAULT_OFFSET),
        _ => DEFAULT_OFFSET,
    }
}

/// When the file may be written next, or `None` when nothing waits. A running animation postpones it.
pub fn next_write(dirty: bool, last: i64, now: i64, animating: bool) -> Option<i64> {
    if !dirty {
        return None;
    }
    let at = last + WRITE_GAP_MS;
    Some(if animating { at.max(now) + WRITE_GAP_MS } else { at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Edge;

    #[test]
    fn the_monitor_line_survives_a_round_trip_and_the_app_ignores_it() {
        let mut s = Saved { pinned: true, ..Saved::default() };
        s.place.edge = Edge::Left;
        let text = compose(&s, r"\\.\DISPLAY2");
        let (back, monitor) = parse(&text);
        assert_eq!(back, s);
        assert_eq!(monitor.as_deref(), Some(r"\\.\DISPLAY2"));
    }

    #[test]
    fn a_missing_or_broken_file_gives_the_defaults() {
        assert_eq!(parse(""), (Saved::default(), None));
        let (s, m) = parse("\u{1}garbage\n=\nmonitor =\n");
        assert_eq!(s, Saved::default());
        assert_eq!(m, None);
    }

    #[test]
    fn a_taskbar_on_the_right_moves_the_default_offset() {
        let bar = |side, thickness| Some(Taskbar { side, thickness, auto_hide: false });
        assert_eq!(first_offset(None, 2.25), 72.0);
        assert_eq!(first_offset(bar(Side::Bottom, 100), 2.25), 72.0);
        assert_eq!(first_offset(bar(Side::Right, 126), 2.25), 72.0);
        assert_eq!(first_offset(bar(Side::Right, 270), 2.25), 136.0);
    }

    #[test]
    fn writes_are_spaced_and_wait_for_animations() {
        assert_eq!(next_write(false, 0, 1000, false), None);
        assert_eq!(next_write(true, 1000, 1100, false), Some(1300));
        assert_eq!(next_write(true, 0, 5000, false), Some(300));
        assert_eq!(next_write(true, 0, 5000, true), Some(5300));
    }
}
