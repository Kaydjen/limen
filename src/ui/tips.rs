//! The hint next to a button: what it says and where it goes.

use super::layout::{heavy_boxes, light_boxes, preset_secs};
use super::shapes::Rect as Box2;
use crate::arc::Arc;
use crate::consts::*;
use crate::geometry::{Rect, Screen};
use crate::view::{Expanded, Hit, Main, RingKind, Round};

/// The second line of the hint of a preset.
const PRESET_MORE: &str = "Right-click to change";

/// "Set 25 minutes", "Set 1 h 30 min".
fn time_words(verb: &str, secs: i64) -> String {
    let parts = [secs / 3600, secs / 60 % 60, secs % 60];
    if parts[0] == 0 && parts[2] == 0 {
        let s = if parts[1] == 1 { "" } else { "s" };
        return format!("{verb} {} minute{s}", parts[1]);
    }
    let words: Vec<String> = parts.iter().zip([" h", " min", " s"]).filter(|(n, _)| **n != 0).map(|(n, unit)| format!("{n}{unit}")).collect();
    format!("{verb} {}", words.join(" "))
}

/// The hint of what is under the pointer: the main line and a small second one.
pub fn text(hit: Hit, v: &Expanded) -> Option<(String, Option<&'static str>)> {
    let one = |t: &str| Some((t.to_string(), None));
    match (hit, &v.main) {
        (Hit::Pin, _) => one(if v.pinned { "Unpin" } else { "Pin" }),
        (Hit::Round(Round::Mute), _) => one(if v.sound.muted { "Unmute" } else { "Mute" }),
        (Hit::Round(Round::Mode), _) => one(if v.sound.nonstop { "Rings until you click" } else { "Rings once" }),
        (Hit::Round(Round::Test), _) => one(if v.sound.testing { "Stop" } else { "Test sound" }),
        (Hit::Toggle, Main::Ring { kind, .. }) => one(if *kind == RingKind::Paused { "Resume" } else { "Pause" }),
        (Hit::Stop, Main::Ring { .. }) => one("Stop"),
        (Hit::Done, Main::Ring { .. }) => one("Done"),
        (Hit::Next, Main::Ring { next: Some(secs), .. }) => Some((time_words("Start", *secs), None)),
        (Hit::Preset(i), Main::Pick { presets, pop: None, .. }) => Some((time_words("Set", preset_secs(*presets, i)?), Some(PRESET_MORE))),
        (Hit::PopReset, Main::Pick { pop: Some(p), .. }) if !p.is_default => Some((time_words("Reset to", *PRESETS_DEF.get(p.preset)?), None)),
        _ => None,
    }
}

/// JavaScript-style rounding: halves go up.
fn round(v: f32) -> f32 {
    (v + 0.5).floor()
}

/// The area that the box `a` of the card shares with the hint at `(x, y)` on the screen.
fn shared(a: Box2, card: Rect, (x, y): (f32, f32), (w, h): (f32, f32)) -> f32 {
    let (ax, ay) = (card.x + a.x, card.y + a.y);
    ((x + w).min(ax + a.w) - x.max(ax)).max(0.0) * ((y + h).min(ay + a.h) - y.max(ay)).max(0.0)
}

/// The top left corner, on the screen, of a hint of size `tip` for the button `hit` at `button`
/// on the screen. It goes above the button, below it, at its left or right: the side that is on
/// the screen and covers the least. The digits and other buttons weigh the most, small texts
/// little; all equal = above, then away from the card.
pub fn place(tip: (f32, f32), hit: Hit, button: Rect, v: &Expanded, arc: &Arc, card: Rect, screen: Screen) -> (f32, f32) {
    let (w, h) = tip;
    let inside_x = |x: f32| x.max(TIP_EDGE).min(screen.w - TIP_EDGE - w);
    let inside_y = |y: f32| y.max(TIP_EDGE).min(screen.h - TIP_EDGE - h);
    let x = inside_x((button.x + button.right() - w) / 2.0);
    let y = inside_y((button.y + button.bottom() - h) / 2.0);
    let right_half = button.x + button.right() > 2.0 * card.x + card.w;
    // beside buttons that stand in a column, "above" is between two of them
    let above = if matches!(hit, Hit::Round(_)) && arc.is_column() { 50.0 } else { 0.0 };
    let sides = [
        (x, button.y - TIP_GAP - h, above),
        (x, button.bottom() + TIP_GAP, 60.0),
        (button.x - TIP_GAP - w, y, if right_half { 120.0 } else { 40.0 }),
        (button.right() + TIP_GAP, y, if right_half { 40.0 } else { 120.0 }),
    ];
    let heavy = heavy_boxes(v, arc);
    let light = light_boxes(v);
    let cost = |(x, y, order): (f32, f32, f32)| {
        let off = x < 0.0 || y < 0.0 || x + w > screen.w || y + h > screen.h;
        let covered = heavy.iter().filter(|(own, _)| *own != Some(hit)).map(|(_, r)| 10.0 * shared(*r, card, (x, y), tip)).sum::<f32>()
            + light.iter().map(|r| shared(*r, card, (x, y), tip)).sum::<f32>();
        order + if off { 1e6 } else { 0.0 } + covered
    };
    let mut best = sides[0];
    for side in &sides[1..] {
        if cost(*side) < cost(best) {
            best = *side;
        }
    }
    (round(best.0).min(screen.w - w).max(0.0), round(best.1).min(screen.h - h).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::super::layout::button;
    use super::*;
    use crate::view::*;

    const SCREEN: Screen = Screen { w: 1707.0, h: 960.0 };
    const TIP: (f32, f32) = (50.0, 22.0);

    fn expanded(main: Main) -> Expanded {
        let sound = Sound { percent: 60, muted: false, nonstop: false, testing: false, grown: 0.0, open: true };
        Expanded { main, sound, mirrored: false, dots: [Dot::Busy, Dot::Idle], shown: 0, pinned: false, hover: None, pressed: false, hover_mix: 0.0, hot: None, shade: [0.0; 7], lit: None, lit_mix: 0.0, ghost: None }
    }

    fn ring(kind: RingKind, next: Option<i64>) -> Expanded {
        expanded(Main::Ring { kind, digits: "12:34".into(), part: 0.5, total: "25 m".into(), rings_at: "14:44".into(), next, turned: None })
    }

    fn pick(presets: Faces, pop: Option<Pop>) -> Expanded {
        expanded(Main::Pick { reels: [0.0, 25.0, 0.0], edit: None, rings_at: None, presets, pop })
    }

    fn said(hit: Hit, v: &Expanded) -> Option<String> {
        text(hit, v).map(|t| t.0)
    }

    #[test]
    fn the_hints_follow_the_state() {
        let mut v = ring(RingKind::Running, None);
        assert_eq!(said(Hit::Pin, &v).as_deref(), Some("Pin"));
        assert_eq!(said(Hit::Toggle, &v).as_deref(), Some("Pause"));
        assert_eq!(said(Hit::Stop, &v).as_deref(), Some("Stop"));
        assert_eq!(said(Hit::Round(Round::Mute), &v).as_deref(), Some("Mute"));
        assert_eq!(said(Hit::Round(Round::Mode), &v).as_deref(), Some("Rings once"));
        assert_eq!(said(Hit::Round(Round::Test), &v).as_deref(), Some("Test sound"));
        v.pinned = true;
        v.sound = Sound { muted: true, nonstop: true, testing: true, ..v.sound };
        assert_eq!(said(Hit::Pin, &v).as_deref(), Some("Unpin"));
        assert_eq!(said(Hit::Round(Round::Mute), &v).as_deref(), Some("Unmute"));
        assert_eq!(said(Hit::Round(Round::Mode), &v).as_deref(), Some("Rings until you click"));
        assert_eq!(said(Hit::Round(Round::Test), &v).as_deref(), Some("Stop"));
        assert_eq!(said(Hit::Toggle, &ring(RingKind::Paused, None)).as_deref(), Some("Resume"));
        assert_eq!(said(Hit::Next, &ring(RingKind::Finished, Some(300))).as_deref(), Some("Start 5 minutes"));
        assert_eq!(said(Hit::Next, &ring(RingKind::Finished, Some(45))).as_deref(), Some("Start 45 s"));
        assert_eq!(said(Hit::Next, &ring(RingKind::Finished, Some(5400))).as_deref(), Some("Start 1 h 30 min"));
        assert_eq!(said(Hit::Done, &ring(RingKind::Finished, None)).as_deref(), Some("Done"));
        for hit in [Hit::Level, Hit::Dot(0), Hit::Start, Hit::Ring(None), Hit::Body] {
            assert_eq!(text(hit, &v), None, "{hit:?}");
        }
    }

    #[test]
    fn the_presets_say_their_time() {
        let v = pick(Faces::Unit(Col::Minutes, [1, 15, 25]), None);
        assert_eq!(text(Hit::Preset(0), &v), Some(("Set 1 minute".to_string(), Some(PRESET_MORE))));
        assert_eq!(said(Hit::Preset(1), &v).as_deref(), Some("Set 15 minutes"));
        let v = pick(Faces::Full([45, 3600, 5400]), None);
        assert_eq!(said(Hit::Preset(0), &v).as_deref(), Some("Set 45 s"));
        assert_eq!(said(Hit::Preset(1), &v).as_deref(), Some("Set 1 h"));
        assert_eq!(said(Hit::Preset(2), &v).as_deref(), Some("Set 1 h 30 min"));
    }

    #[test]
    fn an_open_window_leaves_only_its_reset() {
        let presets = Faces::Unit(Col::Minutes, [7, 15, 25]);
        let v = pick(presets, Some(Pop { preset: 0, is_default: false, shown: 1.0 }));
        assert_eq!(text(Hit::Preset(1), &v), None);
        assert_eq!(said(Hit::PopReset, &v).as_deref(), Some("Reset to 5 minutes"));
        let v = pick(presets, Some(Pop { preset: 1, is_default: true, shown: 1.0 }));
        assert_eq!(text(Hit::PopReset, &v), None);
    }

    fn placed(v: &Expanded, hit: Hit, card: Rect, tip: (f32, f32), screen: Screen) -> (Rect, (f32, f32)) {
        let arc = Arc::layout(card);
        let b = button(v, &arc, hit).expect("a button");
        let b = Rect { x: card.x + b.x, y: card.y + b.y, w: b.w, h: b.h };
        (b, place(tip, hit, b, v, &arc, card, screen))
    }

    const CARD: Rect = Rect { x: 700.0, y: 600.0, w: EXPANDED_W, h: EXPANDED_H };

    #[test]
    fn a_free_button_gets_its_hint_above() {
        let v = ring(RingKind::Running, None);
        let (b, at) = placed(&v, Hit::Pin, CARD, TIP, SCREEN);
        assert_eq!(at, (round(b.x + (b.w - TIP.0) / 2.0), b.y - TIP_GAP - TIP.1));
    }

    #[test]
    fn a_round_button_of_a_column_gets_it_at_the_outer_side() {
        let v = ring(RingKind::Running, None);
        let (b, at) = placed(&v, Hit::Round(Round::Mode), CARD, TIP, SCREEN);
        assert_eq!(at, (round(b.x - TIP_GAP - TIP.0), round(b.y + (b.h - TIP.1) / 2.0)));
    }

    #[test]
    fn at_the_screen_side_the_hint_stays_on_the_screen() {
        let v = ring(RingKind::Running, None);
        for card in [Rect { x: 8.0, y: 8.0, ..CARD }, Rect { x: SCREEN.w - 8.0 - EXPANDED_W, y: 8.0, ..CARD }] {
            for hit in [Hit::Pin, Hit::Toggle, Hit::Stop, Hit::Round(Round::Mute)] {
                let (_, (x, y)) = placed(&v, hit, card, TIP, SCREEN);
                assert!(x >= 0.0 && y >= 0.0 && x + TIP.0 <= SCREEN.w && y + TIP.1 <= SCREEN.h, "{hit:?} {x} {y}");
            }
        }
    }

    #[test]
    fn when_no_side_fits_it_is_clamped() {
        let v = ring(RingKind::Running, None);
        let screen = Screen { w: 240.0, h: 290.0 };
        let (_, (x, y)) = placed(&v, Hit::Pin, Rect { x: 8.0, y: 0.0, ..CARD }, (235.0, 280.0), screen);
        assert!(x >= 0.0 && y >= 0.0 && x <= 5.0 && y <= 10.0, "{x} {y}");
    }
}
