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
    /// The menu is open: a press anywhere closes it.
    pub menu: bool,
    /// The settings are open and the pointer is on none of our cards.
    pub away: bool,
}

/// The poll period in ms, or `None` for no poll at all.
pub fn poll_rate(i: PollInput) -> Option<u32> {
    if i.suspended {
        return None;
    }
    if i.menu {
        return Some(ACTIVE_MS);
    }
    if i.away {
        return Some(IDLE_MS);
    }
    match i.vis {
        Vis::Hidden if i.in_edge => Some(ACTIVE_MS),
        Vis::Hidden => Some(IDLE_MS),
        _ => i.needs_pointer.then_some(if i.resting { IDLE_MS } else { ACTIVE_MS }),
    }
}

/// What says whether a poll has anything new to see.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rest {
    pub vis_expanded: bool,
    /// The pointer is where the last poll saw it, and the panel is shown as it was then.
    pub still: bool,
    /// A button is down.
    pub held: bool,
    pub over_ours: bool,
    pub menu: bool,
    pub settings: bool,
    /// The user did something since the last full poll.
    pub input: bool,
}

/// Whether the poll may stop before the buttons: looking whether a game is in front, which has to
/// come first, is dear. A press on our windows comes as a message of its own, and beside them it
/// matters to the settings only, so there it is enough that nothing at all was done.
pub fn rests(r: Rest) -> bool {
    if r.held || r.menu || !r.vis_expanded && !r.settings {
        return false;
    }
    if r.over_ours { r.still } else { r.settings && !r.input }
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
        PollInput { suspended: false, vis, needs_pointer: needs, in_edge: edge, resting: false, menu: false, away: false }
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
    fn the_settings_with_the_pointer_away_are_polled_slowly() {
        let away = PollInput { away: true, ..input(Vis::Expanded, true, false) };
        assert_eq!(poll_rate(away), Some(IDLE_MS));
        assert_eq!(poll_rate(PollInput { vis: Vis::Hidden, needs_pointer: false, ..away }), Some(IDLE_MS));
        assert_eq!(poll_rate(PollInput { menu: true, ..away }), Some(ACTIVE_MS));
        assert_eq!(poll_rate(PollInput { suspended: true, ..away }), None);
    }

    #[test]
    fn a_poll_rests_only_when_there_is_nothing_new_to_see() {
        let still = Rest { vis_expanded: true, still: true, over_ours: true, ..Rest::default() };
        assert!(rests(still));
        assert!(!rests(Rest { still: false, ..still }));
        assert!(!rests(Rest { held: true, ..still }));
        assert!(!rests(Rest { menu: true, ..still }));
        let away = Rest { settings: true, ..Rest::default() };
        assert!(rests(away), "nothing was done at all");
        assert!(!rests(Rest { input: true, ..away }));
        assert!(!rests(Rest { settings: false, ..away }));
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
