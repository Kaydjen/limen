//! Where the panel sits on a screen: an edge, an anchor along it and an offset.
//! Everything is in logical px of one monitor.

use crate::consts::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// A box with the half-open rule: the left and top sides are inside, the right and bottom are not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

impl Bounds {
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x0 && p.0 < self.x1 && p.1 >= self.y0 && p.1 < self.y1
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub w: f32,
    pub h: f32,
}

/// Size of a card and the distance of its near side from the screen edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
    pub gap: f32,
}

impl Size {
    /// Preview with one or two lines.
    pub fn preview(lines: usize) -> Size {
        let h = if lines > 1 { PREVIEW_H2 } else { PREVIEW_H1 };
        Size { w: PREVIEW_W, h, gap: PREVIEW_GAP }
    }

    pub fn expanded() -> Size {
        Size { w: EXPANDED_W, h: EXPANDED_H, gap: EDGE_GAP }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

/// Start = the left or top end of the edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub edge: Edge,
    pub anchor: Anchor,
    /// Logical px from the anchored end of the edge to the panel's nearer side; unused for `Center`.
    pub offset: f32,
}

impl Default for Place {
    fn default() -> Place {
        Place { edge: Edge::Bottom, anchor: Anchor::End, offset: DEFAULT_OFFSET }
    }
}

/// JavaScript-style rounding: halves go up.
fn round(v: f32) -> f32 {
    (v + 0.5).floor()
}

fn along(place: &Place, len: f32, total: f32) -> f32 {
    match place.anchor {
        Anchor::Start => place.offset,
        Anchor::End => total - place.offset - len,
        Anchor::Center => (total - len) / 2.0,
    }
}

fn keep_inside(v: f32, len: f32, total: f32) -> f32 {
    round(v.max(EDGE_GAP).min(total - EDGE_GAP - len))
}

/// Where a card sits, kept inside the screen. The anchored side stays put when the card is bigger.
pub fn rect(place: &Place, size: Size, screen: Screen) -> Rect {
    let Size { w, h, gap } = size;
    let (x, y) = match place.edge {
        Edge::Bottom => (along(place, w, screen.w), screen.h - gap - h),
        Edge::Top => (along(place, w, screen.w), gap),
        Edge::Left => (gap, along(place, h, screen.h)),
        Edge::Right => (screen.w - gap - w, along(place, h, screen.h)),
    };
    Rect { x: keep_inside(x, w, screen.w), y: keep_inside(y, h, screen.h), w, h }
}

/// The card plus the gap to its edge; staying inside it keeps the panel open.
pub fn region(place: &Place, r: Rect, screen: Screen) -> Bounds {
    match place.edge {
        Edge::Bottom => Bounds { x0: r.x, x1: r.right(), y0: r.y, y1: screen.h },
        Edge::Top => Bounds { x0: r.x, x1: r.right(), y0: 0.0, y1: r.bottom() },
        Edge::Left => Bounds { x0: 0.0, x1: r.right(), y0: r.y, y1: r.bottom() },
        Edge::Right => Bounds { x0: r.x, x1: screen.w, y0: r.y, y1: r.bottom() },
    }
}

/// The reveal strip: `STRIP` thick, exactly under the one-line Preview.
pub fn strip(place: &Place, screen: Screen) -> Bounds {
    let p = rect(place, Size::preview(1), screen);
    match place.edge {
        Edge::Bottom => Bounds { x0: p.x, x1: p.right(), y0: screen.h - STRIP, y1: screen.h },
        Edge::Top => Bounds { x0: p.x, x1: p.right(), y0: 0.0, y1: STRIP },
        Edge::Left => Bounds { x0: 0.0, x1: STRIP, y0: p.y, y1: p.bottom() },
        Edge::Right => Bounds { x0: screen.w - STRIP, x1: screen.w, y0: p.y, y1: p.bottom() },
    }
}

/// The whole screen edge of `place`, `STRIP` thick.
pub fn edge_strip(place: &Place, screen: Screen) -> Bounds {
    match place.edge {
        Edge::Bottom => Bounds { x0: 0.0, x1: screen.w, y0: screen.h - STRIP, y1: screen.h },
        Edge::Top => Bounds { x0: 0.0, x1: screen.w, y0: 0.0, y1: STRIP },
        Edge::Left => Bounds { x0: 0.0, x1: STRIP, y0: 0.0, y1: screen.h },
        Edge::Right => Bounds { x0: screen.w - STRIP, x1: screen.w, y0: 0.0, y1: screen.h },
    }
}

/// Which way a card travels to hide behind its edge.
pub fn slide_offset(edge: Edge) -> (f32, f32) {
    match edge {
        Edge::Bottom => (0.0, SLIDE),
        Edge::Top => (0.0, -SLIDE),
        Edge::Left => (-SLIDE, 0.0),
        Edge::Right => (SLIDE, 0.0),
    }
}

/// The place that a dropped Preview rectangle belongs to: the nearest edge, then the nearer end of it.
pub fn snap(dropped: Rect, screen: Screen) -> Place {
    let to_edge = [
        (Edge::Bottom, screen.h - dropped.bottom()),
        (Edge::Top, dropped.y),
        (Edge::Left, dropped.x),
        (Edge::Right, screen.w - dropped.right()),
    ];
    let mut edge = to_edge[0];
    for e in &to_edge[1..] {
        if e.1 < edge.1 {
            edge = *e;
        }
    }
    let horizontal = matches!(edge.0, Edge::Bottom | Edge::Top);
    let (start, len, total) = if horizontal {
        (dropped.x, dropped.w, screen.w)
    } else {
        (dropped.y, dropped.h, screen.h)
    };
    let end = total - start - len;
    let middle_off = (start + len / 2.0 - total / 2.0).abs();
    if middle_off <= CENTER_SNAP {
        return Place { edge: edge.0, anchor: Anchor::Center, offset: 0.0 };
    }
    if start < end {
        Place { edge: edge.0, anchor: Anchor::Start, offset: round(start.max(0.0)) }
    } else {
        Place { edge: edge.0, anchor: Anchor::End, offset: round(end.max(0.0)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Screen = Screen { w: 1707.0, h: 960.0 };

    fn at(edge: Edge, anchor: Anchor, offset: f32) -> Place {
        Place { edge, anchor, offset }
    }

    #[test]
    fn bottom_right_matches_the_reference_numbers() {
        let p = Place::default();
        let pv = rect(&p, Size::preview(1), SCREEN);
        assert_eq!((pv.x, pv.y, pv.w, pv.h), (1495.0, 890.0, 140.0, 44.0));
        let pv2 = rect(&p, Size::preview(2), SCREEN);
        assert_eq!((pv2.x, pv2.y, pv2.h), (1495.0, 868.0, 66.0));
        let ex = rect(&p, Size::expanded(), SCREEN);
        assert_eq!((ex.x, ex.y, ex.w, ex.h), (1419.0, 668.0, 216.0, 284.0));
        let s = strip(&p, SCREEN);
        assert_eq!((s.x0, s.x1, s.y0, s.y1), (1495.0, 1635.0, 956.0, 960.0));
        let e = edge_strip(&p, SCREEN);
        assert_eq!((e.x0, e.x1, e.y0, e.y1), (0.0, 1707.0, 956.0, 960.0));
        let r = region(&p, pv, SCREEN);
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (1495.0, 1635.0, 890.0, 960.0));
    }

    #[test]
    fn top_center() {
        let p = at(Edge::Top, Anchor::Center, 0.0);
        let pv = rect(&p, Size::preview(1), SCREEN);
        assert_eq!((pv.x, pv.y), (784.0, 26.0));
        let ex = rect(&p, Size::expanded(), SCREEN);
        assert_eq!((ex.x, ex.y), (746.0, 8.0));
        let s = strip(&p, SCREEN);
        assert_eq!((s.x0, s.x1, s.y0, s.y1), (784.0, 924.0, 0.0, 4.0));
        let r = region(&p, pv, SCREEN);
        assert_eq!((r.y0, r.y1), (0.0, 70.0));
        assert_eq!(slide_offset(Edge::Top), (0.0, -SLIDE));
    }

    #[test]
    fn left_start_and_right_end() {
        let p = at(Edge::Left, Anchor::Start, 100.0);
        let pv = rect(&p, Size::preview(1), SCREEN);
        assert_eq!((pv.x, pv.y), (26.0, 100.0));
        let ex = rect(&p, Size::expanded(), SCREEN);
        assert_eq!((ex.x, ex.y), (8.0, 100.0));
        let s = strip(&p, SCREEN);
        assert_eq!((s.x0, s.x1, s.y0, s.y1), (0.0, 4.0, 100.0, 144.0));
        assert_eq!(slide_offset(Edge::Left), (-SLIDE, 0.0));

        let p = at(Edge::Right, Anchor::End, 60.0);
        let ex = rect(&p, Size::expanded(), SCREEN);
        assert_eq!((ex.x, ex.y), (1483.0, 616.0));
        let s = strip(&p, SCREEN);
        assert_eq!((s.x0, s.x1, s.y0, s.y1), (1703.0, 1707.0, 856.0, 900.0));
        let r = region(&p, rect(&p, Size::preview(1), SCREEN), SCREEN);
        assert_eq!((r.x0, r.x1), (1541.0, 1707.0));
        assert_eq!(slide_offset(Edge::Right), (SLIDE, 0.0));
    }

    #[test]
    fn rect_stays_inside_the_screen() {
        let p = at(Edge::Bottom, Anchor::Start, 0.0);
        assert_eq!(rect(&p, Size::preview(1), SCREEN).x, EDGE_GAP);
        let p = at(Edge::Bottom, Anchor::End, 0.0);
        assert_eq!(rect(&p, Size::preview(1), SCREEN).right(), 1707.0 - EDGE_GAP);
    }

    #[test]
    fn expanded_keeps_the_anchored_side() {
        let p = Place::default();
        let (a, b) = (rect(&p, Size::preview(1), SCREEN), rect(&p, Size::expanded(), SCREEN));
        assert_eq!(a.right(), b.right());
        let p = at(Edge::Bottom, Anchor::Start, 300.0);
        let (a, b) = (rect(&p, Size::preview(1), SCREEN), rect(&p, Size::expanded(), SCREEN));
        assert_eq!(a.x, b.x);
    }

    #[test]
    fn snap_on_all_edges() {
        let pv = |x: f32, y: f32| Rect { x, y, w: PREVIEW_W, h: PREVIEW_H1 };
        assert_eq!(snap(pv(1495.0, 890.0), SCREEN), Place::default());
        assert_eq!(snap(pv(300.0, 890.0), SCREEN), at(Edge::Bottom, Anchor::Start, 300.0));
        assert_eq!(snap(pv(790.0, 5.0), SCREEN).anchor, Anchor::Center);
        assert_eq!(snap(pv(790.0, 5.0), SCREEN).edge, Edge::Top);
        assert_eq!(snap(pv(10.0, 700.0), SCREEN), at(Edge::Left, Anchor::End, 216.0));
        assert_eq!(snap(pv(1550.0, 100.0), SCREEN), at(Edge::Right, Anchor::Start, 100.0));
    }

    #[test]
    fn snap_then_rect_returns_near_the_drop() {
        let dropped = Rect { x: 300.0, y: 890.0, w: PREVIEW_W, h: PREVIEW_H1 };
        let p = snap(dropped, SCREEN);
        assert_eq!(rect(&p, Size::preview(1), SCREEN).x, 300.0);
    }
}
