use super::*;
use crate::geometry::{Anchor, Edge};
use crate::hotkey::{Code, Hotkey, Mods, Record};
use crate::look::{Choice, Group, Line as LookLine};
use crate::view::{Face, Shortcut, Tab};

const WALL: i64 = 1_800_000_000_000;
const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 1707.0, h: 920.0 };
const SPOT: Spot = Spot { at: (1500.0, 900.0), area: AREA };
const IN_EXPANDED: (f32, f32) = (1500.0, 700.0);
const PINK: Rgb = [0xff, 0x58, 0xa8];
/// Card-relative points of Expanded.
const EMPTY: (f32, f32) = (140.0, 200.0);

/// One way to end something, with its name.
type End = (&'static str, fn(&mut App));

fn app() -> App {
    let mut a = App::new(Saved::default(), 0, WALL);
    a.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
    a
}

fn point(a: &mut App, p: (f32, f32), now: i64) -> Vec<Effect> {
    a.event(Event::Pointer { pos: Some(p), buttons: false }, now)
}

/// A button goes down far from everything of ours, as the program tells it.
fn press_outside(a: &mut App, now: i64) -> Vec<Effect> {
    point(a, (100.0, 100.0), now);
    a.event(Event::OutsidePress, now)
}

/// A point of the panel's card.
fn on_panel(a: &mut App, (x, y): (f32, f32), now: i64) {
    let ex = a.rects().1;
    point(a, (ex.x + x, ex.y + y), now);
}

/// The panel is open, pinned or not, at `now` 1000.
fn expanded() -> App {
    let mut a = app();
    a.event(Event::Call, 0);
    point(&mut a, (1550.0, 910.0), 500);
    a.event(Event::Click(Hit::Big), 1000);
    assert_eq!(a.vis(), Vis::Expanded);
    point(&mut a, IN_EXPANDED, 1001);
    a
}

fn menu_click(a: &mut App, item: MenuItem, now: i64) -> Vec<Effect> {
    a.event(Event::RightPress, now);
    a.event(Event::TrayMenu(SPOT), now);
    a.event(Event::MenuClick(item), now)
}

/// Settings open over the panel at `now` 2000.
fn settings() -> App {
    let mut a = expanded();
    menu_click(&mut a, MenuItem::Settings, 2000);
    assert!(a.settings().is_some());
    a
}

fn card(a: &App) -> view::Settings {
    a.settings().expect("settings")
}

fn set(a: &mut App, hit: SetHit, now: i64) -> Vec<Effect> {
    a.event(Event::SettingsClick(hit), now)
}

fn tab(a: &mut App, group: Group, now: i64) {
    set(a, SetHit::Tab(Tab::Group(group)), now);
}

fn over(a: &mut App, hit: SetHit, now: i64) -> Vec<Effect> {
    a.event(Event::SettingsHover(Some(hit)), now)
}

fn key(a: &mut App, key: Key, now: i64) -> Vec<Effect> {
    a.event(Event::Key(key), now)
}

fn click(a: &mut App, hit: Hit, now: i64) -> Vec<Effect> {
    a.event(Event::Click(hit), now)
}

fn right(a: &mut App, hit: Hit, now: i64) -> Vec<Effect> {
    a.event(Event::RightPress, now);
    a.event(Event::RightClick { hit, spot: SPOT }, now)
}

fn front(a: &mut App, exclusive: bool, now: i64) -> Vec<Effect> {
    a.event(Event::Front { blocked: exclusive, exclusive, covered: exclusive }, now)
}

fn started(a: &mut App, now: i64) {
    click(a, Hit::Start, now);
    assert_eq!(a.core.cd[0].kind, Kind::Running);
}

fn ring(a: &App, now: i64) -> (RingKind, String, String) {
    match a.expanded(0, now).main {
        Main::Ring { kind, digits, rings_at, .. } => (kind, digits, rings_at),
        m => panic!("{m:?}"),
    }
}

fn worn(a: &App, group: Group) -> Choice {
    a.look().groups[group as usize].choice
}

// ---- opening ----

#[test]
fn settings_open_on_the_themes_from_hidden_preview_and_expanded() {
    for vis in [Vis::Hidden, Vis::Preview, Vis::Expanded] {
        let mut a = if vis == Vis::Expanded { expanded() } else { app() };
        if vis == Vis::Preview {
            a.event(Event::Call, 0);
        }
        assert_eq!(a.vis(), vis);
        let fx = menu_click(&mut a, MenuItem::Settings, 1500);
        assert_eq!(a.vis(), Vis::Expanded);
        assert_eq!(card(&a).tab, Tab::Themes);
        assert!(fx.contains(&Effect::ReadAutostart));
        assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)));
    }
}

#[test]
fn from_preview_settings_show_the_countdown_that_preview_shows_first() {
    let mut a = app();
    a.core.cd[1] = Countdown { kind: Kind::Running, deadline: 90_000, total_ms: 90_000, ..Countdown::idle(90) };
    a.event(Event::Call, 100);
    menu_click(&mut a, MenuItem::Settings, 200);
    assert_eq!(a.expanded(0, 200).shown, 1);

    let mut b = expanded();
    b.core.cd[1] = a.core.cd[1].clone();
    menu_click(&mut b, MenuItem::Settings, 2000);
    assert_eq!(b.expanded(0, 2000).shown, 0, "an open panel keeps what it shows");
}

#[test]
fn opening_commits_a_typed_time_and_closes_the_preset_window_first() {
    let mut a = expanded();
    click(&mut a, Hit::Reel(Col::Minutes, 0), 1500);
    key(&mut a, Key::Digit(7), 1600);
    menu_click(&mut a, MenuItem::Settings, 2000);
    assert!(a.picker.editing().is_none());
    assert_eq!(a.core.cd[0].armed, 7 * 60);

    let mut a = expanded();
    right(&mut a, Hit::Preset(0), 1500);
    assert!(a.presets.window.is_some());
    menu_click(&mut a, MenuItem::Settings, 2000);
    assert!(a.presets.window.is_none());
}

#[test]
fn opening_counts_a_finished_countdown_as_seen() {
    let mut a = app();
    a.core.cd[0] = Countdown { kind: Kind::Running, deadline: 1000, total_ms: 1000, ..Countdown::idle(1) };
    a.event(Event::Tick, 1000);
    assert!(!a.core.cd[0].ack);
    menu_click(&mut a, MenuItem::Settings, 1200);
    assert!(a.core.cd[0].ack);
}

#[test]
fn in_game_mode_settings_are_refused_also_from_an_open_menu() {
    let mut a = expanded();
    front(&mut a, true, 1500);
    a.event(Event::TrayMenu(SPOT), 1600);
    assert!(a.menu().is_none());
    a.event(Event::MenuClick(MenuItem::Settings), 1600);
    assert!(a.settings().is_none());
    a.open_settings(1700, &mut Vec::new());
    assert!(a.settings().is_none());
}

// ---- ending ----

#[test]
fn settings_end_with_esc_settings_again_outside_insert_game_lock_display_and_quit() {
    let ends: [End; 8] = [
        ("esc", |a| drop(key(a, Key::Escape, 3000))),
        ("settings again", |a| drop(menu_click(a, MenuItem::Settings, 3000))),
        ("outside", |a| drop(press_outside(a, 3000))),
        ("insert", |a| drop(a.event(Event::Toggle, 3000))),
        ("game", |a| drop(front(a, true, 3000))),
        ("lock or display off", |a| drop(a.event(Event::Suspend, 3000))),
        ("display change", |a| drop(a.event(Event::Screen { w: 1280.0, h: 720.0 }, 3000))),
        ("quit", |a| drop(menu_click(a, MenuItem::Quit, 3000))),
    ];
    for (name, end) in ends {
        let mut a = settings();
        // a preview and a line in the hand end with them
        tab(&mut a, Group::Arc, 2100);
        a.event(Event::SettingsPress { hit: SetHit::Line(LookLine::Hue), along: 0.5 }, 2200);
        let chosen = a.look;
        end(&mut a);
        assert!(a.settings().is_none(), "{name}");
        assert_eq!(*a.look(), chosen, "{name}");
        a.event(Event::Tick, 60_000);
        assert!(a.settings().is_none(), "{name}: never reopened by itself");
    }
}

#[test]
fn a_drag_in_progress_ends_with_the_settings() {
    let mut a = settings();
    a.event(Event::PanelDragged(true), 2100);
    let fx = key(&mut a, Key::Escape, 2200);
    assert!(fx.contains(&Effect::EndDrag));

    let mut a = settings();
    a.event(Event::SettingsPress { hit: SetHit::Line(LookLine::Glass), along: 1.0 }, 2100);
    let fx = a.event(Event::Suspend, 2200);
    assert!(fx.contains(&Effect::EndDrag) && fx.contains(&Effect::Save));
}

#[test]
fn quit_hides_the_panel_and_asks_to_quit() {
    let mut a = settings();
    let fx = menu_click(&mut a, MenuItem::Quit, 3000);
    assert!(fx.contains(&Effect::Quit) && fx.contains(&Effect::Hide));
}

#[test]
fn after_esc_the_panel_is_an_ordinary_open_one() {
    let mut a = settings();
    key(&mut a, Key::Escape, 2500);
    assert_eq!(a.vis(), Vis::Expanded);
    click(&mut a, Hit::Start, 3000);
    assert_eq!(a.core.cd[0].kind, Kind::Running);
    point(&mut a, (300.0, 300.0), 3100);
    a.event(Event::Tick, 60_000);
    assert_ne!(a.vis(), Vis::Expanded);
}

#[test]
fn while_settings_are_open_the_panel_does_not_leave_by_itself() {
    let mut a = settings();
    point(&mut a, (300.0, 300.0), 2100);
    a.event(Event::Tick, 90_000);
    assert_eq!(a.vis(), Vis::Expanded);
    assert!(a.settings().is_some());
}

// ---- keys and the keyboard ----

#[test]
fn only_esc_is_read_and_nothing_typed_reaches_the_reels() {
    let mut a = settings();
    let before = a.core.cd[0].clone();
    for k in [Key::Digit(5), Key::Up, Key::Enter, Key::Space, Key::Tab] {
        key(&mut a, k, 2100);
    }
    assert_eq!(a.core.cd[0], before);
    assert!(a.picker.editing().is_none() && a.settings().is_some());
}

#[test]
fn the_keyboard_is_wanted_while_typing_with_a_menu_and_with_settings_that_are_not_away() {
    let mut a = expanded();
    let fx = click(&mut a, Hit::Reel(Col::Minutes, 0), 1500);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)));
    let fx = a.event(Event::TrayMenu(SPOT), 1600);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Menu)));
    let fx = key(&mut a, Key::Escape, 1700);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)), "back to the typing");

    let mut a = settings();
    let fx = a.event(Event::FocusLost, 2100);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: false }));
    let fx = a.event(Event::SettingsPress { hit: SetHit::Body, along: 0.0 }, 2200);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)), "a press on the card comes back");
    a.event(Event::FocusLost, 2300);
    let fx = a.event(Event::Press(Hit::Body), 2400);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)), "and one on the panel");
    let fx = key(&mut a, Key::Escape, 2500);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: true }));
}

#[test]
fn after_a_click_outside_the_focus_is_not_given_back() {
    let mut a = settings();
    let fx = press_outside(&mut a, 2100);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: false }));
}

#[test]
fn a_press_between_the_panel_and_the_edge_of_the_screen_keeps_the_settings() {
    let mut a = settings();
    let ex = a.rects().1;
    point(&mut a, (ex.x + ex.w / 2.0, ex.bottom() + 4.0), 2100);
    a.event(Event::OutsidePress, 2100);
    assert!(a.settings().is_some());
}

#[test]
fn alt_tab_ends_the_preview_and_the_held_line_and_keeps_the_settings() {
    let mut a = settings();
    over(&mut a, SetHit::Theme(2), 2100);
    assert_ne!(*a.look(), a.look);
    a.event(Event::FocusLost, 2200);
    assert_eq!(*a.look(), a.look);
    assert!(a.settings().is_some());

    a.event(Event::SettingsPress { hit: SetHit::Line(LookLine::Glass), along: 1.0 }, 2300);
    let fx = a.event(Event::FocusLost, 2400);
    assert!(fx.contains(&Effect::EndDrag) && card(&a).held.is_none());
}

// ---- the menu ----

#[test]
fn the_menu_closes_on_focus_loss_outside_press_esc_right_click_game_and_lock() {
    let closes: [End; 6] = [
        ("focus loss", |a| drop(a.event(Event::FocusLost, 2000))),
        ("outside press", |a| drop(a.event(Event::OutsidePress, 2000))),
        ("esc", |a| drop(key(a, Key::Escape, 2000))),
        ("second right click", |a| drop(right(a, Hit::Body, 2000))),
        ("game", |a| drop(front(a, true, 2000))),
        ("lock", |a| drop(a.event(Event::Suspend, 2000))),
    ];
    for (name, close) in closes {
        let mut a = expanded();
        right(&mut a, Hit::Body, 1500);
        assert!(a.menu().is_some());
        close(&mut a);
        assert!(a.menu().is_none(), "{name}");
    }
}

#[test]
fn the_first_esc_closes_the_menu_and_the_next_the_settings() {
    let mut a = settings();
    a.event(Event::TrayMenu(SPOT), 2100);
    key(&mut a, Key::Escape, 2200);
    assert!(a.menu().is_none() && a.settings().is_some());
    key(&mut a, Key::Escape, 2300);
    assert!(a.settings().is_none());
}

#[test]
fn a_right_press_that_closed_the_menu_opens_none_and_the_next_one_does() {
    for lost_first in [false, true] {
        for tray in [false, true] {
            let mut a = expanded();
            right(&mut a, Hit::Body, 1500);
            if lost_first {
                a.event(Event::FocusLost, 1990);
            }
            a.event(Event::RightPress, 2000);
            assert!(a.menu().is_none());
            let again = if tray { Event::TrayMenu(SPOT) } else { Event::RightClick { hit: Hit::Body, spot: SPOT } };
            a.event(again, 2050);
            assert!(a.menu().is_none(), "lost first {lost_first}, tray {tray}");
            a.event(Event::RightPress, 2100);
            a.event(again, 2150);
            assert!(a.menu().is_some(), "lost first {lost_first}, tray {tray}");
        }
    }
}

#[test]
fn a_second_right_press_on_the_icon_closes_the_menu_though_it_is_told_first_as_a_press_outside() {
    let mut a = expanded();
    a.event(Event::TrayMenu(SPOT), 1500);
    a.event(Event::OutsidePress, 1990);
    a.event(Event::RightPress, 2000);
    a.event(Event::TrayMenu(SPOT), 2050);
    assert!(a.menu().is_none());
}

#[test]
fn a_right_click_that_closes_the_menu_still_opens_the_window_of_a_preset() {
    let mut a = expanded();
    right(&mut a, Hit::Body, 1500);
    right(&mut a, Hit::Preset(1), 2000);
    assert!(a.menu().is_none());
    assert_eq!(a.presets.window.map(|w| w.preset), Some(1));
}

#[test]
fn an_alarm_leaves_the_menu_open() {
    let mut a = expanded();
    a.core.cd[0] = Countdown { kind: Kind::Running, deadline: 3000, total_ms: 3000, ..Countdown::idle(3) };
    a.core.nonstop[0] = true;
    a.event(Event::TrayMenu(SPOT), 2000);
    let fx = a.event(Event::Tick, 3000);
    assert!(fx.iter().any(|e| matches!(e, Effect::Alarm { volume: Some(_) })));
    assert!(a.menu().is_some());
}

#[test]
fn the_right_button_asks_for_what_belongs_to_its_place() {
    let open = |hit: Hit, a: &mut App, now| {
        right(a, hit, now);
        let menu = a.menu().is_some();
        a.close_menu();
        menu
    };
    let mut a = expanded();
    for hit in [Hit::Body, Hit::Pin, Hit::Level, Hit::Dot(0), Hit::Start] {
        assert!(open(hit, &mut a, 1500), "{hit:?}");
    }
    for hit in [Hit::Reel(Col::Minutes, 0), Hit::Round(view::Round::Mute)] {
        assert!(!open(hit, &mut a, 1500), "{hit:?}");
    }
    assert!(!open(Hit::Preset(0), &mut a, 1600));
    assert_eq!(a.presets.window.map(|w| w.preset), Some(0));
    assert!(!open(Hit::Preset(0), &mut a, 1700), "it closes the window");
    assert!(a.presets.window.is_none());

    let mut a = settings();
    assert!(open(Hit::Preset(0), &mut a, 2100), "a picture has no windows of presets");
    a.event(Event::RightPress, 2200);
    assert!(a.menu().is_none(), "the settings card has no right button of its own");

    let mut a = app();
    a.event(Event::Call, 0);
    assert!(open(Hit::Big, &mut a, 100), "Preview");
}

#[test]
fn the_menu_holds_the_panel_in_every_state_pinned_too() {
    for pinned in [false, true] {
        for vis in [Vis::Preview, Vis::Expanded] {
            let mut a = if vis == Vis::Expanded { expanded() } else { app() };
            a.core.pinned = pinned;
            if vis == Vis::Preview {
                a.event(Event::Call, 0);
            }
            a.event(Event::TrayMenu(SPOT), 1100);
            point(&mut a, (300.0, 300.0), 1200);
            a.event(Event::Tick, 90_000);
            assert_eq!(a.vis(), vis, "pinned {pinned}");
        }
    }
}

#[test]
fn the_items_are_fixed_on_opening_and_the_dot_of_pin_follows_the_state() {
    let items = |a: &App| a.menu().map(|m| m.rows.iter().map(|r| r.0).collect::<Vec<_>>()).unwrap_or_default();
    let mut a = app();
    a.event(Event::TrayMenu(SPOT), 100);
    assert_eq!(items(&a), [MenuItem::Show, MenuItem::Pin, MenuItem::Settings, MenuItem::Quit]);
    a.event(Event::Call, 200);
    assert_eq!(items(&a).len(), 4);
    a.core.pinned = true;
    assert!(a.menu().is_some_and(|m| m.pinned));
    a.event(Event::RightPress, 300);
    a.event(Event::RightPress, 1000);
    a.event(Event::TrayMenu(SPOT), 1000);
    assert_eq!(items(&a), [MenuItem::Pin, MenuItem::Settings, MenuItem::Quit]);
    a.event(Event::MenuClick(MenuItem::Show), 1100);
    assert!(a.menu().is_some(), "an item that is not there does nothing");
}

#[test]
fn show_and_pin_of_the_menu_do_their_work_and_close_it() {
    let mut a = app();
    menu_click(&mut a, MenuItem::Show, 100);
    assert!(a.vis() == Vis::Preview && a.menu().is_none());
    menu_click(&mut a, MenuItem::Pin, 200);
    assert!(a.core.pinned && a.menu().is_none());
}

#[test]
fn the_menu_stands_over_the_point_and_inside_the_free_part_of_the_monitor() {
    let area = Rect { x: 0.0, y: 40.0, w: 1000.0, h: 700.0 };
    let at = |x, y| {
        let r = menu_rect(Spot { at: (x, y), area }, 3);
        (r.x, r.y, r.w, r.h)
    };
    assert_eq!(at(500.0, 500.0), (500.0, 388.0, 148.0, 112.0));
    assert_eq!(at(999.0, 100.0), (844.0, 44.0, 148.0, 112.0));
    assert_eq!(at(-5.0, 500.0).0, 4.0);
}

// ---- the panel as a picture ----

#[test]
fn a_click_on_the_picture_chooses_the_group_at_the_point_and_presses_nothing() {
    let groups = |a: &mut App, at: &[((f32, f32), Group)]| {
        for &(p, group) in at {
            on_panel(a, p, 3000);
            click(a, Hit::Body, 3000);
            assert_eq!(card(a).tab, Tab::Group(group), "{p:?}");
        }
    };
    let mut a = settings();
    let before = a.core.cd[0].clone();
    groups(&mut a, &[((100.0, 100.0), Group::Accent), ((140.0, 58.0), Group::Ground)]);
    groups(&mut a, &[((40.0, 58.0), Group::Labels), ((140.0, 250.0), Group::Controls), ((40.0, 200.0), Group::Presets)]);
    groups(&mut a, &[((108.0, 20.0), Group::Labels), (EMPTY, Group::Ground)]);
    assert_eq!(a.core.cd[0], before);

    let mut a = expanded();
    started(&mut a, 1500);
    menu_click(&mut a, MenuItem::Settings, 2000);
    groups(&mut a, &[((140.0, 90.0), Group::Labels), ((140.0, 175.0), Group::Labels), ((140.0, 130.0), Group::Accent)]);
    groups(&mut a, &[((140.0, 200.0), Group::Arc), ((70.0, 250.0), Group::Controls), ((4.0, 200.0), Group::Ground)]);
    assert_eq!(a.core.cd[0].kind, Kind::Running);
}

#[test]
fn a_click_on_the_picture_silences_an_alarm_but_not_right_after_an_end() {
    let mut a = settings();
    // the other countdown ends, so that looking at the panel does not count as seeing it
    a.core.cd[1] = Countdown { kind: Kind::Running, deadline: 3000, total_ms: 3000, ..Countdown::idle(3) };
    a.core.nonstop[1] = true;
    a.event(Event::Tick, 3000);
    assert!(core::alarm(&a.core).is_some());
    on_panel(&mut a, EMPTY, 3010);
    click(&mut a, Hit::Body, 3010);
    assert!(core::alarm(&a.core).is_some(), "the guard after an end");
    assert_eq!(card(&a).tab, Tab::Group(Group::Ground));
    let fx = click(&mut a, Hit::Body, 3000 + CLICK_GUARD_MS);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
}

#[test]
fn a_reel_of_the_picture_is_not_pressed_or_dragged_and_a_stand_in_is_not_turned() {
    let mut a = settings();
    let before = a.core.cd[0].clone();
    let reel = Hit::Reel(Col::Minutes, 0);
    a.event(Event::Press(reel), 2100);
    a.event(Event::DragReel { col: Col::Minutes, dy: 60.0, done: false }, 2110);
    a.event(Event::DragReel { col: Col::Minutes, dy: 60.0, done: true }, 2120);
    assert_eq!(a.core.cd[0], before);
    assert!(!a.picker.dragging());

    // under Presets the reels of an idle countdown are only a picture; the wheel still turns the volume
    tab(&mut a, Group::Arc, 2130);
    a.event(Event::Wheel(reel, 1.0), 2140);
    assert_eq!(a.core.cd[0], before);
    let vol = a.core.vol[0];
    a.event(Event::Wheel(Hit::Level, 1.0), 2200);
    assert_ne!(a.core.vol[0], vol, "the volume turns as ever");

    tab(&mut a, Group::Ground, 2300);
    a.event(Event::Wheel(reel, 1.0), 2310);
    assert_ne!(a.core.cd[0], before, "with nothing standing in, the reel turns");
}

#[test]
fn dots_do_not_switch_and_there_are_no_tips_while_settings_are_open() {
    let mut a = settings();
    on_panel(&mut a, (152.0, 20.0), 2100);
    a.event(Event::Hover(Some(Hit::Dot(1))), 2100);
    a.event(Event::Tick, 2100 + 10_000);
    assert_eq!(a.expanded(0, 12_100).shown, 0);
    a.event(Event::Hover(Some(Hit::Pin)), 13_000);
    a.event(Event::Tick, 30_000);
    assert!(a.tip().is_none());
}

#[test]
fn the_colours_of_a_group_stay_bright_under_its_sign() {
    let mut a = settings();
    over(&mut a, SetHit::Tab(Tab::Group(Group::Labels)), 2100);
    assert_eq!(a.expanded(0, 2100).hot, Some(Group::Labels));
    assert_eq!(card(&a).name, Tab::Group(Group::Labels));
    over(&mut a, SetHit::Tab(Tab::Group(Group::Arc)), 2200);
    assert_eq!(a.expanded(0, 2200).hot, None, "there is no ring before a start");
    a.event(Event::SettingsHover(None), 2300);
    assert_eq!(a.expanded(0, 2300).hot, None);
}

#[test]
fn under_hover_a_drawn_pointer_walks_while_the_real_one_is_away() {
    let mut a = settings();
    point(&mut a, (300.0, 300.0), 2100);
    tab(&mut a, Group::Hover, 2200);
    let first = a.expanded(0, 2200).lit;
    assert!(first.is_some());
    // the program wakes on the way there as well, while the pointer is moving
    let mut now = 2200;
    while a.expanded(0, now).lit == first {
        now = a.next_wake(now).expect("a step");
        a.event(Event::Tick, now);
    }
    assert!(now <= 2200 + WALK_MS);
    on_panel(&mut a, EMPTY, 2300);
    assert_eq!(a.expanded(0, 2300).lit, None);
}

// ---- stand-ins ----

#[test]
fn stand_ins_change_nothing_of_the_countdown_or_of_what_is_saved() {
    let mut a = settings();
    let (core, saved) = (a.core.clone(), a.saved(2000, WALL));
    let mut fx = Vec::new();
    fx.extend(set(&mut a, SetHit::Tab(Tab::Group(Group::Arc)), 2000));
    assert_eq!(ring(&a, 2000).1, "12:34");
    fx.extend(a.event(Event::Tick, 2000));
    assert!(a.core == core && a.saved(2000, WALL) == saved);
    assert!(!fx.iter().any(|e| matches!(e, Effect::Alarm { .. } | Effect::KeepAwake(_) | Effect::Save)));

    let mut a = expanded();
    started(&mut a, 1500);
    menu_click(&mut a, MenuItem::Settings, 2000);
    tab(&mut a, Group::Presets, 2100);
    assert!(matches!(a.expanded(0, 2100).main, Main::Pick { .. }));
    assert_eq!(a.core.cd[0].kind, Kind::Running);
    assert!(a.next_wake(2100).is_some_and(|t| t <= a.core.cd[0].deadline));
    a.event(Event::Tick, a.core.cd[0].deadline);
    assert_eq!(a.core.cd[0].kind, Kind::Finished, "the real one ends as it would");
}

#[test]
fn a_stand_in_stands_still_while_the_clock_beside_it_moves_on() {
    let mut a = settings();
    tab(&mut a, Group::Arc, 2000);
    let (kind, digits, at) = ring(&a, 2000);
    assert_eq!(kind, RingKind::Running);
    let later = ring(&a, 2000 + 120_000);
    assert_eq!((later.0, &later.1), (RingKind::Running, &digits));
    let Main::Ring { rings_at, .. } = a.expanded(60_000, 62_000).main else { panic!("ring") };
    assert_ne!(rings_at, at);
    let wake = a.next_wake(2000).expect("the next minute");
    assert!(wake <= 62_000);
}

// ---- colours, saving, Windows ----

#[test]
fn a_line_is_saved_on_release_a_click_and_the_wheel_at_once_a_preview_never() {
    let mut a = settings();
    let start = a.look;
    let fx = over(&mut a, SetHit::Theme(1), 2100);
    assert!(fx.contains(&Effect::Recolour) && !fx.contains(&Effect::Save));
    assert_eq!(a.saved(2100, WALL).look, start);

    let fx = a.event(Event::SettingsPress { hit: SetHit::Line(LookLine::Glass), along: 0.5 }, 2200);
    assert!(!fx.contains(&Effect::Save));
    let fx = a.event(Event::SettingsDrag { along: 2.0 }, 2300);
    assert!(fx.contains(&Effect::Recolour) && !fx.contains(&Effect::Save));
    assert_eq!(a.look().glass, look::MAX_GLASS);
    let fx = a.event(Event::SettingsRelease, 2400);
    assert!(fx.contains(&Effect::Save));
    assert_eq!(a.saved(2400, WALL).look.glass, look::MAX_GLASS);

    let fx = set(&mut a, SetHit::Theme(2), 2500);
    assert!(fx.contains(&Effect::Save));
    let fx = a.event(Event::SettingsWheel(SetHit::Line(LookLine::Glass), -1.0), 2600);
    assert!(fx.contains(&Effect::Save));
    assert_eq!(a.look.glass, look::MAX_GLASS - 2);
}

#[test]
fn no_preview_while_a_button_is_held() {
    let mut a = settings();
    a.event(Event::Pointer { pos: Some((1300.0, 700.0)), buttons: true }, 2100);
    over(&mut a, SetHit::Theme(3), 2200);
    assert_eq!(*a.look(), a.look);
    point(&mut a, (1300.0, 700.0), 2300);
    over(&mut a, SetHit::Theme(3), 2400);
    assert_eq!(a.look().theme(), Some(3));
}

#[test]
fn mixture_ring_and_sixth_circle_are_of_the_chosen_colours_not_of_the_tried() {
    let mut a = settings();
    tab(&mut a, Group::Arc, 2100);
    over(&mut a, SetHit::Swatch(Choice::Ready(3)), 2200);
    assert_eq!(worn(&a, Group::Arc), Choice::Ready(3));
    let c = card(&a);
    assert_eq!((c.ring, c.chosen), (0, Some(Choice::Ready(0))));
    set(&mut a, SetHit::Tab(Tab::Themes), 2300);
    assert_eq!(card(&a).themes.len(), 5);
    tab(&mut a, Group::Arc, 2400);
    set(&mut a, SetHit::Swatch(Choice::Ready(3)), 2500);
    set(&mut a, SetHit::Tab(Tab::Themes), 2600);
    assert_eq!((card(&a).themes.len(), card(&a).ring), (6, 5));
}

#[test]
fn a_missing_colour_of_windows_shows_the_first_of_the_row() {
    let mut a = settings();
    tab(&mut a, Group::Accent, 2100);
    let face = |a: &App| card(a).swatches[5];
    assert_eq!(face(&a), (Choice::Windows, Face::Colour(Group::Accent.ready()[0])));
    set(&mut a, SetHit::Swatch(Choice::Windows), 2200);
    let fx = a.event(Event::WindowsColour(Some(PINK)), 2300);
    assert_eq!(fx.iter().filter(|e| **e == Effect::Recolour).count(), 1);
    assert_eq!(face(&a), (Choice::Windows, Face::Colour(PINK)));
    let fx = a.event(Event::WindowsColour(Some(PINK)), 2400);
    assert!(!fx.contains(&Effect::Recolour));
}

#[test]
fn the_sign_of_the_panel_is_the_wheel_while_its_colour_is_his_own() {
    let mut a = settings();
    tab(&mut a, Group::Ground, 2100);
    assert!(matches!(card(&a).ground, Face::Colour(_)));
    set(&mut a, SetHit::Swatch(Choice::Own), 2200);
    assert_eq!(card(&a).ground, Face::Wheel);
    set(&mut a, SetHit::Swatch(Choice::Ready(1)), 2300);
    assert!(matches!(card(&a).ground, Face::Colour(_)));
}

#[test]
fn start_with_windows_is_read_on_opening_and_shows_what_is_set() {
    let mut a = settings();
    assert!(!card(&a).autostart);
    a.event(Event::Autostart(true), 2100);
    assert!(card(&a).autostart);
    let fx = set(&mut a, SetHit::Autostart, 2200);
    assert!(fx.contains(&Effect::ToggleAutostart));
    assert!(card(&a).autostart, "until the system answers");
    a.event(Event::Autostart(false), 2300);
    assert!(!card(&a).autostart);
}

// ---- places ----

#[test]
fn the_card_follows_a_dragged_panel_and_the_side_is_chosen_on_drop() {
    let mut a = settings();
    assert!(!card(&a).right);
    let before = card(&a).rect;
    a.event(Event::PanelDragged(true), 2100);
    a.event(Event::Screen { w: 1920.0, h: 1080.0 }, 2200);
    assert!(a.settings().is_some(), "another monitor during the drag");
    a.event(Event::PanelDragged(false), 2300);
    a.event(Event::Dropped(Rect { x: 8.0, y: 400.0, w: 132.0, h: 62.0 }), 2300);
    assert!(card(&a).right);
    assert_ne!(card(&a).rect, before);
}

#[test]
fn the_card_stands_beside_the_panel_and_clear_of_the_round_buttons() {
    let screen = Screen { w: 1707.0, h: 960.0 };
    let at = |edge, anchor, offset| {
        let place = Place { edge, anchor, offset };
        let c = card_place(&place, screen);
        let panel = geometry::rect(&place, Size::expanded(), screen);
        (c.right, c.wide, c.rect.x - panel.x)
    };
    let (right, wide, dx) = at(Edge::Bottom, Anchor::End, 0.0);
    assert!(!right && !wide && dx == -(SET_W + SET_GAP));
    let (right, wide, dx) = at(Edge::Left, Anchor::Center, 0.0);
    assert!(right && !wide && dx > 0.0);
    let (right, wide, dx) = at(Edge::Right, Anchor::Start, 0.0);
    assert!(!right && wide && dx == -(SET_W + SET_GAP_WIDE));

    let left_of_card = |a: &App| a.arc().at.iter().any(|p| p.0 < 0.0);
    assert!(left_of_card(&expanded()));
    let a = settings();
    assert!(a.takes_left() && !left_of_card(&a), "the round buttons keep off the card");
}

#[test]
fn the_drawn_pointer_glides_and_then_stands_still() {
    let mut a = settings();
    point(&mut a, (300.0, 300.0), 2100);
    tab(&mut a, Group::Hover, 2200);
    assert!(a.animating() && a.expanded(0, 2200).lit_mix == 0.0);
    a.event(Event::Tick, 2200 + 500);
    a.event(Event::Tick, 2200 + 501);
    assert!(!a.animating(), "nothing moves until the next step");
    let v = a.expanded(0, 2701);
    assert!(v.lit.is_some() && v.ghost.is_some() && v.lit_mix == 1.0);
    let step = (2200 / WALK_MS + 1) * WALK_MS;
    let step = if step <= 2701 { step + WALK_MS } else { step };
    a.event(Event::Tick, step);
    a.event(Event::Tick, step + 1);
    assert!(a.animating());
    let (from, mid) = (v.ghost, a.expanded(0, step + 100).ghost);
    assert!(mid != from && mid != a.expanded(0, step + WALK_GLIDE_MS).ghost, "on its way");
    a.event(Event::Tick, step + 500);
    a.event(Event::Tick, step + 501);
    assert!(!a.animating());
}

#[test]
fn the_other_groups_dim_over_a_moment() {
    let mut a = settings();
    let at = |a: &App, now: i64, group: Group| a.expanded(0, now).shade[group as usize];
    set(&mut a, SetHit::Tab(Tab::Themes), 2000);
    a.event(Event::SettingsHover(Some(SetHit::Tab(Tab::Group(Group::Accent)))), 3000);
    assert!(a.animating());
    assert_eq!(at(&a, 3000, Group::Labels), 0.0);
    assert!((0.0..1.0).contains(&at(&a, 3060, Group::Labels)) && at(&a, 3060, Group::Labels) > 0.0);
    assert_eq!((at(&a, 3120, Group::Labels), at(&a, 3120, Group::Accent)), (1.0, 0.0));
    assert_eq!(at(&a, 3000, Group::Presets), 1.0, "buttons change at once");
    a.event(Event::Tick, 3130);
    a.event(Event::Tick, 3131);
    assert!(!a.animating());
}

// ---- the shortcut row ----

fn press_and_click_hotkey(a: &mut App, now: i64) -> Vec<Effect> {
    a.event(Event::SettingsPress { hit: SetHit::Hotkey, along: 0.0 }, now);
    a.event(Event::SettingsRelease, now);
    a.event(Event::SettingsClick(SetHit::Hotkey), now)
}

#[test]
fn recording_a_free_shortcut_commits_and_saves_it() {
    let mut a = settings();
    assert_eq!(a.hotkey(), Some(Hotkey::default()));
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));
    assert!(!a.recording());

    press_and_click_hotkey(&mut a, 2100);
    assert!(a.recording());
    assert_eq!(card(&a).shortcut, Shortcut::Recording);

    let want = Hotkey::new(Mods { ctrl: true, shift: true, ..Mods::NONE }, Code::Letter(b'T')).unwrap();
    let fx = a.event(Event::Record(Record::Key(want)), 2200);
    assert!(fx.contains(&Effect::TryHotkey(want)));
    assert!(a.recording(), "stays recording until the system answers");
    assert_eq!(a.hotkey(), Some(Hotkey::default()));

    let fx = a.event(Event::HotkeyTried { key: want, free: true }, 2210);
    assert!(!a.recording());
    assert!(fx.contains(&Effect::Save));
    assert_eq!(a.hotkey(), Some(want));
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ctrl+Shift+T".into())));
    assert_eq!(a.saved(2210, WALL).hotkey, Some(want));

    let text = a.saved(2210, WALL).to_text();
    assert!(text.contains("hotkey = Ctrl+Shift+T\n"));
    assert_eq!(Saved::from_text(&text).hotkey, Some(want));
}

#[test]
fn a_taken_shortcut_shows_taken_until_next_wake_and_keeps_the_old_one() {
    let mut a = settings();
    let want = Hotkey::new(Mods::NONE, Code::F(9)).unwrap();
    press_and_click_hotkey(&mut a, 2100);
    a.event(Event::Record(Record::Key(want)), 2200);
    let fx = a.event(Event::HotkeyTried { key: want, free: false }, 2210);
    assert!(!a.recording());
    assert!(!fx.contains(&Effect::Save));
    assert_eq!(a.hotkey(), Some(Hotkey::default()));
    assert_eq!(card(&a).shortcut, Shortcut::Taken);

    let due = 2210 + TAKEN_MS;
    assert_eq!(a.next_wake(2210), Some(due));
    a.event(Event::Tick, due - 1);
    assert_eq!(card(&a).shortcut, Shortcut::Taken);
    let fx = a.event(Event::Tick, due);
    assert!(fx.contains(&Effect::Redraw));
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));

    // clicking the row while Taken starts recording again at once
    press_and_click_hotkey(&mut a, 4000);
    a.event(Event::Record(Record::Key(want)), 4010);
    a.event(Event::HotkeyTried { key: want, free: false }, 4020);
    assert_eq!(card(&a).shortcut, Shortcut::Taken);
    press_and_click_hotkey(&mut a, 4100);
    assert!(a.recording());
    assert_eq!(card(&a).shortcut, Shortcut::Recording);
}

#[test]
fn a_shortcut_held_by_another_program_shows_taken_until_it_is_free_or_changed() {
    let mut a = settings();
    a.event(Event::HotkeyRefused(true), 2000);
    assert_eq!(card(&a).shortcut, Shortcut::Taken);
    assert_eq!(a.hotkey(), Some(Hotkey::default()), "the choice stays");
    a.event(Event::HotkeyRefused(false), 2010);
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));

    a.event(Event::HotkeyRefused(true), 2020);
    press_and_click_hotkey(&mut a, 2100);
    assert_eq!(card(&a).shortcut, Shortcut::Recording);
    let want = Hotkey::new(Mods::NONE, Code::F(9)).unwrap();
    a.event(Event::Record(Record::Key(want)), 2200);
    a.event(Event::HotkeyTried { key: want, free: true }, 2210);
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("F9".into())));

    a.event(Event::HotkeyRefused(true), 2300);
    press_and_click_hotkey(&mut a, 2400);
    a.event(Event::Record(Record::Clear), 2500);
    assert_eq!(card(&a).shortcut, Shortcut::Is(None));
}

#[test]
fn esc_cancels_recording_and_a_second_esc_closes_the_settings() {
    for cancel_by_record in [true, false] {
        let mut a = settings();
        press_and_click_hotkey(&mut a, 2100);
        assert!(a.recording());
        if cancel_by_record {
            a.event(Event::Record(Record::Cancel), 2200);
        } else {
            key(&mut a, Key::Escape, 2200);
        }
        assert!(!a.recording(), "record={cancel_by_record}");
        assert!(a.settings().is_some(), "settings stay open");
        assert_eq!(a.hotkey(), Some(Hotkey::default()));
        key(&mut a, Key::Escape, 2300);
        assert!(a.settings().is_none(), "second Esc closes");
    }
}

#[test]
fn backspace_turns_the_shortcut_off_and_saves_off() {
    let mut a = settings();
    press_and_click_hotkey(&mut a, 2100);
    let fx = a.event(Event::Record(Record::Clear), 2200);
    assert!(!a.recording());
    assert!(fx.contains(&Effect::Save));
    assert_eq!(a.hotkey(), None);
    assert_eq!(card(&a).shortcut, Shortcut::Is(None));
    let text = a.saved(2200, WALL).to_text();
    assert!(text.contains("hotkey = off\n"));
    assert_eq!(Saved::from_text(&text).hotkey, None);
    assert_eq!(Saved::from_text("").hotkey, Some(Hotkey::default()));
    assert_eq!(Saved::from_text("hotkey = garbage\n").hotkey, Some(Hotkey::default()));
    assert_eq!(Saved::from_text("hotkey = Ctrl+C\n").hotkey, Some(Hotkey::default()));
}

#[test]
fn a_second_click_on_the_row_cancels_recording() {
    let mut a = settings();
    press_and_click_hotkey(&mut a, 2100);
    assert!(a.recording());
    // press on the row itself must not cancel before the click toggles it back
    a.event(Event::SettingsPress { hit: SetHit::Hotkey, along: 0.0 }, 2200);
    assert!(a.recording());
    a.event(Event::SettingsRelease, 2200);
    a.event(Event::SettingsClick(SetHit::Hotkey), 2200);
    assert!(!a.recording());
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));
}

#[test]
fn presses_elsewhere_right_button_menu_focus_loss_and_suspend_cancel_recording() {
    type Cancel = (&'static str, fn(&mut App), bool);
    let cancels: [Cancel; 7] = [
        ("press elsewhere on card", |a| drop(a.event(Event::SettingsPress { hit: SetHit::Body, along: 0.0 }, 2200)), true),
        ("click another row on card", |a| drop(set(a, SetHit::Games, 2200)), true),
        ("press on panel", |a| drop(a.event(Event::Press(Hit::Body), 2200)), true),
        ("right button", |a| drop(a.event(Event::RightPress, 2200)), true),
        ("opening a menu", |a| drop(a.event(Event::TrayMenu(SPOT), 2200)), true),
        ("focus loss", |a| drop(a.event(Event::FocusLost, 2200)), true),
        ("suspend", |a| drop(a.event(Event::Suspend, 2200)), false),
    ];
    for (name, cancel, keeps_settings) in cancels {
        let mut a = settings();
        press_and_click_hotkey(&mut a, 2100);
        assert!(a.recording());
        cancel(&mut a);
        assert!(!a.recording(), "{name}");
        assert_eq!(a.settings().is_some(), keeps_settings, "{name}");
        assert_eq!(a.hotkey(), Some(Hotkey::default()), "{name}");
    }
}

#[test]
fn a_late_answer_or_record_after_cancel_changes_nothing() {
    let mut a = settings();
    let want = Hotkey::new(Mods::NONE, Code::F(8)).unwrap();
    press_and_click_hotkey(&mut a, 2100);
    a.event(Event::Record(Record::Key(want)), 2200);
    a.event(Event::Record(Record::Cancel), 2210);
    assert!(!a.recording());

    let fx = a.event(Event::HotkeyTried { key: want, free: true }, 2220);
    assert!(!fx.contains(&Effect::Save));
    assert_eq!(a.hotkey(), Some(Hotkey::default()));
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));

    let fx = a.event(Event::HotkeyTried { key: want, free: false }, 2230);
    assert!(!fx.contains(&Effect::Save));
    assert_eq!(card(&a).shortcut, Shortcut::Is(Some("Ins".into())));

    let fx = a.event(Event::Record(Record::Clear), 2240);
    assert!(!fx.contains(&Effect::Save));
    assert_eq!(a.hotkey(), Some(Hotkey::default()));
}
