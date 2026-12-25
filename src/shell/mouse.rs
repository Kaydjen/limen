//! What a press, a move and a release add up to: a click, a drag of a reel or a drag of the panel;
//! and what the right button does.
//! No OS calls: the shell resolves what is under the pointer and passes it in.

use crate::app::Card;
use crate::consts::DRAG_START;
use crate::view::{Col, Hit};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Press(Hit),
    Click(Hit),
    DragReel { col: Col, dy: f32, done: bool },
    PanelDragStart,
    PanelDragMove,
    PanelDrop,
}

#[derive(Clone, Copy, Debug)]
struct Down {
    card: Card,
    hit: Hit,
    from: (i32, i32),
    panel_drag: bool,
}

#[derive(Default)]
pub struct Mouse {
    down: Option<Down>,
    /// What the right button went down on, and in which card.
    right: Option<(Card, Hit)>,
}

/// Preview, the empty space of Expanded and the ring move the panel; everything else is a button.
fn grabs_panel(card: Card, hit: Hit) -> bool {
    card == Card::Preview || hit == Hit::Body || hit.is_ring()
}

/// What is under a still pointer, if it is news to the app: `said` is what it knows.
pub fn changed<T: PartialEq>(under: Option<T>, said: Option<T>) -> Option<Option<T>> {
    (under != said).then_some(under)
}

/// The ring is one thing, whatever part of it is under the pointer.
fn same(a: Hit, b: Hit) -> bool {
    a == b || (a.is_ring() && b.is_ring())
}

impl Mouse {
    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }

    /// The window the button went down in.
    pub fn card(&self) -> Option<Card> {
        self.down.map(|d| d.card)
    }

    /// The pointer is shown as an up-down arrow: over what the wheel turns, and as long as a reel
    /// is held. A panel that is being dragged has the ordinary one.
    pub fn turns(&self, over: Option<Hit>) -> bool {
        match self.down {
            Some(d) => !d.panel_drag && d.hit.turned_by_wheel(),
            None => over.is_some_and(Hit::turned_by_wheel),
        }
    }

    /// Screen px where the button went down.
    pub fn origin(&self) -> Option<(i32, i32)> {
        self.down.map(|d| d.from)
    }

    /// A press on something that reacts; a press on nothing is not remembered.
    pub fn press(&mut self, card: Card, hit: Option<Hit>, at: (i32, i32)) -> Vec<Act> {
        // the left button takes over from the right one
        self.right = None;
        let Some(hit) = hit else { return Vec::new() };
        self.down = Some(Down { card, hit, from: at, panel_drag: false });
        vec![Act::Press(hit)]
    }

    pub fn moved(&mut self, at: (i32, i32), scale: f32) -> Vec<Act> {
        let Some(d) = self.down.as_mut() else { return Vec::new() };
        let (dx, dy) = ((at.0 - d.from.0) as f32 / scale, (at.1 - d.from.1) as f32 / scale);
        if d.panel_drag {
            return vec![Act::PanelDragMove];
        }
        if grabs_panel(d.card, d.hit) {
            if dx.hypot(dy) < DRAG_START {
                return Vec::new();
            }
            d.panel_drag = true;
            return vec![Act::PanelDragStart, Act::PanelDragMove];
        }
        match d.hit {
            Hit::Reel(col, _) => vec![Act::DragReel { col, dy, done: false }],
            _ => Vec::new(),
        }
    }

    /// `hit` is what is under the pointer now.
    pub fn release(&mut self, hit: Option<Hit>, at: (i32, i32), scale: f32) -> Vec<Act> {
        let Some(d) = self.down.take() else { return Vec::new() };
        if d.panel_drag {
            return vec![Act::PanelDrop];
        }
        let mut acts = Vec::new();
        if let Hit::Reel(col, _) = d.hit {
            acts.push(Act::DragReel { col, dy: (at.1 - d.from.1) as f32 / scale, done: true });
        }
        if hit.is_some_and(|h| same(h, d.hit)) {
            acts.push(Act::Click(d.hit));
        }
        acts
    }

    /// The mouse capture was taken away: whatever is going on ends where it is, without a click.
    pub fn lost(&mut self, at: (i32, i32), scale: f32) -> Vec<Act> {
        self.right = None;
        let Some(d) = self.down.take() else { return Vec::new() };
        match d.hit {
            _ if d.panel_drag => vec![Act::PanelDrop],
            Hit::Reel(col, _) => vec![Act::DragReel { col, dy: (at.1 - d.from.1) as f32 / scale, done: true }],
            _ => Vec::new(),
        }
    }
}

impl Mouse {
    /// The right button works on Expanded only and not while the left one is held.
    /// True when the press is remembered: the window then keeps the mouse until the release.
    pub fn right_press(&mut self, card: Card, hit: Option<Hit>) -> bool {
        if self.down.is_some() {
            return false;
        }
        self.right = hit.map(|h| (card, h));
        self.right.is_some()
    }

    /// `hit` is what is under the pointer now. `None` when no right press is being waited for,
    /// else what was clicked, if the button came up over what it went down on.
    pub fn right_release(&mut self, hit: Option<Hit>) -> Option<Option<Hit>> {
        let (card, pressed) = self.right.take()?;
        // Preview as a whole is one thing: its menu is asked for anywhere on it
        Some(hit.filter(|h| card == Card::Preview || same(*h, pressed)).map(|_| pressed))
    }

    /// The card the right button went down in.
    pub fn right_card(&self) -> Option<Card> {
        self.right.map(|(card, _)| card)
    }

    pub fn right_is_down(&self) -> bool {
        self.right.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REEL: Hit = Hit::Reel(Col::Minutes, 0);

    #[test]
    fn press_and_release_on_the_same_thing_is_a_click() {
        let mut m = Mouse::default();
        assert_eq!(m.press(Card::Expanded, Some(Hit::Start), (10, 10)), vec![Act::Press(Hit::Start)]);
        assert_eq!(m.release(Some(Hit::Start), (10, 10), 1.0), vec![Act::Click(Hit::Start)]);
        assert!(!m.is_down());
    }

    #[test]
    fn the_pointer_shows_what_the_wheel_turns() {
        let mut m = Mouse::default();
        let digits = Hit::Ring(Some(Col::Minutes));
        assert!(m.turns(Some(REEL)) && m.turns(Some(digits)) && m.turns(Some(Hit::Level)));
        for other in [Hit::Ring(None), Hit::Body, Hit::Start, Hit::Preset(0), Hit::Pop] {
            assert!(!m.turns(Some(other)), "{other:?}");
        }
        assert!(!m.turns(None));
        // a held reel keeps it wherever the pointer goes, a button held over a reel does not get it
        m.press(Card::Expanded, Some(REEL), (0, 0));
        m.moved((300, 300), 1.0);
        assert!(m.turns(None));
        m.release(None, (300, 300), 1.0);
        m.press(Card::Expanded, Some(Hit::Start), (0, 0));
        assert!(!m.turns(Some(REEL)));
        m.release(None, (0, 0), 1.0);
        // the panel dragged by its digits
        m.press(Card::Expanded, Some(digits), (0, 0));
        assert!(m.turns(Some(digits)));
        m.moved((50, 0), 1.0);
        assert!(!m.turns(Some(digits)));
    }

    #[test]
    fn releasing_on_another_thing_is_no_click() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(Hit::Start), (10, 10));
        assert!(m.release(Some(Hit::Ring(None)), (50, 10), 1.0).is_empty());
        m.press(Card::Expanded, Some(Hit::Start), (10, 10));
        assert!(m.release(None, (500, 10), 1.0).is_empty());
    }

    #[test]
    fn a_press_on_nothing_does_nothing() {
        let mut m = Mouse::default();
        assert!(m.press(Card::Expanded, None, (0, 0)).is_empty());
        assert!(!m.is_down());
        assert!(m.release(None, (0, 0), 1.0).is_empty());
    }

    #[test]
    fn the_panel_is_dragged_after_the_start_distance_only() {
        let mut m = Mouse::default();
        m.press(Card::Preview, Some(Hit::Big), (100, 100));
        assert!(m.moved((100 + 8, 100), 2.25).is_empty());
        assert_eq!(m.moved((100 + 9, 100), 2.25), vec![Act::PanelDragStart, Act::PanelDragMove]);
        assert_eq!(m.moved((300, 100), 2.25), vec![Act::PanelDragMove]);
        assert_eq!(m.release(Some(Hit::Big), (300, 100), 2.25), vec![Act::PanelDrop]);
    }

    #[test]
    fn only_the_body_of_expanded_moves_the_panel() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(Hit::Body), (0, 0));
        assert_eq!(m.moved((20, 0), 1.0), vec![Act::PanelDragStart, Act::PanelDragMove]);
        m.release(None, (20, 0), 1.0);
        m.press(Card::Expanded, Some(Hit::Pin), (0, 0));
        assert!(m.moved((20, 0), 1.0).is_empty());
    }

    #[test]
    fn a_reel_follows_the_pointer_in_logical_px_and_ends_with_done() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(REEL), (50, 100));
        assert_eq!(m.moved((50, 100 + 45), 2.25), vec![Act::DragReel { col: Col::Minutes, dy: 20.0, done: false }]);
        assert_eq!(
            m.release(Some(REEL), (50, 100 + 90), 2.25),
            vec![Act::DragReel { col: Col::Minutes, dy: 40.0, done: true }, Act::Click(REEL)]
        );
    }

    #[test]
    fn lost_capture_ends_a_drag_where_it_is_without_a_click() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(REEL), (0, 0));
        assert_eq!(m.lost((0, 30), 1.0), vec![Act::DragReel { col: Col::Minutes, dy: 30.0, done: true }]);
        m.press(Card::Preview, Some(Hit::Big), (0, 0));
        m.moved((40, 0), 1.0);
        assert_eq!(m.lost((40, 0), 1.0), vec![Act::PanelDrop]);
        assert!(m.lost((0, 0), 1.0).is_empty());
    }

    const RING: Hit = Hit::Ring(Some(Col::Minutes));

    #[test]
    fn the_ring_drags_the_panel_also_when_the_part_under_the_pointer_changes() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(RING), (0, 0));
        assert_eq!(m.moved((30, 0), 1.0), vec![Act::PanelDragStart, Act::PanelDragMove]);
        assert_eq!(m.release(Some(Hit::Ring(None)), (30, 0), 1.0), vec![Act::PanelDrop]);
    }

    #[test]
    fn a_short_press_on_the_ring_is_a_click_whatever_part_it_ends_on() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(RING), (0, 0));
        assert!(m.moved((3, 0), 1.0).is_empty());
        assert_eq!(m.release(Some(Hit::Ring(Some(Col::Seconds))), (3, 0), 1.0), vec![Act::Click(RING)]);
    }

    #[test]
    fn a_press_on_a_round_button_never_drags() {
        let mut m = Mouse::default();
        let round = Hit::Round(crate::view::Round::Mute);
        m.press(Card::Expanded, Some(round), (0, 0));
        assert!(m.moved((40, 40), 1.0).is_empty());
        assert_eq!(m.release(Some(round), (40, 40), 1.0), vec![Act::Click(round)]);
    }

    #[test]
    fn the_right_button_clicks_what_it_went_down_and_came_up_on() {
        let mut m = Mouse::default();
        assert!(m.right_press(Card::Expanded, Some(Hit::Preset(1))));
        assert!(m.right_is_down() && !m.is_down());
        assert_eq!(m.right_release(Some(Hit::Preset(1))), Some(Some(Hit::Preset(1))));
        assert!(!m.right_is_down());
        m.right_press(Card::Expanded, Some(Hit::Preset(1)));
        assert_eq!(m.right_release(Some(Hit::Preset(2))), Some(None));
        m.right_press(Card::Expanded, Some(RING));
        assert_eq!(m.right_release(Some(Hit::Ring(None))), Some(Some(RING)));
        assert_eq!(m.right_release(Some(Hit::Body)), None, "no press, no release");
    }

    #[test]
    fn the_right_button_works_on_the_small_panel_wherever_it_is_pressed() {
        let mut m = Mouse::default();
        assert!(m.right_press(Card::Preview, Some(Hit::Big)));
        assert_eq!(m.right_card(), Some(Card::Preview));
        assert_eq!(m.right_release(Some(Hit::Sub)), Some(Some(Hit::Big)));
        assert!(m.right_press(Card::Preview, Some(Hit::Big)));
        assert_eq!(m.right_release(None), Some(None), "let go beside it");
    }

    #[test]
    fn a_left_drag_never_asks_for_a_menu() {
        let mut m = Mouse::default();
        m.press(Card::Preview, Some(Hit::Big), (0, 0));
        m.moved((400, 0), 1.0);
        assert!(!m.right_is_down());
        assert_eq!(m.right_release(Some(Hit::Big)), None);
    }

    #[test]
    fn a_look_up_again_under_a_still_pointer_sends_only_changes() {
        assert_eq!(changed(Some(1), Some(1)), None);
        assert_eq!(changed::<u8>(None, None), None);
        assert_eq!(changed(Some(2), Some(1)), Some(Some(2)));
        assert_eq!(changed(None, Some(1)), Some(None));
    }

    #[test]
    fn the_right_button_does_nothing_while_the_left_one_is_held() {
        let mut m = Mouse::default();
        m.press(Card::Preview, Some(Hit::Big), (0, 0));
        assert!(!m.right_press(Card::Preview, Some(Hit::Big)));
        assert_eq!(m.right_release(Some(Hit::Big)), None);
        m.press(Card::Expanded, Some(Hit::Start), (0, 0));
        assert!(!m.right_press(Card::Expanded, Some(Hit::Preset(0))));
        assert_eq!(m.right_release(Some(Hit::Preset(0))), None);
        assert_eq!(m.release(Some(Hit::Start), (0, 0), 1.0), vec![Act::Click(Hit::Start)]);
    }

    #[test]
    fn a_left_press_cancels_a_held_right_button() {
        let mut m = Mouse::default();
        for hit in [Some(Hit::Start), None] {
            m.right_press(Card::Expanded, Some(Hit::Preset(0)));
            m.press(Card::Expanded, hit, (0, 0));
            m.release(hit, (0, 0), 1.0);
            assert_eq!(m.right_release(Some(Hit::Preset(0))), None);
        }
    }

    #[test]
    fn a_lost_capture_forgets_the_right_button() {
        let mut m = Mouse::default();
        m.right_press(Card::Expanded, Some(Hit::Preset(0)));
        assert!(m.lost((0, 0), 1.0).is_empty());
        assert!(!m.right_is_down());
    }
}
