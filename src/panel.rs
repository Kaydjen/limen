//! When the panel is hidden, a Preview or Expanded. All inputs are passed in; the machine never
//! reads a clock or the pointer itself.

use crate::consts::*;
use crate::geometry::Bounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    Hidden,
    Preview,
    Expanded,
}

/// What the machine needs to know at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub pointer: Option<(f32, f32)>,
    pub buttons: bool,
    pub pinned: bool,
    /// A finished countdown the user has not seen yet.
    pub pending: bool,
    /// The app in front hides or locks the cursor: hover must not reveal the panel.
    pub blocked: bool,
    /// An exclusive full-screen app is in front.
    pub exclusive: bool,
    /// A full-screen app in front has hidden the cursor for a while.
    pub covered: bool,
    /// Typing or dragging inside the panel keeps it open.
    pub typing: bool,
    /// The pointer is on or between the open round buttons, which are part of Expanded.
    pub beside: bool,
    pub edge: Bounds,
    pub strip: Bounds,
    pub preview_region: Bounds,
    pub expanded_region: Bounds,
}

impl Ctx {
    fn hold_open(&self) -> bool {
        self.pinned || self.pending
    }

    fn in_edge(&self) -> bool {
        self.pointer.is_some_and(|p| self.edge.contains(p))
    }

    fn in_strip(&self) -> bool {
        self.pointer.is_some_and(|p| self.strip.contains(p))
    }

    /// A pinned Preview with nothing to tell gives way while the cursor is hidden by a full-screen app.
    fn hidden_by_cover(&self) -> bool {
        self.covered && self.pinned && !self.pending
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelSM {
    pub vis: Vis,
    dwell_at: Option<i64>,
    /// The pointer has already dwelled on the panel's edge: crossing into `strip` opens at once.
    edge_ready: bool,
    leave_at: Option<i64>,
    /// The pointer entered the edge with a button down or after a click: it must leave first.
    strip_cancel: bool,
    /// A panel opened by a call stays until the pointer has been in it, or until this time.
    hold_until: Option<i64>,
    was_exclusive: bool,
    was_covered: bool,
}

impl Default for PanelSM {
    fn default() -> PanelSM {
        PanelSM {
            vis: Vis::Hidden,
            dwell_at: None,
            edge_ready: false,
            leave_at: None,
            strip_cancel: false,
            hold_until: None,
            was_exclusive: false,
            was_covered: false,
        }
    }
}

impl PanelSM {
    fn region(&self, c: &Ctx) -> Bounds {
        if self.vis == Vis::Expanded { c.expanded_region } else { c.preview_region }
    }

    pub fn in_region(&self, c: &Ctx) -> bool {
        (c.beside && self.vis == Vis::Expanded) || c.pointer.is_some_and(|p| self.region(c).contains(p))
    }

    fn hide_delay(&self) -> i64 {
        if self.vis == Vis::Expanded { EXPANDED_HIDE_MS } else { PREVIEW_HIDE_MS }
    }

    fn set_vis(&mut self, c: &Ctx, now: i64, vis: Vis) {
        if self.vis == vis {
            return;
        }
        self.vis = vis;
        self.leave_at = None;
        self.dwell_at = None;
        self.edge_ready = false;
        self.hold_until = None;
        if vis == Vis::Hidden {
            self.strip_cancel = c.in_edge();
        }
        self.reeval(c, now);
    }

    /// Re-check the strip and leave conditions after any change (pointer, pin, a finished countdown, ...).
    pub fn reeval(&mut self, c: &Ctx, now: i64) {
        if self.hold_until.is_some_and(|t| now >= t) {
            self.hold_until = None;
        }
        if self.vis == Vis::Hidden {
            self.reeval_hidden(c, now);
            return;
        }
        if self.in_region(c) {
            self.hold_until = None;
        }
        let needs_timer = self.vis == Vis::Expanded || !c.hold_open();
        if self.in_region(c) || !needs_timer || c.typing || self.hold_until.is_some() {
            self.leave_at = None;
        } else if self.leave_at.is_none() {
            self.leave_at = Some(now + self.hide_delay());
        }
    }

    fn reeval_hidden(&mut self, c: &Ctx, now: i64) {
        if !c.in_edge() {
            self.strip_cancel = false;
            self.dwell_at = None;
            self.edge_ready = false;
        } else if c.blocked {
            self.dwell_at = None;
            self.edge_ready = false;
        } else if !self.strip_cancel {
            if c.buttons {
                self.strip_cancel = true;
                self.dwell_at = None;
                self.edge_ready = false;
            } else if self.edge_ready {
                if c.in_strip() {
                    self.set_vis(c, now, Vis::Preview);
                }
            } else if self.dwell_at.is_none() {
                self.dwell_at = Some(now + DWELL_MS);
            }
        }
    }

    /// A mouse button went down somewhere outside the panel's own windows, or on the edge.
    pub fn on_down(&mut self, c: &Ctx, now: i64) {
        if self.vis == Vis::Hidden {
            if c.in_edge() {
                self.strip_cancel = true;
                self.dwell_at = None;
                self.edge_ready = false;
            }
            return;
        }
        if self.vis == Vis::Expanded && !self.in_region(c) {
            self.close(c, now);
        }
    }

    /// One step of closing: Expanded to hidden (or Preview when pinned or waiting), Preview to hidden.
    pub fn close(&mut self, c: &Ctx, now: i64) {
        if self.vis == Vis::Expanded {
            let to = if c.hold_open() { Vis::Preview } else { Vis::Hidden };
            self.set_vis(c, now, to);
        } else if self.vis == Vis::Preview && !c.hold_open() {
            self.set_vis(c, now, Vis::Hidden);
        }
    }

    pub fn on_timer(&mut self, c: &Ctx, now: i64) {
        if self.hold_until.is_some_and(|t| now >= t) {
            self.hold_until = None;
            self.reeval(c, now);
        }
        if self.dwell_at.is_some_and(|t| now >= t) {
            self.dwell_at = None;
            if !c.blocked && !c.buttons && !self.strip_cancel && c.in_edge() {
                if c.in_strip() {
                    self.set_vis(c, now, Vis::Preview);
                } else {
                    self.edge_ready = true;
                }
            }
        }
        if self.leave_at.is_some_and(|t| now >= t) {
            self.leave_at = None;
            self.close(c, now);
        }
    }

    pub fn expand(&mut self, c: &Ctx, now: i64) {
        if self.vis == Vis::Preview {
            self.set_vis(c, now, Vis::Expanded);
        }
    }

    /// The settings open the whole panel, from whatever it shows.
    pub fn show(&mut self, c: &Ctx, now: i64) {
        self.set_vis(c, now, Vis::Expanded);
    }

    /// The panel goes away at once.
    pub fn hide(&mut self, c: &Ctx, now: i64) {
        self.set_vis(c, now, Vis::Hidden);
    }

    /// A countdown ended: the panel comes out, except over an exclusive full-screen app
    /// (it comes out once that is left, see `on_front`).
    pub fn on_finished(&mut self, c: &Ctx, now: i64) {
        if !c.exclusive && self.vis == Vis::Hidden {
            self.set_vis(c, now, Vis::Preview);
        }
    }

    /// The tray or a second start asks for the panel.
    pub fn call(&mut self, c: &Ctx, now: i64) {
        if self.vis != Vis::Hidden {
            return;
        }
        self.set_vis(c, now, Vis::Preview);
        self.hold(c, now);
    }

    /// The shortcut opens the whole panel; it waits for the pointer as after a call.
    pub fn open(&mut self, c: &Ctx, now: i64) {
        self.set_vis(c, now, Vis::Expanded);
        self.hold(c, now);
    }

    fn hold(&mut self, c: &Ctx, now: i64) {
        if !self.in_region(c) {
            self.hold_until = Some(now + CALLED_HOLD_MS);
            self.reeval(c, now);
        }
    }

    /// The window in front changed: call it with the current flags of `Ctx`.
    pub fn on_front(&mut self, c: &Ctx, now: i64) {
        let (left_exclusive, started_cover, ended_cover) =
            (self.was_exclusive && !c.exclusive, !self.was_covered && c.covered, self.was_covered && !c.covered);
        self.was_exclusive = c.exclusive;
        self.was_covered = c.covered;
        if c.exclusive {
            self.set_vis(c, now, Vis::Hidden);
            return;
        }
        let comes_back = (left_exclusive || ended_cover) && c.hold_open() && !c.hidden_by_cover();
        if started_cover && c.hidden_by_cover() && self.vis == Vis::Preview {
            self.set_vis(c, now, Vis::Hidden);
        } else if comes_back && self.vis == Vis::Hidden {
            self.set_vis(c, now, Vis::Preview);
        }
    }

    /// False only for a pinned or waiting Preview with nothing to wait for: then no pointer polling is needed.
    pub fn needs_pointer(&self, c: &Ctx) -> bool {
        !(self.vis == Vis::Preview && c.hold_open() && self.hold_until.is_none())
    }

    /// The earliest time something changes by itself.
    pub fn next_deadline(&self) -> Option<i64> {
        [self.dwell_at, self.leave_at, self.hold_until].into_iter().flatten().min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Place, Screen, Size, edge_strip, rect, region, strip};

    const SCREEN: Screen = Screen { w: 1707.0, h: 960.0 };
    const IN_EDGE: (f32, f32) = (500.0, 958.0);
    const IN_STRIP: (f32, f32) = (1550.0, 958.0);
    const IN_PREVIEW: (f32, f32) = (1550.0, 910.0);
    const IN_EXPANDED: (f32, f32) = (1500.0, 700.0);
    const FAR: (f32, f32) = (300.0, 300.0);

    fn ctx(pointer: Option<(f32, f32)>) -> Ctx {
        let p = Place::default();
        Ctx {
            pointer,
            buttons: false,
            pinned: false,
            pending: false,
            blocked: false,
            exclusive: false,
            covered: false,
            typing: false,
            beside: false,
            edge: edge_strip(&p, SCREEN),
            strip: strip(&p, SCREEN),
            preview_region: region(&p, rect(&p, Size::preview(1), SCREEN), SCREEN),
            expanded_region: region(&p, rect(&p, Size::expanded(), SCREEN), SCREEN),
        }
    }

    fn with(mut c: Ctx, f: impl FnOnce(&mut Ctx)) -> Ctx {
        f(&mut c);
        c
    }

    fn shown(vis: Vis, c: &Ctx) -> PanelSM {
        let mut sm = PanelSM::default();
        sm.set_vis(c, 0, vis);
        sm
    }

    #[test]
    fn beside_counts_as_inside_for_expanded_only() {
        let c = with(ctx(Some(FAR)), |c| c.beside = true);
        let mut sm = shown(Vis::Expanded, &c);
        assert_eq!(sm.next_deadline(), None);
        sm.on_down(&c, 10);
        assert_eq!(sm.vis, Vis::Expanded);
        let sm = shown(Vis::Preview, &c);
        assert_eq!(sm.next_deadline(), Some(PREVIEW_HIDE_MS));
    }

    #[test]
    fn dwell_in_the_strip_reveals_the_preview() {
        let mut sm = PanelSM::default();
        let c = ctx(Some(IN_STRIP));
        sm.reeval(&c, 1000);
        assert_eq!(sm.next_deadline(), Some(1000 + DWELL_MS));
        sm.on_timer(&c, 1000 + DWELL_MS - 1);
        assert_eq!(sm.vis, Vis::Hidden);
        sm.on_timer(&c, 1000 + DWELL_MS);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn leaving_the_strip_early_cancels() {
        let mut sm = PanelSM::default();
        sm.reeval(&ctx(Some(IN_STRIP)), 0);
        sm.reeval(&ctx(Some(FAR)), 50);
        assert_eq!(sm.next_deadline(), None);
        sm.on_timer(&ctx(Some(FAR)), 500);
        assert_eq!(sm.vis, Vis::Hidden);
    }

    #[test]
    fn entering_with_a_button_down_cancels_until_it_leaves() {
        let mut sm = PanelSM::default();
        let down = with(ctx(Some(IN_STRIP)), |c| c.buttons = true);
        sm.reeval(&down, 0);
        sm.reeval(&ctx(Some(IN_STRIP)), 10);
        assert_eq!(sm.next_deadline(), None);
        sm.reeval(&ctx(Some(FAR)), 20);
        sm.reeval(&ctx(Some(IN_STRIP)), 30);
        assert_eq!(sm.next_deadline(), Some(30 + DWELL_MS));
    }

    #[test]
    fn blocked_stops_only_the_hover_reveal() {
        let mut sm = PanelSM::default();
        let c = with(ctx(Some(IN_STRIP)), |c| c.blocked = true);
        sm.reeval(&c, 0);
        assert_eq!(sm.next_deadline(), None);
        // becomes blocked during the dwell
        sm.reeval(&ctx(Some(IN_STRIP)), 10);
        assert!(sm.next_deadline().is_some());
        sm.on_timer(&c, 10 + DWELL_MS);
        assert_eq!(sm.vis, Vis::Hidden);
        // an end of a countdown still comes out
        sm.on_finished(&c, 500);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn preview_hides_400_ms_after_leaving_and_expanded_after_1000() {
        let c = ctx(Some(FAR));
        let mut sm = shown(Vis::Preview, &c);
        assert_eq!(sm.next_deadline(), Some(PREVIEW_HIDE_MS));
        sm.on_timer(&c, PREVIEW_HIDE_MS);
        assert_eq!(sm.vis, Vis::Hidden);

        let mut sm = shown(Vis::Expanded, &c);
        assert_eq!(sm.next_deadline(), Some(EXPANDED_HIDE_MS));
        sm.on_timer(&c, EXPANDED_HIDE_MS);
        assert_eq!(sm.vis, Vis::Hidden);
    }

    #[test]
    fn coming_back_in_time_keeps_the_panel() {
        let mut sm = shown(Vis::Preview, &ctx(Some(FAR)));
        sm.reeval(&ctx(Some(IN_PREVIEW)), 100);
        assert_eq!(sm.next_deadline(), None);
        sm.on_timer(&ctx(Some(IN_PREVIEW)), 5000);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn typing_keeps_expanded_open() {
        let c = with(ctx(Some(FAR)), |c| c.typing = true);
        let sm = shown(Vis::Expanded, &c);
        assert_eq!(sm.next_deadline(), None);
    }

    #[test]
    fn pinned_expanded_closes_on_leaving_to_a_preview() {
        let c = with(ctx(Some(FAR)), |c| c.pinned = true);
        let mut sm = shown(Vis::Expanded, &c);
        assert_eq!(sm.next_deadline(), Some(EXPANDED_HIDE_MS));
        sm.on_timer(&c, EXPANDED_HIDE_MS);
        assert_eq!(sm.vis, Vis::Preview);
        assert_eq!(sm.next_deadline(), None);
        assert!(!sm.needs_pointer(&c));
    }

    #[test]
    fn pinned_expanded_closes_on_an_outside_press() {
        let c = with(ctx(Some(FAR)), |c| c.pinned = true);
        let mut sm = shown(Vis::Expanded, &c);
        sm.on_down(&c, 10);
        assert_eq!(sm.vis, Vis::Preview);
        // a press inside does nothing
        let inside = with(ctx(Some(IN_EXPANDED)), |c| c.pinned = true);
        let mut sm = shown(Vis::Expanded, &inside);
        sm.on_down(&inside, 10);
        assert_eq!(sm.vis, Vis::Expanded);
        assert!(sm.needs_pointer(&inside));
    }

    #[test]
    fn a_press_on_the_strip_blocks_the_reveal_until_it_leaves() {
        let mut sm = PanelSM::default();
        let c = ctx(Some(IN_STRIP));
        sm.reeval(&c, 0);
        sm.on_down(&c, 50);
        assert_eq!(sm.next_deadline(), None);
        sm.on_timer(&c, 1000);
        assert_eq!(sm.vis, Vis::Hidden);
    }

    #[test]
    fn closing_into_the_strip_needs_a_leave_first() {
        let c = ctx(Some(IN_STRIP));
        let mut sm = shown(Vis::Preview, &ctx(Some(FAR)));
        sm.set_vis(&c, 10, Vis::Hidden);
        assert_eq!(sm.next_deadline(), None);
    }

    #[test]
    fn exclusive_keeps_the_end_of_a_countdown_back_until_left() {
        let mut sm = PanelSM::default();
        let ex = with(ctx(Some(FAR)), |c| {
            c.exclusive = true;
            c.pending = true;
        });
        sm.on_front(&ex, 0);
        sm.on_finished(&ex, 5);
        assert_eq!(sm.vis, Vis::Hidden);
        let out = with(ex, |c| c.exclusive = false);
        sm.on_front(&out, 10);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn exclusive_hides_a_shown_panel() {
        let c = ctx(Some(FAR));
        let mut sm = shown(Vis::Expanded, &c);
        sm.on_front(&with(c, |c| c.exclusive = true), 5);
        assert_eq!(sm.vis, Vis::Hidden);
    }

    #[test]
    fn covered_hides_a_pinned_preview_and_brings_it_back() {
        let pinned = with(ctx(Some(FAR)), |c| c.pinned = true);
        let mut sm = shown(Vis::Preview, &pinned);
        let covered = with(pinned, |c| c.covered = true);
        sm.on_front(&covered, 5);
        assert_eq!(sm.vis, Vis::Hidden);
        sm.on_front(&pinned, 9000);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn covered_does_not_hide_a_waiting_countdown_and_it_still_comes_out() {
        let c = with(ctx(Some(FAR)), |c| {
            c.pinned = true;
            c.pending = true;
            c.covered = true;
        });
        let mut sm = shown(Vis::Preview, &c);
        sm.on_front(&c, 5);
        assert_eq!(sm.vis, Vis::Preview);
        let mut sm = PanelSM::default();
        sm.on_front(&with(c, |c| c.pending = false), 0);
        sm.on_finished(&c, 10);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn a_called_panel_is_held_for_the_pointer_but_not_longer_than_the_limit() {
        let c = ctx(Some(FAR));
        let mut sm = PanelSM::default();
        sm.call(&c, 1000);
        assert_eq!(sm.vis, Vis::Preview);
        assert_eq!(sm.next_deadline(), Some(1000 + CALLED_HOLD_MS));
        sm.on_timer(&c, 3000);
        assert_eq!(sm.vis, Vis::Preview);
        sm.on_timer(&c, 1000 + CALLED_HOLD_MS);
        assert_eq!(sm.next_deadline(), Some(1000 + CALLED_HOLD_MS + PREVIEW_HIDE_MS));
        sm.on_timer(&c, 1000 + CALLED_HOLD_MS + PREVIEW_HIDE_MS);
        assert_eq!(sm.vis, Vis::Hidden);
    }

    #[test]
    fn a_called_panel_released_by_the_pointer_follows_the_normal_leave_rule() {
        let mut sm = PanelSM::default();
        sm.call(&ctx(Some(FAR)), 0);
        sm.reeval(&ctx(Some(IN_PREVIEW)), 1000);
        sm.reeval(&ctx(Some(FAR)), 1500);
        assert_eq!(sm.next_deadline(), Some(1500 + PREVIEW_HIDE_MS));
    }

    #[test]
    fn pointer_is_needed_unless_preview_is_pinned_or_waiting() {
        let c = ctx(Some(FAR));
        assert!(PanelSM::default().needs_pointer(&c));
        assert!(shown(Vis::Preview, &c).needs_pointer(&c));
        let pinned = with(c, |c| c.pinned = true);
        assert!(!shown(Vis::Preview, &pinned).needs_pointer(&pinned));
        let waiting = with(c, |c| c.pending = true);
        assert!(!shown(Vis::Preview, &waiting).needs_pointer(&waiting));
        assert!(shown(Vis::Expanded, &pinned).needs_pointer(&pinned));
        assert!(PanelSM::default().needs_pointer(&pinned));
    }

    #[test]
    fn dwelling_on_the_edge_and_sliding_into_the_strip_reveals_at_once() {
        let mut sm = PanelSM::default();
        let edge = ctx(Some(IN_EDGE));
        sm.reeval(&edge, 0);
        assert_eq!(sm.next_deadline(), Some(DWELL_MS));
        sm.on_timer(&edge, DWELL_MS);
        assert_eq!(sm.vis, Vis::Hidden);
        assert_eq!(sm.next_deadline(), None);
        // sliding along the edge into the strip opens immediately
        sm.reeval(&ctx(Some(IN_STRIP)), DWELL_MS + 50);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn sliding_from_edge_into_strip_mid_dwell_keeps_the_original_deadline() {
        let mut sm = PanelSM::default();
        sm.reeval(&ctx(Some(IN_EDGE)), 0);
        sm.reeval(&ctx(Some(IN_STRIP)), 80);
        assert_eq!(sm.next_deadline(), Some(DWELL_MS));
        sm.on_timer(&ctx(Some(IN_STRIP)), DWELL_MS);
        assert_eq!(sm.vis, Vis::Preview);
    }

    #[test]
    fn leaving_the_edge_clears_edge_readiness() {
        let mut sm = PanelSM::default();
        let edge = ctx(Some(IN_EDGE));
        sm.reeval(&edge, 0);
        sm.on_timer(&edge, DWELL_MS);
        sm.reeval(&ctx(Some(FAR)), DWELL_MS + 10);
        sm.reeval(&ctx(Some(IN_STRIP)), DWELL_MS + 20);
        assert_eq!(sm.vis, Vis::Hidden);
        assert_eq!(sm.next_deadline(), Some(DWELL_MS + 20 + DWELL_MS));
    }
}
