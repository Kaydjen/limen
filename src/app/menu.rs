//! Our own menu: what is in it, where it stands and what takes it away.

use super::*;

pub use crate::view::MenuItem;

/// Where a menu was asked for: a point and the free part of its monitor (without a taskbar that is out),
/// both in logical px of that monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: (f32, f32),
    pub area: Rect,
}

/// The open menu. Its items are fixed when it opens.
pub(super) struct Open {
    items: Vec<MenuItem>,
    rect: Rect,
    hover: Option<MenuItem>,
}

/// The menu with `rows` items: upwards from the point, kept off the sides and the top.
pub fn menu_rect(spot: Spot, rows: usize) -> Rect {
    let h = 2.0 * MENU_PAD + MENU_ROW * rows as f32;
    let (x, y) = spot.at;
    let x = x.min(spot.area.right() - EDGE_GAP - MENU_W).max(spot.area.x + MENU_MARGIN);
    let y = (y - h).max(spot.area.y + MENU_MARGIN);
    Rect { x, y, w: MENU_W, h }
}

impl App {
    /// The menu, while it is open.
    pub fn menu(&self) -> Option<view::Menu> {
        let m = self.menu.as_ref()?;
        let row = |i: usize| Rect {
            x: m.rect.x + MENU_PAD,
            y: m.rect.y + MENU_PAD + MENU_ROW * i as f32,
            w: MENU_W - 2.0 * MENU_PAD,
            h: MENU_ROW,
        };
        let rows = m.items.iter().enumerate().map(|(i, item)| (*item, row(i))).collect();
        Some(view::Menu { rect: m.rect, rows, pinned: self.core.pinned, hover: m.hover })
    }

    pub(super) fn open_menu(&mut self, spot: Spot, now: i64) {
        self.cancel_recording();
        let show = (self.sm.vis == Vis::Hidden).then_some(MenuItem::Show);
        let items: Vec<MenuItem> = show.into_iter().chain([MenuItem::Pin, MenuItem::Settings, MenuItem::Quit]).collect();
        let rect = menu_rect(spot, items.len());
        self.menu = Some(Open { items, rect, hover: None });
        self.tip.dismiss(now);
        self.dirty = true;
    }

    pub(super) fn close_menu(&mut self) -> bool {
        let was = self.menu.take().is_some();
        self.dirty |= was;
        was
    }

    /// The right button went down, on something of ours or on the tray icon. A press that closes the menu
    /// opens none; the menu may also have gone a moment before, when this very press took its focus.
    pub(super) fn right_press(&mut self, now: i64) {
        self.cancel_recording();
        let just_lost = self.menu_lost_at.take().is_some_and(|t| now - t < MENU_REOPEN_MS);
        self.press_closed_menu = self.close_menu() || just_lost;
    }

    pub(super) fn hover_menu(&mut self, item: Option<MenuItem>) {
        if let Some(m) = self.menu.as_mut() {
            let item = item.filter(|i| m.items.contains(i));
            self.dirty |= m.hover != item;
            m.hover = item;
        }
    }

    pub(super) fn click_menu(&mut self, item: MenuItem, now: i64, fx: &mut Vec<Effect>) {
        if !self.menu.as_ref().is_some_and(|m| m.items.contains(&item)) {
            return;
        }
        self.close_menu();
        match item {
            MenuItem::Show => self.panel(now, fx, |sm, c, now| sm.call(c, now)),
            MenuItem::Pin => self.dispatch(Msg::Pin(!self.core.pinned), now, fx),
            MenuItem::Settings if self.settings.is_some() => self.close_settings(fx),
            MenuItem::Settings => self.open_settings(now, fx),
            MenuItem::Quit => {
                self.close_settings(fx);
                self.panel(now, fx, |sm, c, now| sm.hide(c, now));
                fx.push(Effect::Quit);
            }
        }
    }
}
