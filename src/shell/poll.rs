//! How often the shell looks at the pointer and at what is in front. No OS calls: the choices only.

use crate::panel::Vis;

/// Period of the pointer poll while the panel is hidden and the pointer is elsewhere, or the
/// pointer stands still on the open panel.
pub const IDLE_MS: u32 = 100;
/// Period while the pointer is on the panel's edge or the panel needs to follow it.
pub const ACTIVE_MS: u32 = 15;
/// Period of the look at what is in front.
pub const FRONT_MS: i64 = 500;
/// The same while the game gate is still counting its clear checks.
pub const FRONT_LEAVING_MS: i64 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollInput {
    /// The PC is locked, the display is off or a game owns the screen.
    pub suspended: bool,
    pub vis: Vis,
    /// `App::needs_pointer`.
    pub needs_pointer: bool,
    pub in_edge: bool,
    /// The pointer stands still on the panel: its next move comes as a message of the window.
    pub resting: bool,
}

/// The poll period in ms, or `None` for no poll at all.
pub fn poll_rate(i: PollInput) -> Option<u32> {
    if i.suspended {
        return None;
    }
    match i.vis {
        Vis::Hidden if i.in_edge => Some(ACTIVE_MS),
        Vis::Hidden => Some(IDLE_MS),
        _ => i.needs_pointer.then_some(if i.resting { IDLE_MS } else { ACTIVE_MS }),
    }
}

/// The buttons are only read where a press can matter.
pub fn wants_buttons(vis: Vis, in_edge: bool) -> bool {
    vis == Vis::Expanded || in_edge
}

pub fn front_interval(leaving_game: bool) -> i64 {
    if leaving_game { FRONT_LEAVING_MS } else { FRONT_MS }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vis: Vis, needs: bool, edge: bool) -> PollInput {
        PollInput { suspended: false, vis, needs_pointer: needs, in_edge: edge, resting: false }
    }

    #[test]
    fn hidden_polls_slowly_and_quickly_in_the_strip() {
        assert_eq!(poll_rate(input(Vis::Hidden, false, false)), Some(100));
        assert_eq!(poll_rate(input(Vis::Hidden, false, true)), Some(15));
    }

    #[test]
    fn a_pointer_that_stands_still_on_the_panel_is_polled_slowly() {
        assert_eq!(poll_rate(PollInput { resting: true, ..input(Vis::Expanded, true, false) }), Some(100));
        assert_eq!(poll_rate(PollInput { resting: true, ..input(Vis::Preview, false, false) }), None);
    }

    #[test]
    fn a_visible_panel_polls_only_when_it_needs_the_pointer() {
        assert_eq!(poll_rate(input(Vis::Preview, true, false)), Some(15));
        assert_eq!(poll_rate(input(Vis::Preview, false, false)), None);
        assert_eq!(poll_rate(input(Vis::Expanded, true, false)), Some(15));
    }

    #[test]
    fn nothing_is_polled_while_suspended() {
        for vis in [Vis::Hidden, Vis::Preview, Vis::Expanded] {
            let i = PollInput { suspended: true, ..input(vis, true, true) };
            assert_eq!(poll_rate(i), None);
        }
    }

    #[test]
    fn buttons_are_read_in_the_strip_and_in_expanded_only() {
        assert!(wants_buttons(Vis::Expanded, false));
        assert!(wants_buttons(Vis::Hidden, true));
        assert!(!wants_buttons(Vis::Hidden, false));
        assert!(!wants_buttons(Vis::Preview, false));
    }

    #[test]
    fn the_front_is_looked_at_faster_while_leaving_game_mode() {
        assert_eq!(front_interval(false), 500);
        assert_eq!(front_interval(true), 200);
    }
}
