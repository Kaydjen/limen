//! The windows of the panel: their pictures, positions and the motion between poses.

use tiny_skia::Pixmap;

use super::anim::{Pose, Tween};
use super::scale::scale_into;
use crate::app::Card;
use crate::consts::*;
use crate::geometry::{self, Edge, Rect, Screen};
use crate::platform::windows::{Layer, Monitor, WinId, system};
use crate::ui::{self, PREVIEW_MARGIN, Renderer, SHADOW_MARGIN};
use crate::view;

/// Where a monitor is and how big its logical pixel is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    pub origin: (i32, i32),
    pub size: (i32, i32),
    pub scale: f32,
}

impl Geo {
    pub fn of(m: &Monitor) -> Geo {
        Geo { origin: (m.rect.left, m.rect.top), size: (m.rect.width(), m.rect.height()), scale: m.scale }
    }

    pub fn screen(&self) -> Screen {
        Screen { w: self.size.0 as f32 / self.scale, h: self.size.1 as f32 / self.scale }
    }

    /// Device px of a length in logical px.
    pub fn len(&self, l: f32) -> i32 {
        (l * self.scale).round() as i32
    }

    /// Screen px of a point of the monitor, rounded once.
    pub fn px(&self, x: f32, y: f32) -> (i32, i32) {
        (self.origin.0 + self.len(x), self.origin.1 + self.len(y))
    }

    pub fn point_to_logical(&self, p: (i32, i32)) -> (f32, f32) {
        ((p.0 - self.origin.0) as f32 / self.scale, (p.1 - self.origin.1) as f32 / self.scale)
    }

    pub fn contains(&self, p: (i32, i32)) -> bool {
        (self.origin.0..self.origin.0 + self.size.0).contains(&p.0) && (self.origin.1..self.origin.1 + self.size.1).contains(&p.1)
    }
}

/// A picture that is on the screen: its pixels, its size and where the card is in it (device px).
pub struct OnScreen<'a> {
    pub pic: &'a [u8],
    pub size: (i32, i32),
    pub inset: (i32, i32),
}

/// At rest, but invisible.
const GONE: Pose = Pose { alpha: 0.0, ..Pose::REST };
/// A card that gives way to the other one: smaller and invisible.
const SHRUNK: Pose = Pose { scale: GROW_FROM, alpha: 0.0, ..Pose::REST };

/// A card behind its edge, as it is before it comes out and after it went back.
fn slid(edge: Edge, scale: f32) -> Pose {
    let (dx, dy) = geometry::slide_offset(edge);
    Pose { dx: dx * scale, dy: dy * scale, scale: 1.0, alpha: 0.0 }
}

/// One window with its picture and its motion.
struct Slot {
    layer: Option<Layer>,
    click_through: bool,
    /// Premultiplied RGBA at the final size; empty once a window that never scales has it.
    pic: Vec<u8>,
    /// There is a picture, here or in the window's buffer.
    has_pic: bool,
    size: (i32, i32),
    /// Screen px of the picture's top left corner at rest.
    rest: (i32, i32),
    tween: Tween,
    on: bool,
    /// The picture changed since the buffer was filled.
    fresh: bool,
    /// Scale of the picture in the buffer (bits).
    put_scale: u32,
    /// The last frame of the tween is on the screen.
    settled: bool,
}

impl Slot {
    fn new(click_through: bool) -> Slot {
        Slot {
            layer: None,
            click_through,
            pic: Vec::new(),
            has_pic: false,
            size: (0, 0),
            rest: (0, 0),
            tween: Tween::new(GONE, GONE, 0, 0, 0),
            on: false,
            fresh: false,
            put_scale: 0,
            settled: true,
        }
    }

    fn set_picture(&mut self, pic: Vec<u8>, size: (i32, i32)) {
        self.pic = pic;
        self.has_pic = true;
        self.size = size;
        self.fresh = true;
        self.settled = false;
    }

    /// Moves the resting place. With `keep` the card stays where it is on the screen and
    /// glides to the new place with the next motion.
    fn set_rest(&mut self, pos: (i32, i32), keep: bool, now: i64) {
        if self.rest == pos {
            return;
        }
        if keep && self.on {
            let p = self.tween.at(now);
            let p = Pose { dx: p.dx + (self.rest.0 - pos.0) as f32, dy: p.dy + (self.rest.1 - pos.1) as f32, ..p };
            self.tween = Tween::new(p, p, now, 0, 0);
        }
        self.rest = pos;
        self.settled = false;
    }

    fn go(&mut self, from: Pose, to: Pose, now: i64, move_ms: i64, fade_ms: i64) {
        self.tween = Tween::new(from, to, now, move_ms, fade_ms);
        self.settled = false;
    }

    /// Comes to rest; from where it is when it is on the screen, else from `initial`.
    fn bring_in(&mut self, initial: Pose, now: i64) {
        let from = if self.on { self.tween.at(now) } else { initial };
        self.go(from, Pose::REST, now, SLIDE_MS, FADE_MS);
    }

    /// Goes to `to` if it is on the screen at all.
    fn send_out(&mut self, to: Pose, fade_ms: i64, now: i64) {
        if self.on {
            self.tween = self.tween.redirect(to, now, SLIDE_MS, fade_ms);
            self.settled = false;
        }
    }

    fn present(&mut self, now: i64, scratch: &mut Vec<u8>) {
        if !self.has_pic {
            return;
        }
        if !self.on && self.tween.target().alpha <= 0.0 && self.tween.done(now) {
            self.settled = true;
            return;
        }
        if self.layer.is_none() {
            self.layer = Layer::new(self.click_through);
        }
        let Some(layer) = self.layer.as_mut() else { return };
        let pose = self.tween.at(now);
        let alpha = (pose.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let scale = if (pose.scale - 1.0).abs() < 0.002 { 1.0 } else { pose.scale };
        if self.fresh || self.put_scale != scale.to_bits() {
            let (w, h) = self.size;
            let ok = if scale == 1.0 {
                layer.put(&self.pic, w, h)
            } else {
                scale_into(&self.pic, w as usize, h as usize, scale, scratch);
                layer.put(scratch, w, h)
            };
            if !ok {
                return;
            }
            (self.fresh, self.put_scale) = (false, scale.to_bits());
            if self.click_through {
                self.pic = Vec::new();
            }
        }
        layer.place(self.rest.0 + pose.dx.round() as i32, self.rest.1 + pose.dy.round() as i32, alpha);
        if !self.on {
            layer.show();
            self.on = true;
        }
        self.settled = self.tween.done(now);
        if self.settled && self.tween.target().alpha <= 0.0 {
            self.hide();
        }
    }

    fn hide(&mut self) {
        if let Some(l) = self.layer.as_ref().filter(|_| self.on) {
            l.hide();
        }
        self.on = false;
    }

    /// Gives the memory back; the window stays.
    fn free(&mut self) {
        self.hide();
        if let Some(l) = self.layer.as_mut() {
            l.free();
        }
        self.forget();
        self.fresh = false;
    }

    /// The picture has to be drawn again.
    fn forget(&mut self) {
        self.pic = Vec::new();
        self.has_pic = false;
    }

    fn destroy(&mut self) {
        self.free();
        self.layer = None;
        self.tween = Tween::new(GONE, GONE, 0, 0, 0);
        self.settled = true;
    }

    fn id(&self) -> Option<WinId> {
        self.layer.as_ref().map(Layer::id)
    }

    fn raise(&self) {
        if let Some(l) = self.layer.as_ref().filter(|_| self.on) {
            l.raise();
        }
    }
}

struct Drag {
    card: Card,
    from: (i32, i32),
    base: Pose,
}

pub struct Cards {
    geo: Geo,
    edge: Edge,
    renderer: Option<Renderer>,
    preview: Slot,
    expanded: Slot,
    shadow: Slot,
    tip: Slot,
    scratch: Vec<u8>,
    /// Alpha of the halo picture and what it was drawn for.
    halo_mask: Option<(view::Preview, (i32, i32), Vec<u8>)>,
    seen_preview: Option<view::Preview>,
    seen_expanded: Option<view::Expanded>,
    /// The Preview card's place in its picture, device px.
    preview_inset: (i32, i32),
    rects: (Rect, Rect),
    current: Option<Card>,
    drag: Option<Drag>,
}

fn load_renderer() -> Option<Renderer> {
    let pair = |bold: &str, regular: &str| Some((system::read_font(bold)?, system::read_font(regular)?));
    let (semibold, regular) = pair("seguisb.ttf", "segoeui.ttf").or_else(|| pair("arialbd.ttf", "arial.ttf"))?;
    Renderer::new(semibold, regular).ok()
}

fn mask_view(v: &view::Preview) -> view::Preview {
    let eights = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect();
    let ink = view::Ink { halo: true, ..v.big_ink };
    view::Preview { big: eights(&v.big), big_ink: ink, sub: v.sub.as_ref().map(|(s, _)| (eights(s), ink)) }
}

impl Cards {
    pub fn new(geo: Geo) -> Cards {
        let none = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        Cards {
            geo,
            edge: Edge::Bottom,
            renderer: None,
            preview: Slot::new(false),
            expanded: Slot::new(false),
            shadow: Slot::new(true),
            tip: Slot::new(true),
            scratch: Vec::new(),
            halo_mask: None,
            seen_preview: None,
            seen_expanded: None,
            preview_inset: (0, 0),
            rects: (none, none),
            current: None,
            drag: None,
        }
    }

    pub fn geo(&self) -> Geo {
        self.geo
    }

    /// Another monitor or scale: every picture is drawn again; what is on the screen stays until then.
    pub fn set_geo(&mut self, geo: Geo) {
        self.geo = geo;
        self.seen_preview = None;
        self.seen_expanded = None;
        self.halo_mask = None;
        for s in [&mut self.preview, &mut self.expanded, &mut self.shadow] {
            s.forget();
        }
    }

    pub fn set_edge(&mut self, edge: Edge) {
        self.edge = edge;
    }

    pub fn preview_id(&self) -> Option<WinId> {
        self.preview.id()
    }

    pub fn expanded_id(&self) -> Option<WinId> {
        self.expanded.id()
    }

    pub fn expanded_layer(&self) -> Option<&Layer> {
        self.expanded.layer.as_ref()
    }

    /// Anything of the panel is on the screen or moving.
    pub fn visible(&self) -> bool {
        self.preview.on || self.expanded.on
    }

    pub fn animating(&self) -> bool {
        [&self.preview, &self.expanded, &self.shadow].iter().any(|s| !s.settled)
    }

    /// The card that is on the screen or on its way there.
    pub fn current(&self) -> Option<Card> {
        self.current
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Where a point of the Preview picture (client px) is on the card, in logical px.
    pub fn preview_local(&self, p: (i32, i32)) -> (f32, f32) {
        ((p.0 - self.preview_inset.0) as f32 / self.geo.scale, (p.1 - self.preview_inset.1) as f32 / self.geo.scale)
    }

    pub fn expanded_local(&self, p: (i32, i32)) -> (f32, f32) {
        (p.0 as f32 / self.geo.scale, p.1 as f32 / self.geo.scale)
    }

    /// Screen px of the Expanded picture's top left corner at rest.
    pub fn expanded_origin(&self) -> (i32, i32) {
        self.expanded.rest
    }

    // ---- pictures ----

    fn render(&mut self, size: (i32, i32), draw: impl FnOnce(&mut Renderer, &mut Pixmap)) -> Option<Vec<u8>> {
        if self.renderer.is_none() {
            self.renderer = load_renderer();
        }
        let mut pm = Pixmap::new(size.0.max(1) as u32, size.1.max(1) as u32)?;
        draw(self.renderer.as_mut()?, &mut pm);
        Some(pm.take())
    }

    /// Draws Preview if its data or size changed and puts the card at `rect` (logical px).
    /// True when the picture was drawn again.
    pub fn update_preview(&mut self, v: &view::Preview, rect: Rect, keep: bool, now: i64) -> bool {
        let (g, m) = (self.geo, PREVIEW_MARGIN);
        let size = (g.len(rect.w + 2.0 * m), g.len(rect.h + 2.0 * m));
        let pos = g.px(rect.x - m, rect.y - m);
        let card = g.px(rect.x, rect.y);
        self.preview_inset = (card.0 - pos.0, card.1 - pos.1);
        let mut drawn = false;
        let stale = !self.preview.has_pic || self.preview.size != size || self.seen_preview.as_ref() != Some(v);
        if let Some(pic) = stale.then(|| self.render(size, |r, pm| r.draw_preview(v, g.scale, pm))).flatten() {
            self.preview.set_picture(pic, size);
            self.seen_preview = Some(v.clone());
            drawn = true;
        }
        self.preview.set_rest(pos, keep, now);
        self.rects.0 = rect;
        drawn
    }

    pub fn update_expanded(&mut self, v: &view::Expanded, rect: Rect, keep: bool, now: i64) {
        let g = self.geo;
        let size = (g.len(EXPANDED_W), g.len(EXPANDED_H));
        let stale = !self.expanded.has_pic || self.expanded.size != size || self.seen_expanded.as_ref() != Some(v);
        if let Some(pic) = stale.then(|| self.render(size, |r, pm| r.draw_expanded(v, g.scale, pm))).flatten() {
            self.expanded.set_picture(pic, size);
            self.seen_expanded = Some(v.clone());
        }
        self.update_shadow(rect, keep, now);
        self.expanded.set_rest(g.px(rect.x, rect.y), keep, now);
        self.rects.1 = rect;
    }

    fn update_shadow(&mut self, rect: Rect, keep: bool, now: i64) {
        let g = self.geo;
        if !self.shadow.has_pic {
            let pm = ui::shadow(g.scale);
            let size = (pm.width() as i32, pm.height() as i32);
            self.shadow.set_picture(pm.take(), size);
        }
        self.shadow.set_rest(g.px(rect.x - SHADOW_MARGIN, rect.y - SHADOW_MARGIN), keep, now);
    }

    /// The Preview picture as it is on the screen now (premultiplied RGBA), its size and the
    /// card's place in it, if it is there and still.
    pub fn preview_on_screen(&self) -> Option<OnScreen<'_>> {
        let s = &self.preview;
        let seen = s.on && s.settled && !s.pic.is_empty() && s.tween.target() == Pose::REST;
        seen.then_some(OnScreen { pic: &s.pic, size: s.size, inset: self.preview_inset })
    }

    pub fn expanded_view(&self) -> Option<&view::Expanded> {
        self.seen_expanded.as_ref()
    }

    pub fn preview_view(&self) -> Option<&view::Preview> {
        self.seen_preview.as_ref()
    }

    /// Alpha of the Preview picture with a halo behind every line: what is hidden from the reading.
    /// Every digit counts as an 8, so a running countdown does not need a new one each second.
    pub fn halo_mask(&mut self) -> Option<&[u8]> {
        let v = mask_view(self.seen_preview.as_ref()?);
        let (g, size) = (self.geo, self.preview.size);
        if !self.halo_mask.as_ref().is_some_and(|(of, s, _)| *of == v && *s == size) {
            let pic = self.render(size, |r, pm| r.draw_preview(&v, g.scale, pm))?;
            let alpha = pic.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            self.halo_mask = Some((v, size, alpha));
        }
        self.halo_mask.as_ref().map(|(_, _, a)| a.as_slice())
    }

    // ---- motion ----

    /// Brings `card` in and the other one out; the pictures are drawn already.
    pub fn show(&mut self, card: Card, from_edge: bool, now: i64) {
        self.current = Some(card);
        let slide = slid(self.edge, self.geo.scale);
        let came = if from_edge { slide } else { SHRUNK };
        match card {
            Card::Preview => {
                self.preview.bring_in(came, now);
                self.expanded.send_out(SHRUNK, FADE_MS, now);
                self.shadow.send_out(GONE, FADE_MS, now);
            }
            Card::Expanded => {
                self.expanded.bring_in(came, now);
                self.shadow.bring_in(if from_edge { slide } else { GONE }, now);
                self.preview.send_out(GONE, PREVIEW_FADE_OUT_MS, now);
            }
        }
    }

    pub fn hide(&mut self, now: i64) {
        self.current = None;
        let slide = slid(self.edge, self.geo.scale);
        self.preview.send_out(slide, PREVIEW_FADE_OUT_MS, now);
        self.expanded.send_out(slide, FADE_MS, now);
        self.shadow.send_out(slide, FADE_MS, now);
    }

    /// Presents what moved or changed. True while a motion goes on.
    pub fn tick(&mut self, now: i64) -> bool {
        for s in [&mut self.shadow, &mut self.preview, &mut self.expanded] {
            if !s.settled {
                s.present(now, &mut self.scratch);
            }
        }
        self.animating()
    }

    /// Frees the pictures of the windows that are gone, and the fonts when nothing of the panel is left.
    pub fn release_idle(&mut self) {
        if self.animating() {
            return;
        }
        self.scratch = Vec::new();
        for s in [&mut self.preview, &mut self.expanded, &mut self.shadow, &mut self.tip] {
            if s.has_pic && !s.on {
                s.free();
            }
        }
        if !self.preview.has_pic {
            self.seen_preview = None;
            self.halo_mask = None;
        }
        if !self.expanded.has_pic {
            self.seen_expanded = None;
        }
        if !self.visible() && !self.shadow.on && !self.tip.on {
            self.renderer = None;
        }
    }

    /// Everything gone: windows, pictures, fonts.
    pub fn destroy(&mut self) {
        for s in [&mut self.preview, &mut self.expanded, &mut self.shadow, &mut self.tip] {
            s.destroy();
        }
        self.renderer = None;
        self.scratch = Vec::new();
        self.halo_mask = None;
        self.seen_preview = None;
        self.seen_expanded = None;
        self.current = None;
        self.drag = None;
    }

    /// Asserts topmost again, the shadow under its card.
    pub fn raise(&self) {
        for s in [&self.shadow, &self.preview, &self.expanded, &self.tip] {
            s.raise();
        }
    }

    // ---- dragging the panel ----

    pub fn begin_drag(&mut self, card: Card, from: (i32, i32), now: i64) {
        let slot = if card == Card::Preview { &self.preview } else { &self.expanded };
        let base = slot.tween.at(now);
        self.drag = Some(Drag { card, from, base });
    }

    /// Takes or gives back the mouse for the window of `card`.
    pub fn capture(&self, card: Card, on: bool) {
        let slot = if card == Card::Preview { &self.preview } else { &self.expanded };
        if let Some(l) = slot.layer.as_ref() {
            l.capture(on);
        }
    }

    pub fn drag_to(&mut self, to: (i32, i32), now: i64) {
        let Some(d) = self.drag.as_ref() else { return };
        let pose = Pose { dx: d.base.dx + (to.0 - d.from.0) as f32, dy: d.base.dy + (to.1 - d.from.1) as f32, ..d.base };
        let card = d.card;
        let follow = |slot: &mut Slot, p: Pose| {
            slot.tween = Tween::new(p, p, now, 0, 0);
            slot.settled = false;
        };
        if card == Card::Preview {
            follow(&mut self.preview, pose);
        } else {
            follow(&mut self.expanded, pose);
            follow(&mut self.shadow, Pose { scale: 1.0, ..pose });
        }
        self.tick(now);
    }

    /// Ends the drag; the card's rectangle where it was let go, in logical px of the monitor.
    pub fn end_drag(&mut self) -> Option<Rect> {
        let d = self.drag.take()?;
        let (slot, rect) = if d.card == Card::Preview { (&self.preview, self.rects.0) } else { (&self.expanded, self.rects.1) };
        let (p, s) = (slot.tween.target(), self.geo.scale);
        Some(Rect { x: rect.x + p.dx / s, y: rect.y + p.dy / s, ..rect })
    }

    // ---- the hint ----

    /// Shows `text` with its bottom edge at `above` (screen px), inside `bounds` (left, top, right).
    pub fn show_tip(&mut self, text: &str, above: (i32, i32), bounds: (i32, i32, i32), now: i64) {
        if self.renderer.is_none() {
            self.renderer = load_renderer();
        }
        let scale = self.geo.scale;
        let Some(r) = self.renderer.as_mut() else { return };
        let pm = r.tooltip(text, scale);
        let size = (pm.width() as i32, pm.height() as i32);
        let x = (above.0 - size.0 / 2).clamp(bounds.0, (bounds.2 - size.0).max(bounds.0));
        self.tip.set_picture(pm.take(), size);
        self.tip.rest = (x, (above.1 - size.1).max(bounds.1));
        self.tip.go(Pose::REST, Pose::REST, now, 0, 0);
        self.tip.present(now, &mut self.scratch);
    }

    pub fn hide_tip(&mut self) {
        if self.tip.on || self.tip.has_pic {
            self.tip.free();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo() -> Geo {
        Geo { origin: (-3840, 100), size: (3840, 2160), scale: 2.25 }
    }

    #[test]
    fn positions_are_rounded_once_from_the_monitor_origin() {
        let g = geo();
        assert_eq!(g.px(0.0, 0.0), (-3840, 100));
        assert_eq!(g.px(1.0, 1.0), (-3838, 102));
        assert_eq!(g.px(10.2, 0.0).0, -3840 + 23);
        assert_eq!(g.point_to_logical((-3840 + 225, 100 + 450)), (100.0, 200.0));
        assert_eq!(g.screen(), Screen { w: 3840.0 / 2.25, h: 960.0 });
        assert!(g.contains((-1, 2259)) && !g.contains((0, 100)));
    }

    #[test]
    fn the_mask_is_the_same_for_every_second_and_ink() {
        let ink = |rgb, halo| view::Ink { rgb, halo };
        let v = |big: &str, i| view::Preview { big: big.into(), big_ink: i, sub: None };
        let a = mask_view(&v("4:59", ink([255; 3], false)));
        let b = mask_view(&v("4:17", ink([255; 3], true)));
        assert_eq!(a, b);
        assert_eq!((a.big.as_str(), a.big_ink.halo), ("8:88", true));
    }

    #[test]
    fn a_card_hides_toward_its_edge() {
        assert_eq!(slid(Edge::Bottom, 2.0), Pose { dx: 0.0, dy: 140.0, scale: 1.0, alpha: 0.0 });
        assert_eq!(slid(Edge::Left, 1.0).dx, -SLIDE);
    }

    fn visible_slot() -> Slot {
        let mut s = Slot::new(false);
        s.on = true;
        s.rest = (100, 100);
        s.tween = Tween::new(Pose::REST, Pose::REST, 0, 0, 0);
        s
    }

    #[test]
    fn moving_the_rest_with_keep_leaves_the_card_where_it_is() {
        let mut s = visible_slot();
        s.set_rest((160, 90), true, 0);
        let p = s.tween.at(0);
        assert_eq!((p.dx, p.dy), (-60.0, 10.0));
        assert_eq!(s.rest, (160, 90));
    }

    #[test]
    fn moving_the_rest_without_keep_just_moves_it() {
        let mut s = visible_slot();
        s.set_rest((160, 90), false, 0);
        assert_eq!(s.tween.at(0), Pose::REST);
        assert!(!s.settled);
    }

    #[test]
    fn bringing_in_continues_from_where_the_card_is() {
        let mut s = visible_slot();
        s.go(Pose::REST, GONE, 0, SLIDE_MS, FADE_MS);
        let mid = s.tween.at(60);
        s.bring_in(GONE, 60);
        assert_eq!(s.tween.at(60), mid);
        assert_eq!(s.tween.at(60 + SLIDE_MS), Pose::REST);
    }

    #[test]
    fn a_card_that_is_not_on_the_screen_starts_from_the_given_pose() {
        let mut s = Slot::new(false);
        s.bring_in(SHRUNK, 10);
        assert_eq!(s.tween.at(10), SHRUNK);
    }

    #[test]
    fn a_dragged_card_reports_where_it_was_let_go() {
        let mut c = Cards::new(geo());
        c.rects.0 = Rect { x: 100.0, y: 200.0, w: PREVIEW_W, h: PREVIEW_H1 };
        c.drag = Some(Drag { card: Card::Preview, from: (0, 0), base: Pose::REST });
        let p = Pose { dx: 45.0, dy: -22.5, ..Pose::REST };
        c.preview.tween = Tween::new(p, p, 0, 0, 0);
        let r = c.end_drag().unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (120.0, 190.0, PREVIEW_W, PREVIEW_H1));
        assert!(c.end_drag().is_none());
    }
}
