//! The menu of our own.

use tiny_skia::Pixmap;

use super::Renderer;
use super::icons::{self, Icon};
use super::shapes::{Rect, fill_rrect};
use super::text::Weight;
use crate::view::{Menu, MenuItem};

pub(super) const MENU_RADIUS: f32 = 18.0;
const EM: f32 = 13.0;
const SIGN: f32 = 15.0;
/// Inside a row: the room at both ends and between the sign and the word.
const PAD: f32 = 10.0;
const GAP: f32 = 10.0;
const DOT: f32 = 8.0;

impl Renderer {
    /// `pm` is the menu, `v.rect` large. It is never see-through.
    pub fn draw_menu(&mut self, v: &Menu, scale: f32, pm: &mut Pixmap) {
        self.fonts.scale = scale;
        let p = self.palette;
        pm.fill(tiny_skia::Color::TRANSPARENT);
        fill_rrect(pm, Rect::new(0.0, 0.0, v.rect.w, v.rect.h), MENU_RADIUS, p.ground, 1.0, scale);
        for &(item, at) in &v.rows {
            let r = Rect::new(at.x - v.rect.x, at.y - v.rect.y, at.w, at.h);
            let (icon, word) = match item {
                MenuItem::Show => (Icon::Show, "Show"),
                MenuItem::Pin => (Icon::Pin, "Pin"),
                MenuItem::Settings => (Icon::Tune, "Settings"),
                MenuItem::Quit => (Icon::Power, "Quit"),
            };
            let (mut ink, mut sign) = (p.steps[if item == MenuItem::Quit { 4 } else { 2 }], p.steps[4]);
            if v.hover == Some(item) {
                (ink, sign) = (p.ui_hover, p.ui_hover);
            }
            // a sign starts on a whole unit, as the signs of the settings card do
            icons::draw(pm, icon, (r.x + PAD, (r.cy() - SIGN / 2.0).round()), SIGN, false, sign, 1.0, scale);
            let w = self.width(Weight::Regular, word, EM, scale);
            self.text(pm, Weight::Regular, word, EM, (r.x + PAD + SIGN + GAP + w / 2.0, r.cy()), ink, 1.0, scale);
            if item == MenuItem::Pin && v.pinned {
                let dot = Rect::new(r.x + r.w - PAD - DOT, r.cy() - DOT / 2.0, DOT, DOT);
                fill_rrect(pm, dot, DOT / 2.0, p.steps[1], 1.0, scale);
            }
        }
    }
}
