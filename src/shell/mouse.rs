//! What a press, a move and a release add up to: a click, a drag of a reel or a drag of the panel.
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
}

/// Preview and the empty space of Expanded move the panel; everything else is a button.
fn grabs_panel(card: Card, hit: Hit) -> bool {
    card == Card::Preview || hit == Hit::Body
}

impl Mouse {
    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }

    /// The window the button went down in.
    pub fn card(&self) -> Option<Card> {
        self.down.map(|d| d.card)
    }

    /// Screen px where the button went down.
    pub fn origin(&self) -> Option<(i32, i32)> {
        self.down.map(|d| d.from)
    }

    /// A press on something that reacts; a press on nothing is not remembered.
    pub fn press(&mut self, card: Card, hit: Option<Hit>, at: (i32, i32)) -> Vec<Act> {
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
        if hit == Some(d.hit) {
            acts.push(Act::Click(d.hit));
        }
        acts
    }

    /// The mouse capture was taken away: whatever is going on ends where it is, without a click.
    pub fn lost(&mut self, at: (i32, i32), scale: f32) -> Vec<Act> {
        let Some(d) = self.down.take() else { return Vec::new() };
        match d.hit {
            _ if d.panel_drag => vec![Act::PanelDrop],
            Hit::Reel(col, _) => vec![Act::DragReel { col, dy: (at.1 - d.from.1) as f32 / scale, done: true }],
            _ => Vec::new(),
        }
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
    fn releasing_on_another_thing_is_no_click() {
        let mut m = Mouse::default();
        m.press(Card::Expanded, Some(Hit::Start), (10, 10));
        assert!(m.release(Some(Hit::Ring), (50, 10), 1.0).is_empty());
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
}
