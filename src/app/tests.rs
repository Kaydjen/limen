use super::*;
use crate::arc::Arc;
use crate::ui::layout;
use crate::view::{Dot, Faces, Round};
use crate::geometry::{Anchor, Edge};
use crate::look::{Choice, Look, Wear};

const STRIP_AT: (f32, f32) = (1550.0, 958.0);
const IN_PREVIEW: (f32, f32) = (1550.0, 910.0);
const IN_EXPANDED: (f32, f32) = (1500.0, 700.0);
const FAR: (f32, f32) = (300.0, 300.0);
const WALL: i64 = 1_800_000_000_000;
const HOUR: i64 = 3_600_000;
const MINUTE: i64 = 60_000;

fn app() -> App {
    let mut a = App::new(Saved::default(), 0, WALL);
    a.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
    a
}

fn point(a: &mut App, p: (f32, f32), now: i64) -> Vec<Effect> {
    a.event(Event::Pointer { pos: Some(p), buttons: false }, now)
}

/// Hover the strip, wait out the dwell, click the Preview: Expanded is open at `now` 1000.
fn open_expanded(a: &mut App) -> i64 {
    point(a, STRIP_AT, 0);
    a.event(Event::Tick, DWELL_MS);
    assert_eq!(a.vis(), Vis::Preview);
    point(a, IN_PREVIEW, 500);
    a.event(Event::Click(Hit::Big), 1000);
    assert_eq!(a.vis(), Vis::Expanded);
    point(a, IN_EXPANDED, 1001);
    1001
}

/// An app with Expanded open, and a time after that.
fn opened() -> (App, i64) {
    let mut a = app();
    let t = open_expanded(&mut a) + 400;
    (a, t)
}

fn click(a: &mut App, hit: Hit, now: i64) -> Vec<Effect> {
    a.event(Event::Click(hit), now)
}

fn right(a: &mut App, hit: Hit, now: i64) -> Vec<Effect> {
    let area = Rect { x: 0.0, y: 0.0, w: 1707.0, h: 960.0 };
    a.event(Event::RightClick { hit, spot: Spot { at: IN_EXPANDED, area } }, now)
}

fn hover(a: &mut App, hit: Option<Hit>, now: i64) -> Vec<Effect> {
    a.event(Event::Hover(hit), now)
}

fn wheel(a: &mut App, hit: Hit, notches: f32, now: i64) -> Vec<Effect> {
    a.event(Event::Wheel(hit, notches), now)
}

fn key(a: &mut App, key: Key, now: i64) -> Vec<Effect> {
    a.event(Event::Key(key), now)
}

fn start_preset(a: &mut App, i: usize, now: i64) {
    click(a, Hit::Preset(i), now);
    click(a, Hit::Start, now);
}

fn state_of(a: &App, id: Id) -> Countdown {
    a.state().get(id).clone()
}

fn armed(a: &App) -> i64 {
    state_of(a, Id::Main).armed
}

fn presets(a: &App) -> [i64; 3] {
    a.saved(a.now, WALL).presets
}

const WHITE: Rgb = [255; 3];
const GREY: Rgb = [0xa6; 3];
const RED: Rgb = [0xe5, 0x38, 0x3b];

fn ink(_: Line, t: InkTone) -> Ink {
    Ink { rgb: if t == InkTone::Finished { RED } else { WHITE }, halo: false, on_light: false }
}

fn count(fx: &[Effect], f: impl Fn(&Effect) -> bool) -> usize {
    fx.iter().filter(|e| f(e)).count()
}

/// A point of the card (or beside it) on the screen.
fn on_card(a: &App, (x, y): (f32, f32)) -> (f32, f32) {
    let ex = a.rects().1;
    (ex.x + x, ex.y + y)
}

fn middle(r: crate::ui::shapes::Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn percent(a: &App) -> i64 {
    a.expanded(0, a.now).sound.percent
}

fn pick(a: &App, local: i64) -> (Option<String>, Faces, Option<view::Pop>, [f32; 3]) {
    match a.expanded(local, a.now).main {
        Main::Pick { rings_at, presets, pop, reels, .. } => (rings_at, presets, pop, reels),
        m => panic!("{m:?}"),
    }
}

fn pop(a: &App) -> Option<view::Pop> {
    pick(a, 0).2
}

fn window(a: &App) -> Option<usize> {
    a.presets.window.map(|w| w.preset)
}

fn frames(a: &mut App, now: i64) {
    for _ in 0..60 {
        a.event(Event::Animate(16.0), now);
    }
}

/// The pointer rests on the level until the round buttons are out and at their places; returns the time.
fn open_rounds(a: &mut App, t: i64) -> i64 {
    let p = on_card(a, a.arc().level());
    point(a, p, t);
    hover(a, Some(Hit::Level), t);
    a.event(Event::Tick, t + ROUND_OPEN_MS);
    assert!(a.expanded(0, t + ROUND_OPEN_MS).sound.open);
    let done = t + ROUND_OPEN_MS + 2 * ROUND_LATE_MS + ROUND_MOVE_MS;
    a.event(Event::Tick, done);
    done
}

fn rounds_open(a: &App) -> bool {
    a.expanded(0, a.now).sound.open
}

fn alpha(a: &App, now: i64) -> [f32; 3] {
    a.rounds(now).map_or([0.0; 3], |r| r.alpha)
}

fn non_stop_main(a: &mut App, t: i64) -> i64 {
    click(a, Hit::Round(Round::Mode), t);
    assert!(a.state().nonstop[0]);
    click(a, Hit::Start, t + 10);
    t + 10 + 25 * 60_000
}

// ---- the panel, sound and saved state ----
#[test]
fn hover_reveals_and_a_click_expands() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let (pv, ex) = a.rects();
    assert_eq!((pv.x, pv.y, ex.x, ex.y), (1495.0, 890.0, 1419.0, 668.0));
    assert!(a.next_wake(t).is_none() || a.vis() == Vis::Expanded);
}

#[test]
fn show_effects_come_from_the_edge_only_when_hidden() {
    let mut a = app();
    point(&mut a, STRIP_AT, 0);
    let fx = a.event(Event::Tick, DWELL_MS);
    assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
    point(&mut a, IN_PREVIEW, 200);
    let fx = click(&mut a, Hit::Big, 300);
    assert!(fx.contains(&Effect::Show { card: Card::Expanded, from_edge: false }));
}

#[test]
fn both_countdowns_end_together_and_come_out_once() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    click(&mut a, Hit::Dot(1), t + 800);
    start_preset(&mut a, 0, t + 1200);
    let end = t + 400 + 300_000;
    let fx = a.event(Event::Tick, end + 800);
    assert!(fx.iter().filter(|f| matches!(f, Effect::Chime { .. })).count() >= 1);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
    assert_eq!(state_of(&a, Id::Second).kind, Kind::Finished);
}

#[test]
fn click_guard_ignores_clicks_after_the_content_changed() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    let end = t + 400 + 300_000;
    a.event(Event::Tick, end);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
    click(&mut a, Hit::Done, end + 100);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
    click(&mut a, Hit::Done, end + CLICK_GUARD_MS);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
}

#[test]
fn opening_a_finished_one_silences_it_and_leaving_dismisses_it() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    point(&mut a, FAR, t + 500);
    a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
    assert_eq!(a.vis(), Vis::Hidden);
    let end = t + 400 + 300_000;
    a.event(Event::Tick, end);
    assert_eq!(a.vis(), Vis::Preview);
    assert!(!core::waiting_ids(a.state()).is_empty());
    point(&mut a, IN_PREVIEW, end + 500);
    click(&mut a, Hit::Big, end + 600);
    assert_eq!(a.vis(), Vis::Expanded);
    assert!(core::waiting_ids(a.state()).is_empty());
    assert!(a.state().repeat.is_none());
    point(&mut a, FAR, end + 700);
    a.event(Event::Tick, end + 700 + EXPANDED_HIDE_MS);
    assert_eq!(a.vis(), Vis::Hidden);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
}

#[test]
fn pinned_expanded_closes_on_leaving_and_on_an_outside_press() {
    let mut a = app();
    let t = open_expanded(&mut a);
    click(&mut a, Hit::Pin, t + 400);
    assert!(a.state().pinned);
    point(&mut a, FAR, t + 500);
    a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
    assert_eq!(a.vis(), Vis::Preview);
    assert!(!a.needs_pointer());
    point(&mut a, IN_PREVIEW, t + 2000);
    click(&mut a, Hit::Big, t + 2500);
    assert_eq!(a.vis(), Vis::Expanded);
    assert!(a.needs_pointer());
    point(&mut a, FAR, t + 2600);
    let fx = a.event(Event::OutsidePress, t + 2601);
    assert_eq!(a.vis(), Vis::Preview);
    assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: false }));
}

#[test]
fn typing_takes_the_keyboard_and_enter_starts() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let fx = click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)));
    for k in [Key::Digit(9), Key::Digit(0)] {
        a.event(Event::Key(k), t + 500);
    }
    assert_eq!(state_of(&a, Id::Main).armed, 90 * 60);
    a.event(Event::Key(Key::Digit(0)), t + 600);
    a.event(Event::Key(Key::Digit(5)), t + 600);
    let fx = a.event(Event::Key(Key::Enter), t + 700);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: true }));
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
    assert_eq!(state_of(&a, Id::Main).armed, 90 * 60 + 5);
    assert!(fx.contains(&Effect::KeepAwake(true)));
}

#[test]
fn an_outside_press_commits_typing_and_does_not_return_the_focus() {
    let mut a = app();
    let t = open_expanded(&mut a);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
    a.event(Event::Key(Key::Digit(7)), t + 500);
    point(&mut a, FAR, t + 600);
    let fx = a.event(Event::OutsidePress, t + 601);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: false }));
    assert_eq!(state_of(&a, Id::Main).armed, 7 * 60);
    assert_eq!(a.vis(), Vis::Hidden);
}

#[test]
fn the_test_plays_the_chime_once_and_ends_by_itself() {
    let mut a = app();
    let t = open_expanded(&mut a) + 400;
    let fx = click(&mut a, Hit::Round(Round::Test), t);
    assert!(fx.contains(&Effect::Test { volume: 60, nonstop: false }));
    assert!(a.expanded(0, t).sound.testing);
    assert_eq!(a.next_wake(t), Some(t + CHIME_MS));
    a.event(Event::Tick, t + CHIME_MS);
    assert!(!a.expanded(0, t + CHIME_MS).sound.testing);
}

#[test]
fn the_test_of_a_non_stop_sound_plays_beeps_for_two_seconds() {
    let mut a = app();
    let t = open_expanded(&mut a) + 400;
    click(&mut a, Hit::Round(Round::Mode), t);
    let fx = click(&mut a, Hit::Round(Round::Test), t + 10);
    assert!(fx.contains(&Effect::Test { volume: 60, nonstop: true }));
    assert_eq!(a.next_wake(t + 10), Some(t + 10 + TEST_BEEPS_MS));
}

#[test]
fn a_click_on_a_sounding_test_stops_it_and_the_wheel_moves_its_level() {
    let mut a = app();
    let t = open_expanded(&mut a) + 400;
    click(&mut a, Hit::Round(Round::Test), t);
    let fx = a.event(Event::Wheel(Hit::Level, 1.0), t + 100);
    assert!(fx.contains(&Effect::Level(70)));
    let fx = click(&mut a, Hit::Round(Round::Test), t + 200);
    assert!(fx.contains(&Effect::StopTest));
    assert!(!a.expanded(0, t + 200).sound.testing);
    let fx = a.event(Event::Wheel(Hit::Level, 1.0), t + 300);
    assert!(!fx.iter().any(|f| matches!(f, Effect::Level(_))));
}

#[test]
fn a_muted_sound_still_tests_the_level_and_a_level_of_zero_plays_nothing() {
    let mut a = app();
    let t = open_expanded(&mut a) + 400;
    click(&mut a, Hit::Round(Round::Mute), t);
    assert!(a.expanded(0, t).sound.off());
    let fx = click(&mut a, Hit::Round(Round::Test), t + 10);
    assert!(fx.contains(&Effect::Test { volume: 60, nonstop: false }));
    click(&mut a, Hit::Round(Round::Test), t + 20);
    for _ in 0..8 {
        a.event(Event::Wheel(Hit::Round(Round::Mute), -1.0), t + 30);
    }
    assert_eq!(a.state().vol[0], 0);
    let fx = click(&mut a, Hit::Round(Round::Test), t + 40);
    assert!(!fx.iter().any(|f| matches!(f, Effect::Test { .. })));
}

#[test]
fn a_non_stop_end_rings_the_alarm_once_and_one_click_clears_it() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let end = non_stop_main(&mut a, t + 400);
    point(&mut a, FAR, t + 500);
    a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
    let fx = a.event(Event::Tick, end);
    assert_eq!(count(&fx, |f| matches!(f, Effect::Alarm { .. })), 1);
    assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
    assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. })), "the alarm takes the chime's place");
    let fx = a.event(Event::Tick, end + 500);
    assert!(!fx.iter().any(|f| matches!(f, Effect::Alarm { .. })), "sent only when it changes");
    point(&mut a, IN_PREVIEW, end + 600);
    let fx = click(&mut a, Hit::Big, end + 700);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
}

#[test]
fn one_click_on_the_preview_hushes_both_ended_countdowns() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let end = non_stop_main(&mut a, t + 400);
    click(&mut a, Hit::Dot(1), t + 500);
    click(&mut a, Hit::Round(Round::Mode), t + 520);
    click(&mut a, Hit::Preset(2), t + 540);
    click(&mut a, Hit::Start, t + 560);
    point(&mut a, FAR, t + 600);
    a.event(Event::Tick, t + 600 + EXPANDED_HIDE_MS);
    let fx = a.event(Event::Tick, end + 100_000);
    assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
    assert_eq!(state_of(&a, Id::Second).kind, Kind::Finished);
    point(&mut a, IN_PREVIEW, end + 100_500);
    let fx = click(&mut a, Hit::Big, end + 100_600);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
    assert_eq!(core::alarm(a.state()), None);
}

#[test]
fn any_accepted_click_in_expanded_hushes_the_alarm() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let end = non_stop_main(&mut a, t + 400);
    let fx = a.event(Event::Tick, end);
    assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
    let fx = click(&mut a, Hit::Body, end + 100);
    assert!(!fx.contains(&Effect::Alarm { volume: None }), "a click inside the guard time is not accepted");
    let fx = click(&mut a, Hit::Body, end + CLICK_GUARD_MS);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
}

#[test]
fn the_alarm_follows_the_level_and_the_mode_while_it_rings() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let end = non_stop_main(&mut a, t + 400);
    a.event(Event::Tick, end);
    let fx = a.event(Event::Wheel(Hit::Round(Round::Mute), -1.0), end + 10);
    assert!(fx.contains(&Effect::Alarm { volume: Some(50) }));
    let fx = click(&mut a, Hit::Round(Round::Mode), end + CLICK_GUARD_MS);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
}

#[test]
fn an_alarm_that_starts_ends_a_test() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let end = non_stop_main(&mut a, t + 400);
    click(&mut a, Hit::Round(Round::Test), end - 500);
    let fx = a.event(Event::Tick, end);
    assert!(fx.contains(&Effect::StopTest));
    assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
    assert!(!a.expanded(0, end).sound.testing);
}

#[test]
fn after_a_boot_an_end_that_passed_rings_the_alarm_and_no_extra_chime() {
    let mut a = app();
    let t = open_expanded(&mut a);
    non_stop_main(&mut a, t + 400);
    let saved = a.saved(t + 410, WALL + 410);
    let mut b = App::new(saved, 10, WALL + 410 + 26 * 60_000);
    assert!(core::rings_nonstop(b.state(), Id::Main));
    let mut fx = b.event(Event::Screen { w: 1707.0, h: 960.0 }, 10);
    fx.extend(b.event(Event::Tick, 11));
    assert!(fx.contains(&Effect::Alarm { volume: Some(60) }));
    assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. })));
}

#[test]
fn an_exclusive_game_tells_the_sound_rules_before_the_panel() {
    let mut a = app();
    let fx = a.event(Event::Front { blocked: false, exclusive: true, covered: false }, 10);
    assert!(a.state().game);
    assert!(!fx.iter().any(|f| matches!(f, Effect::Alarm { .. })));
    a.event(Event::Front { blocked: false, exclusive: false, covered: false }, 20);
    assert!(!a.state().game);
}

#[test]
fn the_games_setting_is_saved_and_a_click_saves_the_mode() {
    let mut a = app();
    let t = open_expanded(&mut a);
    let fx = click(&mut a, Hit::Round(Round::Mode), t + 400);
    assert!(fx.contains(&Effect::Save));
    // the tick of the settings card
    let spot = Spot { at: (1500.0, 900.0), area: crate::geometry::Rect { x: 0.0, y: 0.0, w: 1707.0, h: 920.0 } };
    a.event(Event::TrayMenu(spot), t + 450);
    a.event(Event::MenuClick(MenuItem::Settings), t + 450);
    let fx = a.event(Event::SettingsClick(crate::view::SetHit::Games), t + 450);
    assert!(!a.state().games_once);
    assert!(fx.contains(&Effect::Save));
    let text = a.saved(t + 500, WALL + 500).to_text();
    assert!(text.contains("main_nonstop = true") && text.contains("second_nonstop = false") && text.contains("games_once = false"));
    let b = App::new(Saved::from_text(&text), 0, WALL);
    assert_eq!((b.state().nonstop, b.state().games_once), ([true, false], false));
    assert!(Saved::from_text("").games_once);
    assert!(Saved::from_text("games_once = maybe").games_once);
}

#[test]
fn caret_blinks_with_a_one_second_period() {
    let mut a = app();
    let t = open_expanded(&mut a);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 400);
    let caret = |a: &App, at: i64| match a.expanded(0, at).main {
        Main::Pick { edit: Some(e), .. } => e.caret,
        m => panic!("{m:?}"),
    };
    assert!(caret(&a, t + 400));
    assert!(caret(&a, t + 899));
    assert!(!caret(&a, t + 900));
    assert!(caret(&a, t + 1400));
}

#[test]
fn saved_text_round_trips() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 1, t + 400);
    click(&mut a, Hit::Dot(1), t + 800);
    click(&mut a, Hit::Start, t + 1200);
    click(&mut a, Hit::Pin, t + 1600);
    a.event(Event::Wheel(Hit::Round(Round::Mute), -1.0), t + 2000);
    let s = a.saved(t + 3000, WALL + 3000);
    assert_eq!(Saved::from_text(&s.to_text()), s);
    assert!(s.to_text().contains("main_kind = running"));
    let place = Saved { place: Place { edge: Edge::Left, anchor: Anchor::Center, offset: 0.0 }, ..Saved::default() };
    assert_eq!(Saved::from_text(&place.to_text()), place);
}

#[test]
fn broken_text_keeps_defaults_and_never_panics() {
    let junk = "edge = sideways\noffset = nan\nmain_armed = 99999999999999999999\nsecond_armed = -5\n\
                pinned = maybe\nmain_volume = 900\nunknown = 1\n= =\nmain_kind = flying\n\u{0}\u{1}\nmain_deadline = x\nsecond_ = 1\n_main = 2";
    let s = Saved::from_text(junk);
    let d = Saved::default();
    assert_eq!(s.place, d.place);
    assert!(!s.pinned);
    assert_eq!(s.armed, [DEF_MAIN_SECS, 0]);
    assert_eq!(s.vol, [100, VOLUME_DEF]);
    assert_eq!(s.cd[0].kind, Kind::Idle);
    let _ = App::new(s, 0, WALL);
    for text in ["", "\n\n", "main_kind = running", "main_kind = paused\nmain_left_ms = 0", "main_armed = 1e9"] {
        let _ = App::new(Saved::from_text(text), 5, WALL);
    }
    let a = Saved::from_text("main_armed = 99999999");
    assert_eq!(a.armed[0], MAX_SECS);
}

#[test]
fn a_deadline_that_passed_while_off_is_finished_and_waiting() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    let saved = a.saved(t + 400, WALL + 400);
    let off_for = 400_000;
    let mut b = App::new(saved, 10, WALL + 400 + off_for);
    let c = state_of(&b, Id::Main);
    assert_eq!(c.kind, Kind::Finished);
    assert!(!c.ack);
    assert_eq!(c.ended_at, 10 - (off_for - 300_000));
    assert_eq!(core::waiting_ids(b.state()), vec![Id::Main]);
    assert_eq!(b.next_wake(10), Some(10));
    let mut fx = b.event(Event::Screen { w: 1707.0, h: 960.0 }, 10);
    fx.extend(b.event(Event::Tick, 11));
    assert_eq!(b.vis(), Vis::Preview);
    assert!(fx.iter().any(|f| matches!(f, Effect::Chime { volume: 60 })));
}

#[test]
fn a_running_deadline_in_the_future_is_kept_to_the_second() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 2, t + 400);
    let saved = a.saved(t + 400, WALL + 400);
    let b = App::new(saved, 77, WALL + 400 + 60_000);
    assert_eq!(core::remaining(b.state().get(Id::Main), 77), 25 * 60 - 60);
}

#[test]
fn wake_times_while_hidden_are_the_ends_and_the_repeat_only() {
    let mut a = app();
    assert_eq!(a.next_wake(0), None);
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    click(&mut a, Hit::Dot(1), t + 800);
    start_preset(&mut a, 1, t + 1200);
    point(&mut a, FAR, t + 1300);
    a.event(Event::Tick, t + 1300 + EXPANDED_HIDE_MS);
    assert_eq!(a.vis(), Vis::Hidden);
    let now = t + 3000;
    // no second boundaries, no clock: only the earlier end
    assert_eq!(a.next_wake(now), Some(t + 400 + 300_000));
    let end = t + 400 + 300_000;
    a.event(Event::Tick, end);
    assert_eq!(a.vis(), Vis::Preview);
    assert!(a.next_wake(end).is_some());
}

#[test]
fn wake_times_while_visible_include_seconds_and_the_clock() {
    let mut a = app();
    point(&mut a, STRIP_AT, 0);
    a.event(Event::Tick, DWELL_MS);
    // Preview with nothing running: the clock changes by the minute
    assert_eq!(a.next_wake(DWELL_MS), Some(60_000 - WALL.rem_euclid(60_000)));
    let t = open_expanded(&mut a);
    // Expanded with a time set: the start button shows when it would ring
    assert_eq!(pick(&a, 0).0.as_deref(), Some("00:25"));
    assert_eq!(a.next_wake(t), Some(t + MINUTE - (WALL + t).rem_euclid(MINUTE)));
    click(&mut a, Hit::Start, t + 400);
    assert!(matches!(a.expanded(0, t + 400).main, Main::Ring { rings_at, .. } if rings_at == "00:25"));
    let started = t + 400;
    // the seconds of the running countdown
    assert_eq!(a.next_wake(started + 250), Some(started + 1000));
    assert_eq!(a.next_wake(started + 1000), Some(started + 2000));
}

#[test]
fn a_called_panel_waits_for_the_pointer() {
    let mut a = app();
    point(&mut a, FAR, 0);
    let fx = a.event(Event::Call, 100);
    assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
    a.event(Event::Tick, 3000);
    assert_eq!(a.vis(), Vis::Preview);
    assert_eq!(a.next_wake(3000), Some(100 + CALLED_HOLD_MS));
    a.event(Event::Tick, 100 + CALLED_HOLD_MS);
    assert_eq!(a.vis(), Vis::Preview);
    a.event(Event::Tick, 100 + CALLED_HOLD_MS + PREVIEW_HIDE_MS);
    assert_eq!(a.vis(), Vis::Hidden);
}

#[test]
fn toggle_shows_when_hidden_and_closes_when_visible() {
    let mut a = app();
    point(&mut a, FAR, 0);
    let fx = a.event(Event::Toggle, 100);
    assert!(fx.contains(&Effect::Show { card: Card::Preview, from_edge: true }));
    assert_eq!(a.vis(), Vis::Preview);
    let fx = a.event(Event::Toggle, 200);
    assert!(fx.contains(&Effect::Hide));
    assert_eq!(a.vis(), Vis::Hidden);
}

#[test]
fn toggle_opens_a_pinned_small_panel_and_closes_it_again() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Pin, t);
    point(&mut a, FAR, t + 10);
    a.event(Event::Toggle, t + 20);
    assert_eq!(a.vis(), Vis::Preview);
    a.event(Event::Toggle, t + 30);
    assert_eq!(a.vis(), Vis::Expanded);
    a.event(Event::Tick, t + 30 + EXPANDED_HIDE_MS);
    assert_eq!(a.vis(), Vis::Expanded, "it waits for the pointer");
    a.event(Event::Toggle, t + 3000);
    assert_eq!(a.vis(), Vis::Preview);
}

#[test]
fn toggle_opens_the_countdown_that_rang_and_stops_its_sound() {
    for nonstop in [false, true] {
        let (mut a, t) = opened();
        click(&mut a, Hit::Dot(1), t);
        if nonstop {
            click(&mut a, Hit::Round(Round::Mode), t + 10);
        }
        start_preset(&mut a, 0, t + 20);
        click(&mut a, Hit::Dot(0), t + 30);
        point(&mut a, FAR, t + 40);
        a.event(Event::Tick, t + 40 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Hidden);
        let end = t + 20 + 5 * MINUTE;
        a.event(Event::Tick, end);
        assert_eq!((a.vis(), a.alarm_sent.is_some()), (Vis::Preview, nonstop));
        a.event(Event::Toggle, end + 1000);
        assert_eq!((a.vis(), a.view, a.alarm_sent), (Vis::Expanded, Id::Second, None));
        assert_eq!(state_of(&a, Id::Second).kind, Kind::Finished);
        assert!(a.state().repeat.is_none(), "no repeats");
        a.event(Event::Toggle, end + 2000);
        assert_eq!(a.vis(), Vis::Hidden);
    }
}

#[test]
fn toggle_in_the_open_panel_goes_to_the_countdowns_that_rang_one_by_one() {
    let (mut a, t) = opened();
    start_preset(&mut a, 0, t);
    click(&mut a, Hit::Dot(1), t + 10);
    start_preset(&mut a, 0, t + 20);
    let end = t + 20 + 5 * MINUTE;
    a.event(Event::Tick, end);
    a.event(Event::Toggle, end + 10);
    assert_eq!((a.vis(), a.view), (Vis::Expanded, Id::Second));
    a.event(Event::Toggle, end + 20);
    assert_eq!((a.vis(), a.view), (Vis::Expanded, Id::Main));
    assert!(a.state().repeat.is_none());
    a.event(Event::Toggle, end + 30);
    assert_eq!(a.vis(), Vis::Hidden);
}

#[test]
fn drop_snaps_to_a_new_place_and_saves() {
    let mut a = app();
    let fx = a.event(Event::Dropped(Rect { x: 10.0, y: 400.0, w: PREVIEW_W, h: PREVIEW_H1 }), 5);
    assert!(fx.contains(&Effect::Save));
    assert_eq!(a.place().edge, Edge::Left);
    let s = geometry::strip(&a.place(), Screen { w: 1707.0, h: 960.0 });
    assert_eq!((s.x0, s.x1), (0.0, crate::consts::STRIP));
}

#[test]
fn preview_shows_the_clock_or_the_countdowns_most_urgent_first() {
    let mut a = app();
    let p = a.preview(14 * 3_600_000 + 32 * 60_000, 0, &ink);
    assert_eq!((p.big.as_str(), p.sub.is_none()), ("14:32", true));
    let t = open_expanded(&mut a);
    start_preset(&mut a, 2, t + 400);
    click(&mut a, Hit::Dot(1), t + 800);
    start_preset(&mut a, 0, t + 1200);
    let p = a.preview(0, t + 1200, &ink);
    assert_eq!(p.big, "5:00");
    assert_eq!(p.sub.map(|s| s.0), Some("25:00".to_string()));
    assert_eq!(a.rects().0.h, PREVIEW_H2);
}

#[test]
fn exclusive_full_screen_holds_the_panel_back_until_it_is_left() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    point(&mut a, FAR, t + 500);
    a.event(Event::Tick, t + 500 + EXPANDED_HIDE_MS);
    a.event(Event::Front { blocked: false, exclusive: true, covered: false }, t + 3000);
    let end = t + 400 + 300_000;
    let fx = a.event(Event::Tick, end);
    assert_eq!(a.vis(), Vis::Hidden);
    assert!(fx.iter().any(|f| matches!(f, Effect::Chime { .. })));
    a.event(Event::Front { blocked: false, exclusive: false, covered: false }, end + 5000);
    assert_eq!(a.vis(), Vis::Preview);
}

#[test]
fn a_locked_pc_rings_in_full_even_with_a_game_under_the_lock_screen() {
    let mut a = app();
    let t = open_expanded(&mut a);
    click(&mut a, Hit::Round(Round::Mode), t + 380);
    start_preset(&mut a, 0, t + 400);
    a.event(Event::Front { blocked: true, exclusive: true, covered: true }, t + 500);
    a.event(Event::Lock(true), t + 600);
    let end = t + 400 + 5 * MINUTE;
    let fx = a.event(Event::Tick, end);
    assert!(fx.iter().any(|f| matches!(f, Effect::Alarm { volume: Some(_) })), "{fx:?}");
    assert_eq!(a.vis(), Vis::Hidden, "no window over the game");
    let fx = a.event(Event::Lock(false), end + 1000);
    assert!(fx.contains(&Effect::Alarm { volume: None }), "the game is in front again");
}

#[test]
fn setting_the_clock_moves_the_saved_deadline_but_not_the_countdown() {
    let mut app = App::new(Saved::default(), 1000, WALL);
    app.core.cd[0] = Countdown { kind: Kind::Running, deadline: 61_000, ..Countdown::idle(60) };
    let hour = 3_600_000;
    let fx = app.event(Event::Clock { wall_ms: WALL + hour }, 1000);
    assert!(fx.contains(&Effect::Save));
    assert_eq!(app.state().cd[0].deadline, 61_000);
    assert_eq!(app.saved(1000, WALL + hour).cd[0].deadline_wall, WALL + hour + 60_000);
}

#[test]
fn a_clock_that_went_back_while_the_app_was_off_gives_no_more_time_than_was_set() {
    let mut a = app();
    let t = open_expanded(&mut a);
    start_preset(&mut a, 0, t + 400);
    let saved = a.saved(t + 400, WALL);
    let left = |wall| core::remaining_ms(&App::new(saved.clone(), 50, wall).state().cd[0], 50);
    assert_eq!(left(WALL + MINUTE), 4 * MINUTE);
    assert_eq!(left(WALL - HOUR), 5 * MINUTE);
}

// ---- 1: the level and the round buttons ----

#[test]
fn round_buttons_open_after_80_ms_of_rest_on_the_level() {
    let (mut a, t) = opened();
    assert!(a.rounds(t).is_none());
    point(&mut a, on_card(&app(), (LEVEL_X, LEVEL_Y)), t);
    assert_eq!(a.next_wake(t), Some(t + ROUND_OPEN_MS));
    a.event(Event::Tick, t + ROUND_OPEN_MS - 1);
    assert!(!rounds_open(&a));
    let fx = a.event(Event::Tick, t + ROUND_OPEN_MS);
    assert!(rounds_open(&a) && fx.contains(&Effect::Redraw));
    assert_eq!(a.arc(), Arc::layout(a.rects().1));
    assert_eq!(a.rounds(t + ROUND_OPEN_MS).map(|r| r.arc), Some(a.arc()));
}

#[test]
fn a_short_touch_of_the_level_opens_nothing() {
    let (mut a, t) = opened();
    point(&mut a, on_card(&app(), (LEVEL_X, LEVEL_Y)), t);
    point(&mut a, IN_EXPANDED, t + 50);
    let p = on_card(&a, (LEVEL_X, LEVEL_Y));
    point(&mut a, p, t + 60);
    a.event(Event::Tick, t + ROUND_OPEN_MS);
    assert!(!rounds_open(&a));
}

#[test]
fn round_buttons_do_not_open_while_a_button_is_held_or_something_is_dragged() {
    let (mut a, t) = opened();
    let p = on_card(&a, (LEVEL_X, LEVEL_Y));
    a.event(Event::Pointer { pos: Some(p), buttons: true }, t);
    a.event(Event::Tick, t + 500);
    assert!(!rounds_open(&a), "button held");
    point(&mut a, IN_EXPANDED, t + 600);
    a.event(Event::PanelDragged(true), t + 600);
    point(&mut a, p, t + 610);
    a.event(Event::Tick, t + 900);
    assert!(!rounds_open(&a), "panel dragged");
    a.event(Event::PanelDragged(false), t + 910);
    point(&mut a, IN_EXPANDED, t + 920);
    a.event(Event::Press(Hit::Reel(Col::Minutes, 0)), t + 930);
    a.event(Event::DragReel { col: Col::Minutes, dy: -ROW, done: false }, t + 940);
    point(&mut a, p, t + 950);
    a.event(Event::DragReel { col: Col::Minutes, dy: -ROW, done: false }, t + 951);
    assert!(!rounds_open(&a), "reel dragged");
}

#[test]
fn round_buttons_stay_in_their_zone_and_close_400_ms_after_the_pointer_left() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    let arc = a.arc();
    for at in arc.at {
        let p = on_card(&a, at);
        point(&mut a, p, t + 10);
        a.event(Event::Tick, t + 3000);
        assert!(rounds_open(&a), "{at:?}");
    }
    point(&mut a, IN_EXPANDED, t + 4000);
    assert_eq!(a.next_wake(t + 4000), Some(t + 4000 + ROUND_HIDE_MS));
    a.event(Event::Tick, t + 4000 + ROUND_HIDE_MS - 1);
    assert!(rounds_open(&a));
    a.event(Event::Tick, t + 4000 + ROUND_HIDE_MS);
    assert!(!rounds_open(&a));
    assert!(a.rounds(t + 4000 + ROUND_HIDE_MS + 10).is_some(), "still on their way");
    a.event(Event::Tick, t + 4000 + ROUND_HIDE_MS + ROUND_MOVE_MS);
    assert!(a.rounds(t + 4000 + ROUND_HIDE_MS + ROUND_MOVE_MS).is_none());
}

#[test]
fn coming_back_within_400_ms_keeps_the_round_buttons() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    point(&mut a, IN_EXPANDED, t + 100);
    let p = on_card(&a, a.arc().at[0]);
    point(&mut a, p, t + 400);
    a.event(Event::Tick, t + 2000);
    assert!(rounds_open(&a));
}

#[test]
fn round_buttons_close_at_once_with_another_timer_or_with_the_card() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    click(&mut a, Hit::Dot(1), t + 10);
    assert!(!rounds_open(&a));
    let (mut b, t) = opened();
    let t = open_rounds(&mut b, t);
    point(&mut b, FAR, t + 10);
    b.event(Event::Tick, t + 10 + EXPANDED_HIDE_MS);
    assert_eq!(b.vis(), Vis::Hidden);
    assert!(!rounds_open(&b) && b.rounds(t + 10 + EXPANDED_HIDE_MS).is_none() && !b.animating());
}

#[test]
fn the_level_grows_and_the_buttons_come_one_after_another_and_go_together() {
    let (mut a, t) = opened();
    point(&mut a, on_card(&app(), (LEVEL_X, LEVEL_Y)), t);
    let o = t + ROUND_OPEN_MS;
    a.event(Event::Tick, o);
    assert!(a.animating());
    assert_eq!((a.expanded(0, o).sound.grown, alpha(&a, o)), (0.0, [0.0; 3]));
    // the fade is linear, each one later than the one before
    let at = alpha(&a, o + 2 * ROUND_LATE_MS);
    assert!((at[0] - 0.5).abs() < 0.01 && (at[1] - 0.25).abs() < 0.01 && at[2] == 0.0, "{at:?}");
    // the ways are eased: ahead of the time
    let r = a.rounds(o + ROUND_MOVE_MS / 2).unwrap();
    assert!(r.out[0] > 0.6 && a.expanded(0, o + ROUND_MOVE_MS / 2).sound.grown > 0.6);
    assert_eq!(a.expanded(0, o + ROUND_MOVE_MS).sound.grown, 1.0);
    let end = o + 2 * ROUND_LATE_MS + ROUND_MOVE_MS;
    a.event(Event::Animate(16.0), end);
    assert_eq!(a.rounds(end).map(|r| (r.alpha, r.out)), Some(([1.0; 3], [1.0; 3])));
    assert!(!a.animating());
    point(&mut a, IN_EXPANDED, end + 10);
    let c = end + 10 + ROUND_HIDE_MS;
    a.event(Event::Tick, c);
    let at = alpha(&a, c + ROUND_FADE_MS / 2);
    assert!((at[0] - 0.5).abs() < 0.01 && at[0] == at[1] && at[1] == at[2], "{at:?}");
}

#[test]
fn a_reversal_of_the_round_buttons_goes_on_from_where_they_are() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    point(&mut a, IN_EXPANDED, t);
    let c = t + ROUND_HIDE_MS;
    a.event(Event::Tick, c);
    let back = c + ROUND_FADE_MS / 2;
    let p = on_card(&a, (LEVEL_X, LEVEL_Y));
    point(&mut a, p, back - ROUND_OPEN_MS);
    let before = a.rounds(back).unwrap();
    a.event(Event::Tick, back);
    let after = a.rounds(back).unwrap();
    assert!(rounds_open(&a));
    assert!((before.alpha[0] - after.alpha[0]).abs() < 0.001 && (before.out[0] - after.out[0]).abs() < 0.001);
    assert!(before.alpha[0] > 0.0);
}

// ---- 2: the zone of the round buttons belongs to the panel ----

#[test]
fn a_press_in_the_gap_between_the_round_buttons_does_not_close_the_panel() {
    for place in [Place::default(), Place { edge: Edge::Top, anchor: Anchor::Start, offset: 0.0 }] {
        let mut a = App::new(Saved { place, ..Saved::default() }, 0, WALL);
        a.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
        a.event(Event::Call, 0);
        a.event(Event::Click(Hit::Big), 500);
        assert_eq!(a.vis(), Vis::Expanded);
        let t = open_rounds(&mut a, 1000);
        let arc = a.arc();
        let gap = ((arc.at[0].0 + arc.at[1].0) / 2.0, (arc.at[0].1 + arc.at[1].1) / 2.0);
        assert!(arc.hit(gap.0, gap.1).is_none() && !(0.0..EXPANDED_W).contains(&gap.0), "{place:?}: {gap:?} is between, off the card");
        let gap = on_card(&a, gap);
        point(&mut a, gap, t + 10);
        a.event(Event::OutsidePress, t + 11);
        a.event(Event::Tick, t + 11 + EXPANDED_HIDE_MS);
        assert_eq!(a.vis(), Vis::Expanded, "{place:?}");
        // with the buttons gone the same point is outside the panel
        let p = on_card(&a, (EXPANDED_W / 2.0, 100.0));
        point(&mut a, p, t + 2000);
        a.event(Event::Tick, t + 2000 + ROUND_HIDE_MS);
        assert!(!rounds_open(&a));
        point(&mut a, gap, t + 3000);
        a.event(Event::OutsidePress, t + 3001);
        assert_ne!(a.vis(), Vis::Expanded, "{place:?}");
    }
}

// ---- 3: the volume ----

#[test]
fn the_wheel_on_the_level_or_a_round_button_changes_the_volume_up_is_louder() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    for hit in [Hit::Level, Hit::Round(Round::Mute), Hit::Round(Round::Mode), Hit::Round(Round::Test)] {
        let fx = wheel(&mut a, hit, 1.0, t);
        assert!(!fx.iter().any(|f| matches!(f, Effect::Chime { .. } | Effect::Test { .. } | Effect::Level(_))), "{hit:?}");
    }
    assert_eq!(percent(&a), 100);
    wheel(&mut a, Hit::Level, -1.0, t + 10);
    assert_eq!(percent(&a), 100 - VOLUME_STEP);
}

#[test]
fn small_steps_of_a_smooth_wheel_add_up_to_a_notch_of_volume() {
    let (mut a, t) = opened();
    for _ in 0..3 {
        wheel(&mut a, Hit::Level, -0.3, t);
    }
    assert_eq!(percent(&a), VOLUME_DEF);
    wheel(&mut a, Hit::Level, -0.3, t);
    assert_eq!(percent(&a), VOLUME_DEF - VOLUME_STEP);
    wheel(&mut a, Hit::Level, 0.6, t);
    wheel(&mut a, Hit::Level, -0.6, t);
    wheel(&mut a, Hit::Level, 0.6, t);
    assert_eq!(percent(&a), VOLUME_DEF - VOLUME_STEP, "a change of direction starts again");
}

#[test]
fn mute_mode_and_test_are_clicks_on_the_round_buttons() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Round(Round::Mute), t);
    let s = a.expanded(0, t).sound;
    assert!(s.muted && s.off());
    let fx = click(&mut a, Hit::Round(Round::Mode), t + 10);
    assert!(a.expanded(0, t).sound.nonstop && fx.contains(&Effect::Save));
    let fx = click(&mut a, Hit::Round(Round::Test), t + 20);
    assert!(fx.contains(&Effect::Test { volume: 60, nonstop: true }));
    assert!(a.expanded(0, t).sound.testing);
}

// ---- 4: the dots ----

#[test]
fn a_rest_of_60_ms_on_a_dot_switches_to_its_timer() {
    let (mut a, t) = opened();
    let p = on_card(&a, middle(layout::dot(1)));
    point(&mut a, p, t);
    hover(&mut a, Some(Hit::Dot(1)), t);
    assert_eq!(a.next_wake(t), Some(t + DOT_MS));
    a.event(Event::Tick, t + DOT_MS - 1);
    assert_eq!(a.expanded(0, t).shown, 0);
    a.event(Event::Tick, t + DOT_MS);
    assert_eq!(a.expanded(0, t).shown, 1);
}

#[test]
fn a_click_on_a_dot_switches_at_once() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Dot(1), t);
    assert_eq!(a.expanded(0, t).shown, 1);
    click(&mut a, Hit::Dot(0), t + 10);
    assert_eq!(a.expanded(0, t).shown, 0);
}

#[test]
fn a_dot_under_the_pointer_at_opening_does_not_switch_until_the_pointer_was_off_the_dots() {
    let mut a = app();
    a.event(Event::Call, 0);
    let dot = on_card(&a, middle(layout::dot(1)));
    point(&mut a, dot, 10);
    a.event(Event::Click(Hit::Big), 500);
    assert_eq!(a.vis(), Vis::Expanded);
    hover(&mut a, Some(Hit::Dot(1)), 510);
    a.event(Event::Tick, 1000);
    assert_eq!(a.expanded(0, 1000).shown, 0);
    point(&mut a, IN_EXPANDED, 1100);
    hover(&mut a, None, 1100);
    point(&mut a, dot, 1200);
    hover(&mut a, Some(Hit::Dot(1)), 1200);
    a.event(Event::Tick, 1200 + DOT_MS);
    assert_eq!(a.expanded(0, 1300).shown, 1);
}

#[test]
fn a_click_on_a_dot_works_even_under_the_pointer_at_opening() {
    let mut a = app();
    a.event(Event::Call, 0);
    point(&mut a, on_card(&app(), middle(layout::dot(1))), 10);
    a.event(Event::Click(Hit::Big), 500);
    click(&mut a, Hit::Dot(1), 900);
    assert_eq!(a.expanded(0, 900).shown, 1);
}

#[test]
fn a_dot_does_not_switch_while_a_button_is_held() {
    let (mut a, t) = opened();
    let p = on_card(&a, middle(layout::dot(1)));
    point(&mut a, p, t);
    hover(&mut a, Some(Hit::Dot(1)), t);
    a.event(Event::Pointer { pos: Some(p), buttons: true }, t + 10);
    a.event(Event::Tick, t + 500);
    assert_eq!(a.expanded(0, t).shown, 0);
}

#[test]
fn a_switch_commits_the_typing_closes_the_window_and_looks_at_the_timer() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 10);
    key(&mut a, Key::Digit(7), t + 20);
    let fx = click(&mut a, Hit::Dot(1), t + 30);
    assert!(fx.iter().any(|f| matches!(f, Effect::GiveKeyboard { .. })));
    assert_eq!((window(&a), presets(&a)[0]), (None, 7 * 60));
    click(&mut a, Hit::Start, t + 40);
    let end = t + 40 + 5 * MINUTE;
    a.event(Event::Tick, end);
    click(&mut a, Hit::Dot(0), end + CLICK_GUARD_MS);
    assert!(!core::waiting_ids(a.state()).is_empty());
    let p = on_card(&a, middle(layout::dot(1)));
    point(&mut a, p, end + 400);
    hover(&mut a, Some(Hit::Dot(1)), end + 400);
    a.event(Event::Tick, end + 400 + DOT_MS);
    assert!(core::waiting_ids(a.state()).is_empty());
}

#[test]
fn the_dots_tell_which_timer_is_shown_busy_or_finished() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    assert_eq!(a.expanded(0, t).dots, [Dot::Busy, Dot::Idle]);
    a.event(Event::Tick, t + 25 * MINUTE);
    assert_eq!(a.expanded(0, t).dots, [Dot::Finished, Dot::Idle]);
}

// ---- 5: presets ----

#[test]
fn presets_are_saved_in_one_line_and_read_back() {
    let saved = Saved { presets: [45, 300, 5400], ..Saved::default() };
    assert!(saved.to_text().contains("presets = 45,300,5400\n"));
    assert_eq!(Saved::from_text(&saved.to_text()), saved);
    assert_eq!(presets(&App::new(saved, 0, WALL)), [45, 300, 5400]);
    assert!(Saved::default().to_text().contains("presets = 300,900,1500\n"));
}

#[test]
fn a_broken_presets_line_gives_the_defaults() {
    for bad in ["", "1,2", "1,2,3,4", "0,900,1500", "300,900,86400", "a,900,1500", "300;900;1500", "-1,2,3"] {
        assert_eq!(Saved::from_text(&format!("presets = {bad}")).presets, PRESETS_DEF, "{bad}");
    }
    assert_eq!(Saved::from_text("presets = 1, 2, 86399").presets, [1, 2, MAX_SECS]);
}

#[test]
fn an_old_state_file_is_read_as_it_is() {
    let old = "edge = right\nanchor = start\noffset = 40\npinned = true\ngames_once = false\n\
               main_volume = 30\nmain_muted = true\nmain_nonstop = true\nmain_armed = 600\nmain_kind = paused\n\
               main_base = 600\nmain_total_ms = 600000\nmain_left_ms = 120000\nsecond_armed = 90\n";
    let s = Saved::from_text(old);
    assert_eq!(s.presets, PRESETS_DEF);
    assert_eq!((s.place.edge, s.place.offset, s.pinned, s.games_once), (Edge::Right, 40.0, true, false));
    assert_eq!((s.vol[0], s.muted[0], s.nonstop[0], s.armed), (30, true, true, [600, 90]));
    assert_eq!((s.cd[0].kind, s.cd[0].left_ms), (Kind::Paused, 120_000));
    let text = s.to_text();
    assert!(old.lines().all(|l| text.lines().any(|n| n == l)));
}

#[test]
fn a_click_on_a_preset_sets_the_time_and_only_start_runs_it() {
    let (mut a, t) = opened();
    let fx = click(&mut a, Hit::Preset(1), t);
    assert_eq!((state_of(&a, Id::Main).kind, armed(&a)), (Kind::Idle, 15 * 60));
    assert_eq!(a.picker.reels(), [0.0, 15.0, 0.0]);
    assert!(fx.contains(&Effect::Save));
    click(&mut a, Hit::Preset(0), t + 100);
    click(&mut a, Hit::Start, t + 200);
    let c = state_of(&a, Id::Main);
    assert_eq!((c.kind, c.total_ms), (Kind::Running, 300_000));
}

#[test]
fn a_preset_wins_over_typing() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Reel(Col::Minutes, 0), t);
    key(&mut a, Key::Digit(3), t + 100);
    let fx = click(&mut a, Hit::Preset(0), t + 200);
    assert!(fx.iter().any(|f| matches!(f, Effect::GiveKeyboard { .. })));
    assert_eq!((state_of(&a, Id::Main).kind, armed(&a)), (Kind::Idle, 300));
}

#[test]
fn preset_faces_show_one_unit_or_the_whole_time() {
    let faces = |secs: [i64; 3]| {
        let a = App::new(Saved { presets: secs, ..Saved::default() }, 0, WALL);
        pick(&a, 0).1
    };
    assert_eq!(faces(PRESETS_DEF), Faces::Unit(Col::Minutes, [5, 15, 25]));
    assert_eq!(faces([3600, 7200, 10800]), Faces::Unit(Col::Hours, [1, 2, 3]));
    assert_eq!(faces([5, 30, 45]), Faces::Unit(Col::Seconds, [5, 30, 45]));
    assert_eq!(faces([45, 300, 5400]), Faces::Full([45, 300, 5400]));
}

// ---- 6: the window of a preset ----

#[test]
fn a_right_click_on_a_preset_opens_its_window_and_the_same_one_closes_it() {
    let (mut a, t) = opened();
    assert!(pop(&a).is_none());
    right(&mut a, Hit::Preset(1), t);
    assert_eq!(window(&a), Some(1));
    assert_eq!(pick(&a, 0).3, [0.0, 15.0, 0.0]);
    assert_eq!(armed(&a), 25 * 60, "opening sets nothing");
    right(&mut a, Hit::Preset(2), t + 10);
    assert_eq!(window(&a), Some(2));
    right(&mut a, Hit::Preset(2), t + 20);
    assert_eq!(window(&a), None);
    assert_eq!(a.picker.reels(), [0.0, 25.0, 0.0]);
}

#[test]
fn a_right_click_inside_the_window_does_nothing_and_outside_closes_it() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    for hit in [Hit::Pop, Hit::PopReset, Hit::Reel(Col::Minutes, 1)] {
        right(&mut a, hit, t + 10);
        assert_eq!(window(&a), Some(0), "{hit:?}");
    }
    assert_eq!(presets(&a), PRESETS_DEF);
    right(&mut a, Hit::Body, t + 20);
    assert_eq!(window(&a), None);
}

#[test]
fn the_window_does_not_open_for_a_started_timer() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    right(&mut a, Hit::Preset(0), t + 10);
    assert_eq!(window(&a), None);
}

#[test]
fn a_right_click_does_not_hush() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Round(Round::Mode), t);
    click(&mut a, Hit::Start, t + 10);
    let end = t + 10 + 25 * MINUTE;
    a.event(Event::Tick, end);
    assert!(core::alarm(a.state()).is_some());
    let fx = right(&mut a, Hit::Body, end + CLICK_GUARD_MS);
    assert!(!fx.contains(&Effect::Alarm { volume: None }) && core::alarm(a.state()).is_some());
}

#[test]
fn the_reels_of_the_window_set_the_preset_by_wheel_drag_click_and_typing() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    wheel(&mut a, Hit::Reel(Col::Minutes, 0), -1.0, t + 10);
    assert_eq!(presets(&a)[0], 6 * 60);
    a.event(Event::Press(Hit::Reel(Col::Minutes, 0)), t + 20);
    a.event(Event::DragReel { col: Col::Minutes, dy: -2.0 * ROW, done: false }, t + 30);
    a.event(Event::DragReel { col: Col::Minutes, dy: -2.0 * ROW, done: true }, t + 40);
    assert_eq!(presets(&a)[0], 8 * 60);
    click(&mut a, Hit::Reel(Col::Seconds, 1), t + 200);
    assert_eq!(presets(&a)[0], 8 * 60 + 1);
    click(&mut a, Hit::Reel(Col::Hours, 0), t + 300);
    let fx = key(&mut a, Key::Digit(2), t + 310);
    key(&mut a, Key::Digit(0), t + 320);
    assert_eq!(presets(&a)[0], 20 * 3600 + 8 * 60 + 1);
    assert!(!fx.contains(&Effect::Save) || armed(&a) == 25 * 60);
    assert_eq!((window(&a), armed(&a)), (Some(0), 25 * 60), "the set time was not this preset");
}

#[test]
fn the_preset_that_was_the_set_time_takes_it_along() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(2), t);
    let fx = wheel(&mut a, Hit::Reel(Col::Minutes, 0), -1.0, t + 10);
    assert_eq!((presets(&a)[2], armed(&a)), (26 * 60, 26 * 60));
    assert!(fx.contains(&Effect::Save));
}

#[test]
fn pop_reset_turns_the_reels_the_short_way_and_leaves_the_window_open() {
    let mut a = App::new(Saved { presets: [55 * 60, 900, 1500], ..Saved::default() }, 0, WALL);
    a.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
    let t = open_expanded(&mut a) + 400;
    right(&mut a, Hit::Preset(0), t);
    assert_eq!(pop(&a).map(|p| p.is_default), Some(false));
    click(&mut a, Hit::PopReset, t + 10);
    assert_eq!((window(&a), presets(&a)[0]), (Some(0), 300));
    assert_eq!(pop(&a).map(|p| p.is_default), Some(true));
    assert!(a.animating());
    frames(&mut a, t + 20);
    assert_eq!(a.picker.reels()[1], 65.0, "up through 60, not down through 30");
}

#[test]
fn a_click_elsewhere_closes_the_window_and_does_its_own_work() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    wheel(&mut a, Hit::Reel(Col::Minutes, 0), -1.0, t + 5);
    click(&mut a, Hit::Preset(1), t + 10);
    assert_eq!((window(&a), armed(&a), presets(&a)[0]), (None, 900, 6 * 60));
    right(&mut a, Hit::Preset(0), t + 20);
    click(&mut a, Hit::Pin, t + 30);
    assert_eq!((window(&a), a.state().pinned), (None, true));
    right(&mut a, Hit::Preset(0), t + 40);
    click(&mut a, Hit::Start, t + 50);
    assert_eq!((window(&a), state_of(&a, Id::Main).total_ms), (None, 900_000));
}

#[test]
fn a_click_on_the_window_itself_does_nothing() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    let before = a.saved(t, WALL);
    click(&mut a, Hit::Pop, t + 10);
    assert_eq!((window(&a), a.saved(t, WALL)), (Some(0), before));
}

#[test]
fn a_preset_left_at_zero_takes_back_its_time_and_zero_is_never_saved() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(2), t);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 10);
    key(&mut a, Key::Digit(0), t + 20);
    key(&mut a, Key::Digit(0), t + 30);
    assert_eq!((pick(&a, 0).1, armed(&a)), (Faces::Unit(Col::Minutes, [5, 15, 0]), 0));
    assert_eq!(presets(&a), PRESETS_DEF);
    assert!(Saved::from_text(&a.saved(t + 40, WALL).to_text()).presets == PRESETS_DEF);
    right(&mut a, Hit::Preset(2), t + 50);
    assert_eq!((presets(&a), armed(&a)), (PRESETS_DEF, 25 * 60));
}

#[test]
fn leaving_the_panel_and_hiding_close_the_window_and_keep_the_value() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    wheel(&mut a, Hit::Reel(Col::Minutes, 0), -1.0, t + 10);
    point(&mut a, FAR, t + 20);
    a.event(Event::Tick, t + 20 + EXPANDED_HIDE_MS);
    assert_eq!((a.vis(), window(&a), presets(&a)[0]), (Vis::Hidden, None, 6 * 60));
    assert!(!a.animating());
    let (mut b, t) = opened();
    right(&mut b, Hit::Preset(0), t);
    b.event(Event::Toggle, t + 10);
    assert_eq!(window(&b), None);
}

#[test]
fn dragging_the_panel_leaves_the_window_open() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    a.event(Event::PanelDragged(true), t + 10);
    a.event(Event::PanelDragged(false), t + 20);
    a.event(Event::Dropped(Rect { x: 10.0, y: 400.0, w: PREVIEW_W, h: PREVIEW_H1 }), t + 30);
    assert_eq!(window(&a), Some(0));
}

#[test]
fn the_window_comes_and_goes_in_140_ms() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(1), t);
    assert_eq!(pop(&a).map(|p| p.shown), Some(0.0));
    assert!(a.animating());
    a.event(Event::Animate(16.0), t + 70);
    assert!(pop(&a).is_some_and(|p| p.shown > 0.6 && p.shown < 1.0));
    frames(&mut a, t + 140);
    assert_eq!((pop(&a).map(|p| p.shown), a.animating()), (Some(1.0), false));
    right(&mut a, Hit::Preset(1), t + 200);
    a.event(Event::Animate(16.0), t + 270);
    assert!(pop(&a).is_some_and(|p| p.preset == 1 && p.shown > 0.0 && p.shown < 0.4));
    a.event(Event::Animate(16.0), t + 340);
    assert!(pop(&a).is_none());
}

// ---- 7: a started timer ----

#[test]
fn toggle_pauses_and_resumes_and_stop_resets() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    click(&mut a, Hit::Toggle, t + 5000);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Paused);
    let p = a.preview(0, t + 9000, &|_, tone| Ink { rgb: if tone == InkTone::Paused { GREY } else { WHITE }, halo: false, on_light: false });
    assert_eq!(p.big_ink.rgb, GREY);
    click(&mut a, Hit::Toggle, t + 9400);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
    click(&mut a, Hit::Stop, t + 9500);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
}

#[test]
fn done_dismisses_and_next_repeats_initial_duration() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    let end = t + 25 * MINUTE;
    a.event(Event::Tick, end);
    match a.expanded(0, end).main {
        Main::Ring { next, kind, .. } => assert_eq!((next, kind), (Some(25 * 60), RingKind::Finished)),
        m => panic!("{m:?}"),
    }
    click(&mut a, Hit::Next, end + CLICK_GUARD_MS);
    assert_eq!((state_of(&a, Id::Main).kind, state_of(&a, Id::Main).total_ms), (Kind::Running, 25 * MINUTE));
    a.event(Event::Tick, end + CLICK_GUARD_MS + 25 * MINUTE);
    click(&mut a, Hit::Done, end + 2 * CLICK_GUARD_MS + 25 * MINUTE);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);

    // The second timer (default 5 min) also repeats its own initial duration.
    let t2 = end + 3 * CLICK_GUARD_MS + 25 * MINUTE;
    click(&mut a, Hit::Dot(1), t2);
    click(&mut a, Hit::Start, t2 + 10);
    let end2 = t2 + 10 + 5 * MINUTE;
    a.event(Event::Tick, end2);
    match a.expanded(0, end2).main {
        Main::Ring { next, kind, .. } => assert_eq!((next, kind), (Some(5 * 60), RingKind::Finished)),
        m => panic!("{m:?}"),
    }
    click(&mut a, Hit::Next, end2 + CLICK_GUARD_MS);
    assert_eq!((state_of(&a, Id::Second).kind, state_of(&a, Id::Second).total_ms), (Kind::Running, 5 * MINUTE));
}

#[test]
fn a_click_on_the_ring_does_nothing_but_hush() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Round(Round::Mode), t);
    click(&mut a, Hit::Start, t + 10);
    click(&mut a, Hit::Ring(None), t + 100);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Running);
    let end = t + 10 + 25 * MINUTE;
    a.event(Event::Tick, end);
    let fx = click(&mut a, Hit::Ring(Some(Col::Minutes)), end + CLICK_GUARD_MS);
    assert!(fx.contains(&Effect::Alarm { volume: None }));
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Finished);
}

#[test]
fn the_wheel_on_the_ring_turns_the_part_under_the_pointer_down_is_more() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    click(&mut a, Hit::Toggle, t);
    let left = |a: &App| state_of(a, Id::Main).left_ms / 1000;
    let start = 25 * 60;
    wheel(&mut a, Hit::Ring(Some(Col::Hours)), -1.0, t);
    assert_eq!(left(&a), start + TURN_SECS[0]);
    wheel(&mut a, Hit::Ring(Some(Col::Minutes)), -1.0, t);
    assert_eq!(left(&a), start + TURN_SECS[0] + 60);
    wheel(&mut a, Hit::Ring(Some(Col::Seconds)), 1.0, t);
    assert_eq!(left(&a), start + TURN_SECS[0] + 55);
    wheel(&mut a, Hit::Ring(None), 1.0, t);
    assert_eq!(left(&a), start + TURN_SECS[0] - 5, "no part = minutes");
}

#[test]
fn small_steps_on_the_ring_add_up_and_another_part_or_direction_starts_anew() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    click(&mut a, Hit::Toggle, t);
    let left = |a: &App| state_of(a, Id::Main).left_ms / 1000;
    wheel(&mut a, Hit::Ring(Some(Col::Minutes)), -0.6, t);
    wheel(&mut a, Hit::Ring(Some(Col::Seconds)), -0.6, t);
    wheel(&mut a, Hit::Ring(Some(Col::Seconds)), 0.6, t);
    assert_eq!(left(&a), 25 * 60);
    wheel(&mut a, Hit::Ring(Some(Col::Seconds)), 0.6, t);
    assert_eq!(left(&a), 25 * 60 - 5);
}

#[test]
fn turned_digits_come_in_for_140_ms_only_when_the_time_changed() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    click(&mut a, Hit::Toggle, t);
    let turned = |a: &App, at: i64| match a.expanded(0, at).main {
        Main::Ring { turned, .. } => turned,
        m => panic!("{m:?}"),
    };
    wheel(&mut a, Hit::Ring(Some(Col::Minutes)), -1.0, t);
    assert_eq!(turned(&a, t).map(|v| (v.col, v.dir, v.t)), Some((Col::Minutes, 1, 0.0)));
    assert!(a.animating());
    assert!(turned(&a, t + 70).is_some_and(|v| v.t > 0.6 && v.t < 1.0));
    a.event(Event::Animate(16.0), t + 140);
    assert_eq!((turned(&a, t + 140), a.animating()), (None, false));
    // the least time left cannot be turned down
    for i in 0..40 {
        wheel(&mut a, Hit::Ring(Some(Col::Minutes)), 1.0, t + 200 + i);
    }
    let low = state_of(&a, Id::Main);
    wheel(&mut a, Hit::Ring(Some(Col::Minutes)), 1.0, t + 1000);
    assert_eq!(state_of(&a, Id::Main), low);
    assert_eq!(turned(&a, t + 1000), None);
}

#[test]
fn the_wheel_on_the_ring_waits_out_the_guard_after_the_end() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    let end = t + 25 * MINUTE;
    a.event(Event::Tick, end);
    let ended = state_of(&a, Id::Main);
    wheel(&mut a, Hit::Ring(None), -1.0, end + CLICK_GUARD_MS - 1);
    assert_eq!(state_of(&a, Id::Main), ended);
    wheel(&mut a, Hit::Ring(None), -1.0, end + CLICK_GUARD_MS);
    assert_ne!(state_of(&a, Id::Main), ended);
}

// ---- 8: total and ring time ----

#[test]
fn the_total_is_told_in_words() {
    assert_eq!(total_words(25 * 60), "25 m");
    assert_eq!(total_words(3600 + 9 * 60), "1 h 9 m");
    assert_eq!(total_words(3605), "1 h 5 s");
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    assert!(matches!(a.expanded(0, t).main, Main::Ring { total, .. } if total == "25 m"));
}

#[test]
fn the_start_button_tells_when_it_would_ring_and_a_number_being_typed_counts() {
    let (mut a, t) = opened();
    assert_eq!(pick(&a, 9 * HOUR).0.as_deref(), Some("09:25"));
    click(&mut a, Hit::Reel(Col::Minutes, 0), t);
    key(&mut a, Key::Digit(7), t + 10);
    assert_eq!((pick(&a, 9 * HOUR).0.as_deref(), armed(&a)), (Some("09:07"), 25 * 60));
    key(&mut a, Key::Backspace, t + 20);
    assert_eq!(pick(&a, 9 * HOUR).0.as_deref(), Some("09:25"));
    key(&mut a, Key::Digit(0), t + 30);
    assert_eq!(pick(&a, 9 * HOUR).0, None);
}

#[test]
fn with_the_window_open_the_start_time_is_that_of_the_set_time() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    assert_eq!(pick(&a, 9 * HOUR).0.as_deref(), Some("09:25"));
}

#[test]
fn zero_does_not_start_and_has_no_ring_time() {
    let (mut a, t) = opened();
    for _ in 0..25 {
        click(&mut a, Hit::Reel(Col::Minutes, -1), t);
    }
    assert_eq!(armed(&a), 0);
    click(&mut a, Hit::Start, t + 100);
    assert_eq!(state_of(&a, Id::Main).kind, Kind::Idle);
    assert_eq!(pick(&a, 0).0, None);
}

#[test]
fn the_ring_tells_when_it_rings_and_when_it_rang() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    let rings = |a: &App, local: i64, at: i64| match a.expanded(local, at).main {
        Main::Ring { rings_at, .. } => rings_at,
        m => panic!("{m:?}"),
    };
    assert_eq!(rings(&a, 9 * HOUR, t), "09:25");
    let end = t + 25 * MINUTE;
    a.event(Event::Tick, end);
    assert_eq!(rings(&a, 9 * HOUR + 10 * MINUTE, end + 10 * MINUTE), "09:00");
}

// ---- 9: clock times ----

#[test]
fn clock_times_in_both_formats_at_five_past_midnight_and_noon() {
    let (night, noon) = (5 * MINUTE, 12 * HOUR + 5 * MINUTE);
    assert_eq!((clock(night, false, true), clock(noon, false, true)), ("00:05".into(), "12:05".into()));
    assert_eq!((clock(night, true, true), clock(noon, true, true)), ("12:05 AM".into(), "12:05 PM".into()));
    assert_eq!((clock(night, true, false), clock(noon, true, false)), ("12:05".into(), "12:05".into()));
    assert_eq!(clock(21 * HOUR + 5 * MINUTE, true, true), "9:05 PM");
}

#[test]
fn the_system_format_reaches_the_small_view_and_expanded() {
    let mut a = app();
    let nine = 21 * HOUR + 5 * MINUTE;
    assert_eq!(a.preview(nine, 0, &ink).big, "21:05");
    let fx = a.event(Event::TimeFormat { h12: true }, 0);
    assert!(a.vis() == Vis::Hidden && !fx.contains(&Effect::Save));
    assert_eq!(a.preview(nine, 0, &ink).big, "9:05");
    let t = open_expanded(&mut a) + 400;
    let before = |time: i64| pick(&a, time - 25 * MINUTE).0;
    assert_eq!(before(5 * MINUTE).as_deref(), Some("12:05 AM"));
    assert_eq!(before(12 * HOUR + 5 * MINUTE).as_deref(), Some("12:05 PM"));
    a.event(Event::TimeFormat { h12: false }, t);
    assert_eq!(pick(&a, 5 * MINUTE - 25 * MINUTE).0.as_deref(), Some("00:05"));
}

// ---- 10: tips ----

#[test]
fn a_tip_comes_after_400_ms_on_the_same_button() {
    let (mut a, t) = opened();
    hover(&mut a, Some(Hit::Pin), t);
    assert_eq!(a.next_wake(t), Some(t + HOVER_MS));
    a.event(Event::Tick, t + HOVER_MS);
    assert_eq!(a.next_wake(t + HOVER_MS), Some(t + TIP_DELAY_MS));
    a.event(Event::Tick, t + TIP_DELAY_MS - 1);
    assert_eq!(a.tip(), None);
    let fx = a.event(Event::Tick, t + TIP_DELAY_MS);
    assert_eq!(a.tip(), Some(Hit::Pin));
    assert!(fx.contains(&Effect::Redraw));
}

#[test]
fn the_next_tip_comes_at_once_within_300_ms() {
    let (mut a, t) = opened();
    hover(&mut a, Some(Hit::Preset(0)), t);
    a.event(Event::Tick, t + TIP_DELAY_MS);
    hover(&mut a, Some(Hit::Preset(1)), t + 500);
    assert_eq!(a.tip(), Some(Hit::Preset(1)));
    hover(&mut a, None, t + 600);
    assert_eq!(a.tip(), None);
    hover(&mut a, Some(Hit::Preset(2)), t + 600 + TIP_WARM_MS);
    assert_eq!(a.tip(), None);
}

#[test]
fn a_press_a_wheel_step_leaving_and_a_drag_hide_the_tip_until_another_button() {
    let dismiss: [Event; 5] = [
        Event::Press(Hit::Pin),
        Event::Wheel(Hit::Pin, 0.1),
        Event::PanelDragged(true),
        Event::Pointer { pos: Some(IN_EXPANDED), buttons: true },
        Event::Hover(None),
    ];
    for event in dismiss {
        let (mut a, t) = opened();
        hover(&mut a, Some(Hit::Pin), t);
        a.event(Event::Tick, t + TIP_DELAY_MS);
        a.event(event, t + 500);
        assert_eq!(a.tip(), None, "{event:?}");
        if event != Event::Hover(None) {
            hover(&mut a, Some(Hit::Pin), t + 600);
            a.event(Event::Tick, t + 2000);
            assert_eq!(a.tip(), None, "{event:?}");
            hover(&mut a, Some(Hit::Preset(0)), t + 2100);
            a.event(Event::Tick, t + 2100 + TIP_DELAY_MS);
            assert_eq!(a.tip(), Some(Hit::Preset(0)), "{event:?}");
        }
    }
}

#[test]
fn a_tip_goes_when_the_button_under_a_still_pointer_changes_its_words() {
    let (mut a, t) = opened();
    hover(&mut a, Some(Hit::Pin), t);
    a.event(Event::Tick, t + TIP_DELAY_MS);
    // as a change that no press of this pointer made
    let mut fx = Vec::new();
    a.dispatch(Msg::Pin(true), t + 500, &mut fx);
    a.settle(t + 500, &mut fx);
    assert_eq!(a.tip(), None);
    a.event(Event::Tick, t + 2000);
    assert_eq!(a.tip(), None);
}

#[test]
fn a_tip_goes_when_its_button_goes() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    hover(&mut a, Some(Hit::Toggle), t + 10);
    let end = t + 25 * MINUTE;
    a.event(Event::Tick, end - 1000);
    assert_eq!(a.tip(), Some(Hit::Toggle));
    a.event(Event::Tick, end);
    assert_eq!(a.tip(), None);
}

#[test]
fn a_button_without_words_has_no_tip() {
    let (mut a, t) = opened();
    for (i, hit) in [Hit::Start, Hit::Body, Hit::Dot(0), Hit::Round(Round::Mute)].into_iter().enumerate() {
        let at = t + 1000 * i as i64;
        hover(&mut a, Some(hit), at);
        a.event(Event::Tick, at + 500);
        assert_eq!(a.tip(), None, "{hit:?}");
    }
    right(&mut a, Hit::Preset(0), t + 5000);
    hover(&mut a, Some(Hit::Preset(1)), t + 5010);
    a.event(Event::Tick, t + 5010 + TIP_DELAY_MS);
    assert_eq!(a.tip(), None, "presets have none while the window is open");
}

#[test]
fn a_round_button_that_is_out_has_a_tip() {
    let (mut a, t) = opened();
    let t = open_rounds(&mut a, t);
    let p = on_card(&a, a.arc().at[0]);
    point(&mut a, p, t);
    hover(&mut a, Some(Hit::Round(Round::Mute)), t);
    assert_eq!(a.rounds(t).and_then(|r| r.hover), Some(Round::Mute));
    a.event(Event::Tick, t + TIP_DELAY_MS);
    assert_eq!(a.tip(), Some(Hit::Round(Round::Mute)));
}

// ---- 11: the keyboard and the window ----

#[test]
fn only_typing_in_the_window_takes_the_keyboard() {
    let (mut a, t) = opened();
    let fx = right(&mut a, Hit::Preset(0), t);
    assert!(!fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)));
    let fx = click(&mut a, Hit::Reel(Col::Minutes, 0), t + 10);
    assert!(fx.contains(&Effect::TakeKeyboard(KeyboardFor::Panel)));
}

#[test]
fn escape_first_ends_the_typing_and_then_closes_nothing_without_the_keyboard() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(2), t);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 10);
    key(&mut a, Key::Digit(7), t + 20);
    let fx = key(&mut a, Key::Escape, t + 30);
    assert!(fx.contains(&Effect::GiveKeyboard { return_focus: true }));
    assert_eq!((window(&a), presets(&a)[2], armed(&a)), (Some(2), 25 * 60, 25 * 60));
}

#[test]
fn escape_and_enter_work_in_the_window_only_while_typing() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    key(&mut a, Key::Escape, t + 10);
    key(&mut a, Key::Enter, t + 20);
    assert_eq!((window(&a), state_of(&a, Id::Main).kind), (Some(0), Kind::Idle));
}

#[test]
fn enter_in_the_window_closes_it_and_starts_nothing() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    click(&mut a, Hit::Reel(Col::Minutes, 0), t + 10);
    key(&mut a, Key::Digit(7), t + 20);
    let fx = key(&mut a, Key::Enter, t + 30);
    assert!(fx.iter().any(|f| matches!(f, Effect::GiveKeyboard { .. })));
    assert_eq!((window(&a), presets(&a)[0], state_of(&a, Id::Main).kind), (None, 7 * 60, Kind::Idle));
}

// ---- at rest ----

#[test]
fn no_wake_ups_when_the_open_panel_stands_still() {
    let (mut a, t) = opened();
    for i in 0..2 {
        click(&mut a, Hit::Reel(Col::Minutes, -1), t + i);
    }
    let settle = t + 1000;
    frames(&mut a, settle);
    // the start button shows a clock time: the next minute, and nothing else
    let minute = settle + MINUTE - (WALL + settle + 23 * MINUTE).rem_euclid(MINUTE);
    assert_eq!((a.next_wake(settle), a.animating()), (Some(minute), false));
    for _ in 0..30 {
        click(&mut a, Hit::Reel(Col::Minutes, -1), settle);
        if armed(&a) == 0 {
            break;
        }
    }
    frames(&mut a, settle);
    assert_eq!((a.next_wake(settle), a.animating()), (None, false), "no time set: no clock either");
}

#[test]
fn an_open_window_at_rest_asks_for_no_wake_up_of_its_own() {
    let (mut a, t) = opened();
    right(&mut a, Hit::Preset(0), t);
    let settle = t + 1000;
    frames(&mut a, settle);
    let minute = settle + MINUTE - (WALL + settle + 25 * MINUTE).rem_euclid(MINUTE);
    assert_eq!((a.next_wake(settle), a.animating()), (Some(minute), false));
}

#[test]
fn a_paused_timer_at_rest_wakes_only_for_its_clock_time() {
    let (mut a, t) = opened();
    click(&mut a, Hit::Start, t);
    click(&mut a, Hit::Toggle, t);
    let settle = t + 1000;
    a.event(Event::Tick, settle);
    let minute = settle + MINUTE - (WALL + settle + 25 * MINUTE).rem_euclid(MINUTE);
    assert_eq!(a.next_wake(settle), Some(minute));
}

/// A look with every kind of choice; the mixture is not what is worn.
fn mixed_look() -> Look {
    let wear = |choice, hue, strength| Wear { choice, hue, strength };
    let worn = [
        wear(Choice::Own, 210, 60),
        wear(Choice::Windows, 0, 0),
        wear(Choice::Ready(4), 359, 100),
        wear(Choice::Same, 12, 34),
        wear(Choice::Own, 1, 2),
        wear(Choice::Ready(2), 3, 4),
        wear(Choice::Same, 5, 6),
    ];
    let mut mix = worn;
    mix[0] = wear(Choice::Ready(1), 7, 8);
    Look { glass: 20, groups: worn, mix: Some(mix) }
}

fn read_look(text: &str) -> Look {
    Saved::from_text(text).look
}

#[test]
fn the_look_round_trips() {
    let s = Saved { look: mixed_look(), ..Saved::default() };
    let text = s.to_text();
    assert_eq!(Saved::from_text(&text), s);
    for line in ["look_glass = 20", "look_panel = own", "look_panel_own = 210,60", "look_time = windows", "look_running = ready:4", "look_presets = same", "look_mix_panel = ready:1", "look_mix_panel_own = 7,8"] {
        assert!(text.lines().any(|l| l == line), "{line}");
    }
    // without a mixture none of its lines are written
    assert!(!Saved::default().to_text().contains("look_mix_"));
}

#[test]
fn a_file_without_the_look_gives_the_first_colours() {
    let old = "edge = left\npinned = true\nmain_volume = 30\n";
    let s = Saved::from_text(old);
    assert_eq!((s.look, s.pinned, s.vol[0]), (Look::default(), true, 30));
    assert!(s.look.groups.iter().all(|w| w.choice == Choice::Ready(0)) && s.look.glass == 0 && s.look.mix.is_none());
}

#[test]
fn a_broken_value_of_the_look_resets_that_line_alone() {
    let good = Saved { look: mixed_look(), ..Saved::default() }.to_text();
    let fresh = Look::default();
    // a later line of the same key wins, so each broken one is added at the end
    for bad in ["41", "-1", "x", "", "2.5", "999"] {
        let l = read_look(&format!("{good}look_glass = {bad}"));
        assert_eq!((l.glass, l.groups), (0, mixed_look().groups), "{bad}");
    }
    for bad in ["ready:5", "ready:", "ready:-1", "ready", "Own", "purple", ""] {
        let l = read_look(&format!("{good}look_time = {bad}"));
        assert_eq!(l.groups[1], Wear { choice: fresh.groups[1].choice, ..mixed_look().groups[1] }, "{bad}");
        assert_eq!((l.glass, l.groups[0]), (20, mixed_look().groups[0]), "{bad}");
    }
    // the card and the time have nothing to follow
    for (i, name) in [(0, "panel"), (1, "time")] {
        assert_eq!(read_look(&format!("{good}look_{name} = same")).groups[i].choice, fresh.groups[i].choice);
    }
    for bad in ["360,50", "10,101", "-1,5", "10", "10,20,30", "a,b", ""] {
        let w = read_look(&format!("{good}look_presets_own = {bad}")).groups[3];
        assert_eq!(w, Wear { choice: Choice::Same, hue: fresh.groups[3].hue, strength: fresh.groups[3].strength }, "{bad}");
    }
    let l = read_look(&format!("{good}look_unknown = own\nlook_unknown_own = 1,1\nlook_ = 3\nlook_mix_unknown = own"));
    assert_eq!(l, mixed_look());
}

#[test]
fn a_broken_or_pure_mixture_is_no_mixture() {
    let worn = mixed_look();
    let good = Saved { look: worn, ..Saved::default() }.to_text();
    for bad in ["look_mix_labels = nothing", "look_mix_panel = same", "look_mix_hover_own = 400,1"] {
        let l = read_look(&format!("{good}{bad}"));
        assert_eq!((l.mix, l.groups, l.glass), (None, worn.groups, worn.glass), "{bad}");
    }
    let short: String = good.lines().filter(|l| !l.starts_with("look_mix_hover_own")).map(|l| format!("{l}\n")).collect();
    assert_eq!(read_look(&short).mix, None);
    let pure = Look { mix: Some(Look::default().groups), ..worn };
    assert_eq!(read_look(&Saved { look: pure, ..Saved::default() }.to_text()).mix, None);
}
