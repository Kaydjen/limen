//! The windows of the panel: their pictures, positions and the motion between poses.

use tiny_skia::Pixmap;

use super::anim::{Pose, Tween};
use super::scale::scale_into;
use crate::app::Card;
use crate::consts::*;
use crate::geometry::{self, Edge, Rect, Screen};
use crate::look::Palette;
use crate::platform::windows::{Layer, Monitor, WinId, system};
use crate::ui::{self, PREVIEW_MARGIN, Renderer, SHADOW_MARGIN, TIP_MARGIN};
use crate::view::{self, Hit};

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
    /// The picture is needed after it was handed over: for scaling and for reading the background.
    keeps_pic: bool,
    /// Premultiplied RGBA at the final size; empty once a window that never scales has it.
    pic: Vec<u8>,
    /// There is a picture, here or in the window's buffer.
    has_pic: bool,
    size: (i32, i32),
    /// Round buttons only: the picture's corner from the card's, device px.
    offset: (i32, i32),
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
            keeps_pic: true,
            pic: Vec::new(),
            has_pic: false,
            size: (0, 0),
            offset: (0, 0),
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
            self.settled = true;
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
            if !self.keeps_pic {
                self.pic = Vec::new();
            }
        }
        layer.place(self.rest.0 + pose.dx.round() as i32, self.rest.1 + pose.dy.round() as i32, alpha);
        if !self.on {
            layer.show();
            self.on = true;
        }
        self.settled = self.tween.done(now);
        if self.settled && !self.keeps_pic {
            layer.drop_handed_over();
        }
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
        self.settled = true;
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

    /// Screen px of the picture's top left corner now.
    fn at(&self, now: i64) -> (i32, i32) {
        let pose = self.tween.at(now);
        (self.rest.0 + pose.dx.round() as i32, self.rest.1 + pose.dy.round() as i32)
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

// The windows, from the bottom one up: their places in `Cards::slots`. The shadow of the card
// of the settings lies under the panel, so that it does not darken it.
const SHADOW: usize = 0;
const CARD_SHADOW: usize = 1;
const PREVIEW: usize = 2;
const EXPANDED: usize = 3;
const ROUND_SHADOWS: usize = 4;
const ROUNDS: usize = 5;
const CARD: usize = 6;
const SAMPLE: usize = 7;
const TIP: usize = 8;
const MENU_SHADOW: usize = 9;
const MENU: usize = 10;
const WINDOWS: usize = 11;

/// The mouse goes through the shadows and the hint.
fn windows() -> [Slot; WINDOWS] {
    std::array::from_fn(|i| Slot {
        keeps_pic: matches!(i, PREVIEW | EXPANDED | CARD | MENU),
        ..Slot::new(matches!(i, SHADOW | CARD_SHADOW | ROUND_SHADOWS | TIP | MENU_SHADOW))
    })
}

fn card_slot(card: Card) -> usize {
    if card == Card::Preview { PREVIEW } else { EXPANDED }
}

/// What a hint says and the screen px of its picture's top left corner.
type TipShown = (String, Option<&'static str>, (i32, i32));

struct Drag {
    card: Card,
    from: (i32, i32),
    base: Pose,
}

pub struct Cards {
    geo: Geo,
    edge: Edge,
    renderer: Option<Renderer>,
    /// Kept for a renderer that is made later.
    palette: Palette,
    slots: [Slot; WINDOWS],
    out_of_order: bool,
    scratch: Vec<u8>,
    /// Alpha of the halo picture and what it was drawn for.
    halo_mask: Option<(view::Preview, (i32, i32), Vec<u8>)>,
    seen_preview: Option<view::Preview>,
    seen_expanded: Option<view::Expanded>,
    seen_rounds: Option<view::Rounds>,
    seen_tip: Option<TipShown>,
    seen_settings: Option<view::Settings>,
    seen_sample: Option<view::Sample>,
    seen_menu: Option<view::Menu>,
    /// The monitor of the menu.
    menu_geo: Geo,
    /// The renderer holds caches of the card or of the menu.
    extras_drawn: bool,
    /// The windows of the settings and of the menu that were drawn in other colours.
    repaint: [bool; WINDOWS],
    /// The Preview card's place in its picture, device px.
    preview_inset: (i32, i32),
    rects: (Rect, Rect),
    current: Option<Card>,
    drag: Option<Drag>,
}

mod popups;

pub use popups::Popup;

fn load_renderer() -> Option<Renderer> {
    let pair = |bold: &str, regular: &str| Some((system::read_font(bold)?, system::read_font(regular)?));
    let (semibold, regular) = pair("seguisb.ttf", "segoeui.ttf").or_else(|| pair("arialbd.ttf", "arial.ttf"))?;
    Renderer::new(semibold, regular).ok()
}

fn mask_view(v: &view::Preview) -> view::Preview {
    let eights = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect();
    let ink = view::Ink { halo: true, on_light: false, ..v.big_ink };
    view::Preview { big: eights(&v.big), big_ink: ink, sub: v.sub.as_ref().map(|(s, _)| (eights(s), ink)) }
}

impl Cards {
    pub fn new(geo: Geo) -> Cards {
        let none = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        Cards {
            geo,
            edge: Edge::Bottom,
            renderer: None,
            palette: Palette::default(),
            slots: windows(),
            out_of_order: false,
            scratch: Vec::new(),
            halo_mask: None,
            seen_preview: None,
            seen_expanded: None,
            seen_rounds: None,
            seen_tip: None,
            seen_settings: None,
            seen_sample: None,
            seen_menu: None,
            menu_geo: geo,
            extras_drawn: false,
            repaint: [false; WINDOWS],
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
        self.seen_rounds = None;
        self.halo_mask = None;
        // the menu has a monitor of its own
        for (i, s) in self.slots.iter_mut().enumerate() {
            match i {
                MENU_SHADOW | MENU => {}
                CARD_SHADOW | CARD | SAMPLE => s.destroy(),
                _ => s.forget(),
            }
        }
        self.seen_settings = None;
        self.seen_sample = None;
        // a hint is not drawn again: it goes
        self.slots[TIP].free();
        self.seen_tip = None;
    }

    /// Other colours: every picture is drawn again by the next update; what is on the screen stays until then.
    pub fn set_palette(&mut self, palette: Palette) {
        if palette == self.palette {
            return;
        }
        self.palette = palette;
        if let Some(r) = &mut self.renderer {
            r.set_palette(palette);
        }
        self.seen_preview = None;
        self.seen_expanded = None;
        self.seen_rounds = None;
        // their pictures stay until then: what they show is still needed for the clicks
        self.repaint = [true; WINDOWS];
        // a hint is not drawn again: it goes
        self.slots[TIP].free();
        self.seen_tip = None;
    }

    pub fn set_edge(&mut self, edge: Edge) {
        self.edge = edge;
    }

    pub fn preview_id(&self) -> Option<WinId> {
        self.slots[PREVIEW].id()
    }

    pub fn expanded_id(&self) -> Option<WinId> {
        self.slots[EXPANDED].id()
    }

    pub fn rounds_id(&self) -> Option<WinId> {
        self.slots[ROUNDS].id()
    }

    pub fn expanded_layer(&self) -> Option<&Layer> {
        self.slots[EXPANDED].layer.as_ref()
    }

    /// Anything of the panel is on the screen or moving.
    pub fn visible(&self) -> bool {
        self.slots[PREVIEW].on || self.slots[EXPANDED].on
    }

    pub fn animating(&self) -> bool {
        self.slots.iter().any(|s| !s.settled)
    }

    /// The card that is on the screen or on its way there.
    pub fn current(&self) -> Option<Card> {
        self.current
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    // ---- what is where ----

    /// Screen px of a point given from the top left corner of the window `win`, as in its mouse messages.
    pub fn screen_point(&self, win: WinId, client: (i32, i32), now: i64) -> Option<(i32, i32)> {
        let at = self.slots.iter().find(|s| s.id() == Some(win))?.at(now);
        Some((at.0 + client.0, at.1 + client.1))
    }

    /// What of the card that is shown, or of its round buttons, is at a point of the screen (px).
    /// The buttons come first: their window lies over the card.
    pub fn under(&self, p: (i32, i32), now: i64) -> Option<(Card, Hit)> {
        let card = self.current?;
        let slot = &self.slots[card_slot(card)];
        if !slot.on {
            return None;
        }
        let o = slot.at(now);
        let inset = if card == Card::Preview { self.preview_inset } else { (0, 0) };
        let local = |v: i32| v as f32 / self.geo.scale;
        let (x, y) = (local(p.0 - o.0 - inset.0), local(p.1 - o.1 - inset.1));
        let hit = match card {
            Card::Preview => ui::hit_preview(self.seen_preview.as_ref()?, x, y),
            Card::Expanded => self.round_at(x, y).or_else(|| ui::hit_expanded(self.seen_expanded.as_ref()?, x, y)),
        };
        hit.map(|h| (card, h))
    }

    /// The round button at a point given from the card's corner, if their window is on the screen.
    fn round_at(&self, x: f32, y: f32) -> Option<Hit> {
        let v = self.seen_rounds.as_ref().filter(|_| self.slots[ROUNDS].on)?;
        v.arc.hit(x, y).filter(|b| v.alpha[b.index()] > 0.0).map(Hit::Round)
    }

    // ---- pictures ----

    fn renderer(&mut self) -> Option<&mut Renderer> {
        if self.renderer.is_none() {
            self.renderer = load_renderer();
            if let Some(r) = &mut self.renderer {
                r.set_palette(self.palette);
            }
        }
        self.renderer.as_mut()
    }

    fn render(&mut self, size: (i32, i32), draw: impl FnOnce(&mut Renderer, &mut Pixmap)) -> Option<Vec<u8>> {
        let mut pm = Pixmap::new(size.0.max(1) as u32, size.1.max(1) as u32)?;
        draw(self.renderer()?, &mut pm);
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
        let s = &self.slots[PREVIEW];
        let stale = !s.has_pic || s.size != size || self.seen_preview.as_ref() != Some(v);
        if let Some(pic) = stale.then(|| self.render(size, |r, pm| r.draw_preview(v, g.scale, pm))).flatten() {
            self.slots[PREVIEW].set_picture(pic, size);
            self.seen_preview = Some(v.clone());
            drawn = true;
        }
        self.slots[PREVIEW].set_rest(pos, keep, now);
        self.rects.0 = rect;
        drawn
    }

    pub fn update_expanded(&mut self, v: &view::Expanded, rect: Rect, keep: bool, now: i64) {
        let g = self.geo;
        let size = (g.len(EXPANDED_W), g.len(EXPANDED_H));
        let s = &self.slots[EXPANDED];
        let stale = !s.has_pic || s.size != size || self.seen_expanded.as_ref() != Some(v);
        if let Some(pic) = stale.then(|| self.render(size, |r, pm| r.draw_expanded(v, g.scale, pm))).flatten() {
            self.slots[EXPANDED].set_picture(pic, size);
            self.seen_expanded = Some(v.clone());
        }
        self.update_shadow(rect, keep, now);
        self.slots[EXPANDED].set_rest(g.px(rect.x, rect.y), keep, now);
        self.rects.1 = rect;
    }

    /// The round buttons as they are now, at the Expanded card drawn last; `None` = none are out.
    /// Their windows, the shadows and the buttons, go where the card goes.
    pub fn update_rounds(&mut self, v: Option<&view::Rounds>) {
        let Some(v) = v else {
            self.slots[ROUND_SHADOWS].free();
            self.slots[ROUNDS].free();
            self.seen_rounds = None;
            return;
        };
        let scale = self.geo.scale;
        if !self.slots[ROUNDS].has_pic || self.seen_rounds.as_ref() != Some(v) {
            // the pointer changes only the buttons
            let same_shadows = self.slots[ROUND_SHADOWS].has_pic
                && self.seen_rounds.is_some_and(|was| (was.arc, was.alpha, was.out) == (v.arc, v.alpha, v.out));
            let Some(r) = self.renderer() else { return };
            let (pm, corner) = r.rounds(v, scale);
            let shadows = (!same_shadows).then(|| r.round_shadows(v, scale));
            let offset = ((corner.0 * scale).round() as i32, (corner.1 * scale).round() as i32);
            for (i, pm) in [(ROUND_SHADOWS, shadows), (ROUNDS, Some(pm))] {
                let Some(pm) = pm else { continue };
                let size = (pm.width() as i32, pm.height() as i32);
                self.slots[i].set_picture(pm.take(), size);
                self.slots[i].offset = offset;
            }
            self.seen_rounds = Some(*v);
        }
        self.follow_card();
    }

    /// The buttons' windows have the card's place and pose; only their pictures and offset are their own.
    fn follow_card(&mut self) {
        let [_, _, _, card, shadows, rounds, ..] = &mut self.slots;
        let tween = card.tween.without_scale();
        for s in [shadows, rounds] {
            let rest = (card.rest.0 + s.offset.0, card.rest.1 + s.offset.1);
            if s.has_pic && (s.rest, s.tween) != (rest, tween) {
                (s.rest, s.tween, s.settled) = (rest, tween, false);
            }
        }
    }

    fn update_shadow(&mut self, rect: Rect, keep: bool, now: i64) {
        let g = self.geo;
        if !self.slots[SHADOW].has_pic {
            let pm = ui::shadow(g.scale);
            let size = (pm.width() as i32, pm.height() as i32);
            self.slots[SHADOW].set_picture(pm.take(), size);
        }
        self.slots[SHADOW].set_rest(g.px(rect.x - SHADOW_MARGIN, rect.y - SHADOW_MARGIN), keep, now);
    }

    /// The Preview picture as it is on the screen now (premultiplied RGBA), its size and the
    /// card's place in it, if it is there and still.
    pub fn preview_on_screen(&self) -> Option<OnScreen<'_>> {
        let s = &self.slots[PREVIEW];
        let seen = s.on && s.settled && !s.pic.is_empty() && s.tween.target() == Pose::REST;
        seen.then_some(OnScreen { pic: &s.pic, size: s.size, inset: self.preview_inset })
    }

    /// Alpha of the Preview picture with a halo behind every line: what is hidden from the reading.
    /// Every digit counts as an 8, so a running countdown does not need a new one each second.
    pub fn halo_mask(&mut self) -> Option<&[u8]> {
        let v = mask_view(self.seen_preview.as_ref()?);
        let (g, size) = (self.geo, self.slots[PREVIEW].size);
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
        let [shadow, _, preview, expanded, ..] = &mut self.slots;
        match card {
            Card::Preview => {
                preview.bring_in(came, now);
                expanded.send_out(SHRUNK, FADE_MS, now);
                shadow.send_out(GONE, FADE_MS, now);
            }
            Card::Expanded => {
                expanded.bring_in(came, now);
                shadow.bring_in(if from_edge { slide } else { GONE }, now);
                preview.send_out(GONE, PREVIEW_FADE_OUT_MS, now);
            }
        }
    }

    /// The cards go behind their edge; the round buttons go with theirs.
    pub fn hide(&mut self, now: i64) {
        self.current = None;
        let slide = slid(self.edge, self.geo.scale);
        let [shadow, _, preview, expanded, ..] = &mut self.slots;
        preview.send_out(slide, PREVIEW_FADE_OUT_MS, now);
        expanded.send_out(slide, FADE_MS, now);
        shadow.send_out(slide, FADE_MS, now);
    }

    /// Presents what moved or changed. True while a motion goes on.
    pub fn tick(&mut self, now: i64) -> bool {
        self.follow_card();
        for i in 0..WINDOWS {
            if !self.slots[i].settled {
                let was = self.slots[i].on;
                self.slots[i].present(now, &mut self.scratch);
                // a window that comes on the screen lands on top, also of those that belong over it
                self.out_of_order |= self.slots[i].on && !was && self.slots[i + 1..].iter().any(|s| s.on);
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
        for s in &mut self.slots {
            if s.has_pic && !s.on {
                s.free();
            }
        }
        if !self.slots[PREVIEW].has_pic {
            self.seen_preview = None;
            self.halo_mask = None;
        }
        if !self.slots[EXPANDED].has_pic {
            self.seen_expanded = None;
        }
        if !self.slots[ROUNDS].has_pic {
            self.seen_rounds = None;
        }
        if !self.slots[TIP].has_pic {
            self.seen_tip = None;
        }
        self.release_popups();
        if self.slots.iter().all(|s| !s.on) {
            self.renderer = None;
        }
    }

    /// Everything gone: windows, pictures, fonts.
    pub fn destroy(&mut self) {
        for s in &mut self.slots {
            s.destroy();
        }
        self.renderer = None;
        self.scratch = Vec::new();
        self.halo_mask = None;
        self.seen_preview = None;
        self.seen_expanded = None;
        self.seen_rounds = None;
        self.seen_tip = None;
        self.seen_settings = None;
        self.seen_sample = None;
        self.seen_menu = None;
        self.extras_drawn = false;
        self.current = None;
        self.drag = None;
    }

    /// Another program's window lies over the card.
    pub fn is_covered(&self) -> bool {
        let ours: Vec<WinId> = self.slots.iter().filter_map(Slot::id).collect();
        let card = self.current.and_then(|c| self.slots[card_slot(c)].layer.as_ref());
        card.is_some_and(|l| l.is_covered(&ours))
    }

    /// The windows have to be raised to stand in their order again. Asked once.
    pub fn take_out_of_order(&mut self) -> bool {
        std::mem::take(&mut self.out_of_order)
    }

    /// Asserts topmost again, from the bottom window up. It costs half a frame.
    pub fn raise(&self) {
        for s in &self.slots {
            s.raise();
        }
    }

    // ---- dragging the panel ----

    pub fn begin_drag(&mut self, card: Card, from: (i32, i32), now: i64) {
        let base = self.slots[card_slot(card)].tween.at(now);
        self.drag = Some(Drag { card, from, base });
    }

    /// Takes or gives back the mouse for the window `win`.
    pub fn capture(&self, win: WinId, on: bool) {
        if let Some(l) = self.slots.iter().find(|s| s.id() == Some(win)).and_then(|s| s.layer.as_ref()) {
            l.capture(on);
        }
    }

    /// Gives the mouse back, whichever window has it.
    pub fn release_capture(&self) {
        if let Some(l) = self.slots.iter().find_map(|s| s.layer.as_ref()) {
            l.capture(false);
        }
    }

    pub fn drag_to(&mut self, to: (i32, i32), now: i64) {
        let Some(d) = self.drag.as_ref() else { return };
        let pose = Pose { dx: d.base.dx + (to.0 - d.from.0) as f32, dy: d.base.dy + (to.1 - d.from.1) as f32, ..d.base };
        let (card, expanded) = (card_slot(d.card), d.card == Card::Expanded);
        let along = Pose { dx: (to.0 - d.from.0) as f32, dy: (to.1 - d.from.1) as f32, ..Pose::REST };
        // the round buttons follow their card by themselves, see `tick`
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let shadow = expanded && i == SHADOW;
            // the settings stand where they stood, so they only move by as much
            let settings = matches!(i, CARD_SHADOW | CARD | SAMPLE) && slot.up();
            if i == card || shadow || settings {
                let p = if settings { along } else if shadow { Pose { scale: 1.0, ..pose } } else { pose };
                slot.tween = Tween::new(p, p, now, 0, 0);
                slot.settled = false;
            }
        }
        self.tick(now);
    }

    /// Ends the drag; the card's rectangle where it was let go, in logical px of the monitor.
    pub fn end_drag(&mut self) -> Option<Rect> {
        let d = self.drag.take()?;
        let rect = if d.card == Card::Preview { self.rects.0 } else { self.rects.1 };
        let (p, s) = (self.slots[card_slot(d.card)].tween.target(), self.geo.scale);
        Some(Rect { x: rect.x + p.dx / s, y: rect.y + p.dy / s, ..rect })
    }

    /// Ends the drag where nothing was dropped: the card and what goes with it go back.
    pub fn cancel_drag(&mut self, now: i64) {
        if self.drag.take().is_none() {
            return;
        }
        for i in [SHADOW, CARD_SHADOW, PREVIEW, EXPANDED, CARD, SAMPLE] {
            let s = &mut self.slots[i];
            let to = s.tween.target();
            if (to.dx, to.dy) != (0.0, 0.0) {
                s.go(s.tween.at(now), Pose { dx: 0.0, dy: 0.0, ..to }, now, SLIDE_MS, FADE_MS);
            }
        }
    }

    // ---- the hint ----

    /// Shows the hint `main` / `more` in a box that `place` puts, given its size (logical px).
    /// It is drawn again only if its words or its place changed.
    pub fn show_tip(&mut self, main: &str, more: Option<&'static str>, place: impl FnOnce((f32, f32)) -> (f32, f32), now: i64) {
        let g = self.geo;
        let Some(size) = self.renderer().map(|r| r.tip_size(main, more)) else { return };
        let (x, y) = place(size);
        let want = (main.to_string(), more, g.px(x - TIP_MARGIN, y - TIP_MARGIN));
        if !self.slots[TIP].has_pic || self.seen_tip.as_ref() != Some(&want) {
            let Some(r) = self.renderer() else { return };
            let pm = r.tip(main, more, g.scale);
            let size = (pm.width() as i32, pm.height() as i32);
            self.slots[TIP].set_picture(pm.take(), size);
            self.slots[TIP].rest = want.2;
            self.seen_tip = Some(want);
        }
        let s = &mut self.slots[TIP];
        let from = if s.on { s.tween.at(now) } else { GONE };
        s.go(from, Pose::REST, now, 0, TIP_FADE_MS);
    }

    pub fn hide_tip(&mut self, now: i64) {
        let s = &mut self.slots[TIP];
        if s.on {
            s.go(s.tween.at(now), GONE, now, 0, TIP_FADE_MS);
        } else if s.has_pic {
            s.free();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arc::Arc;

    fn geo() -> Geo {
        Geo { origin: (-3840, 100), size: (3840, 2160), scale: 2.25 }
    }

    #[test]
    fn the_menu_on_another_monitor_stands_right_and_moves_nothing_of_the_panel() {
        use crate::app::{App, Event, MenuItem, Saved, Spot};
        let panel = Geo { origin: (0, 0), size: (2560, 1440), scale: 1.5 };
        let other = geo();
        let mut app = App::new(Saved::default(), 0, 0);
        let s = panel.screen();
        app.event(Event::Screen { w: s.w, h: s.h }, 0);
        app.event(Event::Call, 0);
        let (rects, place) = (app.rects(), app.place());
        // the tray of the other monitor, near its bottom right corner
        let at = other.px(1600.0, 940.0);
        let s = other.screen();
        let area = Rect { x: 0.0, y: 0.0, w: s.w, h: s.h - 40.0 };
        app.event(Event::TrayMenu(Spot { at: other.point_to_logical(at), area }), 10);
        let menu = app.menu().expect("menu");
        assert_eq!(menu.rows.first().map(|r| r.0), Some(MenuItem::Pin));
        // 1600 is past the last place on the right, the menu goes up from the point
        let left = s.w - 8.0 - 148.0;
        assert_eq!(other.px(menu.rect.x, menu.rect.y), other.px(left, 940.0 - menu.rect.h));
        let (x, y) = other.px(menu.rect.x, menu.rect.y);
        assert!(other.contains((x, y)) && !panel.contains((x, y)));
        assert_eq!((app.rects(), app.place()), (rects, place));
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
        let ink = |rgb, halo| view::Ink { rgb, halo, on_light: false };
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
        c.slots[PREVIEW].tween = Tween::new(p, p, 0, 0, 0);
        let r = c.end_drag().unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (120.0, 190.0, PREVIEW_W, PREVIEW_H1));
        assert!(c.end_drag().is_none());
    }

    /// Gives every window a picture, without making a window.
    fn filled() -> Cards {
        let mut c = Cards::new(geo());
        for s in &mut c.slots {
            s.set_picture(vec![0; 4], (1, 1));
        }
        c
    }

    #[test]
    fn the_windows_go_from_the_shadow_up_to_the_hint_and_three_let_the_mouse_through() {
        let order = [SHADOW, CARD_SHADOW, PREVIEW, EXPANDED, ROUND_SHADOWS, ROUNDS, CARD, SAMPLE, TIP, MENU_SHADOW, MENU];
        assert_eq!(order, std::array::from_fn(|i| i), "the menu lies over the hint, the hint over the settings");
        assert_eq!(WINDOWS, MENU + 1);
        let through: Vec<bool> = Cards::new(geo()).slots.iter().map(|s| s.click_through).collect();
        assert_eq!(through, [true, true, false, false, true, false, false, false, true, true, false]);
    }

    #[test]
    fn a_card_is_shown_and_hidden_by_its_own_windows_only() {
        let coming = |c: &Cards| -> Vec<usize> { (0..WINDOWS).filter(|&i| c.slots[i].tween.target().alpha > 0.0).collect() };
        let mut c = Cards::new(geo());
        c.show(Card::Preview, true, 0);
        assert_eq!(coming(&c), [PREVIEW]);
        c.slots[PREVIEW].on = true;
        c.show(Card::Expanded, false, 0);
        assert_eq!(coming(&c), [SHADOW, EXPANDED]);
        [SHADOW, EXPANDED].into_iter().for_each(|i| c.slots[i].on = true);
        c.hide(0);
        assert!(coming(&c).is_empty());
    }

    #[test]
    fn every_window_is_freed_and_destroyed() {
        let gone = |c: &Cards| c.slots.iter().all(|s| !s.has_pic && s.pic.is_empty() && s.layer.is_none() && !s.on);
        let mut c = filled();
        assert!(c.animating());
        c.destroy();
        assert!(gone(&c) && !c.animating());
        let mut c = filled();
        for s in &mut c.slots {
            s.settled = true;
        }
        c.release_idle();
        assert!(gone(&c));
    }

    #[test]
    fn another_monitor_forgets_every_picture() {
        let mut c = filled();
        c.set_geo(Geo { scale: 1.0, ..geo() });
        // the menu stands on a monitor of its own and stays
        let kept = |i: usize| i == MENU || i == MENU_SHADOW;
        assert!(c.slots.iter().enumerate().all(|(i, s)| s.has_pic == kept(i)));
        c.close_menu();
        c.tick(0);
        assert!(!c.animating(), "a window without a picture asks for no frames");
    }

    #[test]
    fn the_round_buttons_go_where_their_card_goes_and_never_shrink() {
        let mut c = Cards::new(geo());
        c.slots[ROUNDS].set_picture(vec![0; 4], (1, 1));
        c.slots[ROUNDS].offset = (-90, -40);
        c.slots[EXPANDED].rest = (500, 600);
        c.slots[EXPANDED].tween = Tween::new(Pose::REST, SHRUNK, 0, SLIDE_MS, FADE_MS);
        c.follow_card();
        assert_eq!(c.slots[ROUNDS].rest, (410, 560));
        let mid = c.slots[ROUNDS].tween.at(60);
        assert_eq!(mid, Pose { scale: 1.0, ..c.slots[EXPANDED].tween.at(60) });
        assert!(mid.alpha < 1.0);
    }

    /// Expanded at rest at (1000, 500) with the round buttons out around its corner.
    fn open_card(alpha: [f32; 3]) -> Cards {
        let mut c = Cards::new(Geo { origin: (0, 0), size: (3840, 2160), scale: 2.0 });
        let sound = view::Sound { percent: 60, muted: false, nonstop: false, testing: false, grown: 0.0, open: false };
        c.seen_expanded = Some(view::Expanded {
            main: view::Main::Ring {
                kind: view::RingKind::Running,
                digits: "12:34".into(),
                part: 0.5,
                total: "25 m".into(),
                rings_at: "14:44".into(),
                next: None,
                turned: None,
            },
            sound,
            mirrored: false,
            dots: [view::Dot::Busy, view::Dot::Idle],
            shown: 0,
            pinned: false,
            hover: None,
            pressed: false,
            hover_mix: 0.0,
            hot: None,
            shade: [0.0; 7], lit: None, lit_mix: 0.0, ghost: None,
        });
        let arc = Arc::layout(Rect { x: 500.0, y: 250.0, w: EXPANDED_W, h: EXPANDED_H });
        c.seen_rounds = Some(view::Rounds { arc, sound, alpha, out: [1.0; 3], hover: None });
        c.current = Some(Card::Expanded);
        for i in [EXPANDED, ROUNDS] {
            c.slots[i].on = true;
            c.slots[i].tween = Tween::new(Pose::REST, Pose::REST, 0, 0, 0);
        }
        c.slots[EXPANDED].rest = (1000, 500);
        c
    }

    /// Screen px of a point given from the corner of the card of `open_card`.
    fn on_screen(x: f32, y: f32) -> (i32, i32) {
        (1000 + (x * 2.0) as i32, 500 + (y * 2.0) as i32)
    }

    #[test]
    fn under_a_point_of_the_screen_are_the_round_buttons_first_and_then_the_card() {
        let c = open_card([1.0; 3]);
        let mute = c.seen_rounds.as_ref().unwrap().arc.at[0];
        assert_eq!(c.under(on_screen(mute.0, mute.1), 0), Some((Card::Expanded, Hit::Round(view::Round::Mute))));
        // the button's right edge lies beside the card, not on it
        assert!(matches!(c.under(on_screen(mute.0 + 17.0, mute.1), 0), Some((_, Hit::Round(_)))));
        assert_eq!(c.under(on_screen(108.0, 132.0), 0), Some((Card::Expanded, Hit::Ring(Some(view::Col::Seconds)))));
        assert_eq!(c.under(on_screen(190.0, 24.0), 0), Some((Card::Expanded, Hit::Pin)));
        assert_eq!(c.under(on_screen(mute.0 - 30.0, mute.1), 0), None);
    }

    #[test]
    fn a_button_that_is_not_seen_or_a_window_that_is_off_is_not_hit() {
        let c = open_card([0.0, 1.0, 1.0]);
        let mute = c.seen_rounds.as_ref().unwrap().arc.at[0];
        assert_eq!(c.under(on_screen(mute.0, mute.1), 0), None);
        let mut c = open_card([1.0; 3]);
        c.slots[ROUNDS].on = false;
        assert_eq!(c.under(on_screen(mute.0, mute.1), 0), None);
        c.current = None;
        assert_eq!(c.under(on_screen(108.0, 132.0), 0), None);
    }
}
