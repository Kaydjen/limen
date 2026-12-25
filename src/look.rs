//! The colours of the panel: the ready colours, what is chosen for the card and for each group of what stands on
//! it, and from that the final colour of everything that is drawn. Worked out once when the choice changes.

use crate::consts::Rgb;

/// A colour before it is rounded to whole steps: each channel 0..=1.
pub type Colour = [f64; 3];

/// The kinds of things that have a colour of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// The card.
    Ground,
    /// The time; the others follow it while they have no colour of their own.
    Accent,
    /// The arc of a running countdown.
    Arc,
    Presets,
    Controls,
    Labels,
    /// Whatever is under the pointer.
    Hover,
}

pub const GROUPS: usize = 7;
/// Ready colours in each group. One column of them is a theme.
pub const READY: usize = 5;
/// The most the card can be seen through, percent: more, and the small texts are lost over a white window.
pub const MAX_GLASS: u8 = 40;
pub const MAX_HUE: u16 = 359;
pub const MAX_STRENGTH: u8 = 100;

const fn rgb(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

const fn row(v: [u32; READY]) -> [Rgb; READY] {
    [rgb(v[0]), rgb(v[1]), rgb(v[2]), rgb(v[3]), rgb(v[4])]
}

/// The ready colours, in the order of [`Group::ALL`].
const LISTS: [[Rgb; READY]; GROUPS] = [
    row([0x000000, 0xffffff, 0x070707, 0xcccccc, 0x0f0508]),
    row([0xdbdbdb, 0x333333, 0xff58a8, 0xab7dff, 0x22e0ff]),
    row([0x999999, 0x616161, 0x6f2246, 0x5323aa, 0x066170]),
    row([0x969696, 0x525252, 0xb93173, 0x955bff, 0x008ca3]),
    row([0xe0e0e0, 0x000000, 0xff58a8, 0xab7dff, 0x0ecae9]),
    row([0x9e9e9e, 0x666666, 0x771b48, 0x6746a3, 0x2c6e79]),
    row([0xffffff, 0x000000, 0xff58a8, 0xa878ff, 0x00dbff]),
];
/// Hue and strength of a group's own colour before they are touched.
const OWN: [(u16, u8); GROUPS] = [(210, 60), (190, 60), (140, 70), (330, 70), (330, 70), (330, 40), (330, 70)];
/// A card of one's own colour: always this dark, with this saturation at full strength.
const OWN_LIGHT: f64 = 0.1;
const OWN_SAT: f64 = 0.6;
/// The lines that choose a colour: all hues on the first, and how bright the card's colour is shown on the second.
const TRACK_SAT: f64 = 0.75;
const TRACK_LIGHT: f64 = 0.62;
const TRACK_DIM: f64 = 0.4;
const TRACK_FULL: f64 = 0.6;
const TRACK_HIGH: f64 = 0.45;
/// Lightness of one's own colour of anything else, at strength 0 and at 100.
const PALE: f64 = 0.93;
const VIVID: f64 = 0.6;
/// A card brighter than this (luminance) is a light one: texts go darker on it, buttons are a shade of black.
const LIGHT: f64 = 0.3;
/// Less contrast than this to a newly chosen card, and a group is not seen there.
const LOST: f64 = 1.7;
/// Less contrast than this, and the sign of a group in a list of them needs help.
const FAINT: f64 = 1.8;
/// The texts of a see-through card are counted as if this grey lay behind it.
const BEHIND: f64 = 0.7;
/// A finished countdown is red; with a time this close to red it is white.
const RED: [Rgb; 2] = [rgb(0xe5383b), rgb(0x9c2a2d)];
const INVERSE: [Rgb; 2] = [rgb(0xf4f4f4), rgb(0xa8a8a8)];
const NEAR_RED: f64 = 0.32;
/// The least luminance of a text over a dark window.
const LEAST: f64 = 0.24;
/// How much of the colour of the time each step takes.
const TINT: [f64; 6] = [1.0, 1.0, 0.4, 0.35, 0.28, 0.25];
/// The six steps of the time on a black card, from the brightest: the greys that all other cards follow.
const STEPS: [Rgb; 6] = [rgb(0xf4f4f4), rgb(0xcfcfcf), rgb(0xa8a8a8), rgb(0x8a8a8a), rgb(0x747474), rgb(0x585858)];
/// The dots of an empty place and of a busy one on a black card.
const DOT: Rgb = rgb(0x525252);
const DOT_BUSY: Rgb = rgb(0x6c6c6c);

impl Group {
    pub const ALL: [Group; GROUPS] =
        [Group::Ground, Group::Accent, Group::Arc, Group::Presets, Group::Controls, Group::Labels, Group::Hover];

    pub fn ready(self) -> &'static [Rgb; READY] {
        &LISTS[self as usize]
    }

    /// The card and the time are the ones the others follow; they cannot be "the same as the time".
    pub fn can_follow(self) -> bool {
        !matches!(self, Group::Ground | Group::Accent)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    /// The place in the row of ready colours, 0..[`READY`].
    Ready(u8),
    /// The accent colour of Windows.
    Windows,
    /// Made of the group's own hue and strength.
    Own,
    /// No colour of its own: that of the time.
    Same,
}

/// What one group wears. Hue and strength stay while a ready colour is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wear {
    pub choice: Choice,
    pub hue: u16,
    pub strength: u8,
}

/// All groups, in the order of [`Group::ALL`].
pub type Outfit = [Wear; GROUPS];

/// One of the two lines that make a colour of one's own, or the line of the see-through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    Hue,
    Strength,
    Glass,
}

/// What is chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    /// See-through of the card, percent.
    pub glass: u8,
    pub groups: Outfit,
    /// What was worn last while it was no theme.
    pub mix: Option<Outfit>,
}

impl Default for Look {
    fn default() -> Look {
        let groups = std::array::from_fn(|i| Wear { choice: Choice::Ready(0), hue: OWN[i].0, strength: OWN[i].1 });
        Look { glass: 0, groups, mix: None }
    }
}

/// The colours that were picked: what each group resolves to, `None` where it follows the time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Picked {
    pub ground: Colour,
    pub accent: Colour,
    pub arc: Option<Colour>,
    pub presets: Option<Colour>,
    pub controls: Option<Colour>,
    pub labels: Option<Colour>,
    pub hover: Option<Colour>,
}

impl Picked {
    /// A card and a time, everything else following.
    pub fn plain(ground: Rgb, accent: Rgb) -> Picked {
        let (ground, accent) = (unit(ground), unit(accent));
        Picked { ground, accent, arc: None, presets: None, controls: None, labels: None, hover: None }
    }
}

/// The preset buttons: the number, and the weaker signs beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Presets {
    pub ink: Rgb,
    pub low: Rgb,
}

/// The start button and the row of buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Controls {
    pub start: Rgb,
    /// The start with nothing set.
    pub nothing: Rgb,
    pub pause: Rgb,
    pub resume: Rgb,
    pub stop: Rgb,
}

/// The small things around the time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Labels {
    /// The names of the reels, the total, the level.
    pub caption: Rgb,
    /// The times beside the bell and on the start button, the reset of a preset, a pinned pin.
    pub time: Rgb,
    /// The level of a muted timer.
    pub muted: Rgb,
    pub pin: Rgb,
    /// The dot of the place on show, of an empty one and of a busy one.
    pub dot_on: Rgb,
    pub dot: Rgb,
    pub dot_busy: Rgb,
    /// The sign of a round button, and of one that is switched on.
    pub sign: Rgb,
    pub sign_on: Rgb,
}

/// The digits of the small view over what lies behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tone {
    pub ink: Rgb,
    pub dim: Rgb,
}

/// Every colour that drawing needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    /// The card and the round buttons.
    pub ground: Rgb,
    /// See-through of the card, percent.
    pub glass: u8,
    /// Laid thinly over the card for tracks and buttons: white, on a light card black.
    pub over: Rgb,
    /// The window of a preset.
    pub pop: Rgb,
    pub tip: Rgb,
    /// The colour of the time and the one under the pointer, made readable on the card.
    pub ui: Rgb,
    pub ui_hover: Rgb,
    /// The six steps of the time, from the brightest.
    pub steps: [Rgb; 6],
    /// What is under the pointer.
    pub hover: Rgb,
    /// The arc of a running countdown.
    pub arc: Rgb,
    /// A finished countdown on the card, its track, and the same in the small view.
    pub done: Rgb,
    pub done_low: Rgb,
    pub done_small: Rgb,
    pub presets: Presets,
    pub controls: Controls,
    pub labels: Labels,
    pub on_dark: Tone,
    pub on_light: Tone,
}

impl Default for Palette {
    fn default() -> Palette {
        Look::default().palette(None)
    }
}

impl Palette {
    /// The opacity of the card.
    pub fn opacity(&self) -> f32 {
        1.0 - f32::from(self.glass) / 100.0
    }

    /// How strong the glow under the texts is, 0..=1.
    pub fn glow(&self) -> f32 {
        f32::from(self.glass) / f32::from(MAX_GLASS)
    }

    /// The colour of that glow: the opposite of what is laid over the card.
    pub fn glow_rgb(&self) -> Rgb {
        self.over.map(|v| 255 - v)
    }

    /// The colours on the way from these to `to`, `t` 0..=1.
    pub fn mix(&self, to: &Palette, t: f32) -> Palette {
        let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        let mix = |a: Rgb, b: Rgb| -> Rgb { std::array::from_fn(|i| part(a[i], b[i])) };
        let tone = |a: Tone, b: Tone| Tone { ink: mix(a.ink, b.ink), dim: mix(a.dim, b.dim) };
        let (c, d) = (&self.controls, &to.controls);
        let (l, m) = (&self.labels, &to.labels);
        Palette {
            ground: mix(self.ground, to.ground),
            glass: part(self.glass, to.glass),
            over: mix(self.over, to.over),
            pop: mix(self.pop, to.pop),
            tip: mix(self.tip, to.tip),
            ui: mix(self.ui, to.ui),
            ui_hover: mix(self.ui_hover, to.ui_hover),
            steps: std::array::from_fn(|i| mix(self.steps[i], to.steps[i])),
            hover: mix(self.hover, to.hover),
            arc: mix(self.arc, to.arc),
            done: mix(self.done, to.done),
            done_low: mix(self.done_low, to.done_low),
            done_small: mix(self.done_small, to.done_small),
            presets: Presets { ink: mix(self.presets.ink, to.presets.ink), low: mix(self.presets.low, to.presets.low) },
            controls: Controls {
                start: mix(c.start, d.start),
                nothing: mix(c.nothing, d.nothing),
                pause: mix(c.pause, d.pause),
                resume: mix(c.resume, d.resume),
                stop: mix(c.stop, d.stop),
            },
            labels: Labels {
                caption: mix(l.caption, m.caption),
                time: mix(l.time, m.time),
                muted: mix(l.muted, m.muted),
                pin: mix(l.pin, m.pin),
                dot_on: mix(l.dot_on, m.dot_on),
                dot: mix(l.dot, m.dot),
                dot_busy: mix(l.dot_busy, m.dot_busy),
                sign: mix(l.sign, m.sign),
                sign_on: mix(l.sign_on, m.sign_on),
            },
            on_dark: tone(self.on_dark, to.on_dark),
            on_light: tone(self.on_light, to.on_light),
        }
    }
}

fn unit(c: Rgb) -> Colour {
    c.map(|v| f64::from(v) / 255.0)
}

pub(crate) fn bytes(c: Colour) -> Rgb {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn from_hsl(h: f64, s: f64, l: f64) -> Colour {
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h / 30.0) % 12.0;
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

fn hsl([r, g, b]: Colour) -> (f64, f64, f64) {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (d, l) = (most - least, (most + least) / 2.0);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let sixth = if most == r {
        (g - b) / d
    } else if most == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((60.0 * sixth + 360.0) % 360.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

/// Relative luminance.
fn lum(c: Colour) -> f64 {
    let [r, g, b] = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// How far apart two luminances are.
fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The colour of this hue and saturation that is exactly so bright.
fn at(h: f64, s: f64, bright: f64) -> Colour {
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..22 {
        let m = (a + b) / 2.0;
        if lum(from_hsl(h, s, m)) < bright {
            a = m;
        } else {
            b = m;
        }
    }
    from_hsl(h, s, b)
}

/// So bright, with as much colour as the same hue has at the brightness `from`: a lighter shade of the same
/// saturation would look white.
fn vivid(h: f64, s: f64, from: f64, bright: f64) -> Colour {
    let room = |c: Colour| 1.0 - (2.0 * hsl(c).2 - 1.0).abs();
    let much = s * room(at(h, s, from));
    let mut q = s;
    if from != bright && s != 0.0 {
        for _ in 0..8 {
            q = s.max(much / room(at(h, q, bright)).max(0.01)).min(1.0);
        }
    }
    at(h, q, bright)
}

/// `c`, made no brighter than `most`.
fn lower(c: Colour, most: f64) -> Colour {
    let (h, s, _) = hsl(c);
    if lum(c) <= most { c } else { at(h, s, most.max(0.003)) }
}

/// `c`, made no darker than `least`.
fn lift(c: Colour, least: f64) -> Colour {
    let (h, s, _) = hsl(c);
    if lum(c) >= least { c } else { at(h, s, least) }
}

/// The value at `v` on the curve through `(x, a)` and `(y, b)` that is straight in logarithms.
fn between(a: f64, b: f64, x: f64, y: f64, v: f64) -> f64 {
    (a.ln() + (b.ln() - a.ln()) * (v.ln() - x.ln()) / (y.ln() - x.ln())).exp()
}

/// The brightness of the steps on a black card, as contrast terms.
fn base() -> [f64; 6] {
    STEPS.map(|c| lum(unit(c)) + 0.05)
}

/// The brightness of the second step under a time of this colour.
fn second(top: Colour) -> f64 {
    let [a, b, _, _, e, _] = base();
    between(e, lum(top) + 0.05, e, a, b)
}

/// The colour of one's own of a group.
fn mine(group: Group, hue: u16, strength: u8) -> Colour {
    let (hue, part) = (f64::from(hue), f64::from(strength) / 100.0);
    match group {
        Group::Ground => from_hsl(hue, OWN_SAT * part, OWN_LIGHT),
        _ => from_hsl(hue, 0.92, PALE - (PALE - VIVID) * part),
    }
}

/// The hues of the line that chooses one, all around.
pub(crate) fn hue_track() -> [Rgb; 7] {
    std::array::from_fn(|i| bytes(from_hsl(60.0 * i as f64, TRACK_SAT, TRACK_LIGHT)))
}

/// What the line of the strength runs through at this hue: from none of it over half to all of it.
pub(crate) fn strength_track(group: Group, hue: u16) -> Vec<Rgb> {
    match group {
        // a dark card shows its colour too weakly to be told: the line is brighter than the card becomes
        Group::Ground => [(0.0, TRACK_DIM), (TRACK_FULL, TRACK_HIGH)].map(|(s, l)| bytes(from_hsl(f64::from(hue), s, l))).to_vec(),
        _ => [0, 50, 100].map(|part| bytes(mine(group, hue, part))).to_vec(),
    }
}

/// The colour that a group wears; `None` where it follows the time. `windows` is the accent colour of Windows,
/// where there is one.
fn pick(group: Group, wear: Wear, windows: Option<Rgb>) -> Option<Colour> {
    let ready = |n: usize| unit(group.ready()[n.min(READY - 1)]);
    Some(match wear.choice {
        Choice::Same => return None,
        Choice::Ready(n) => ready(usize::from(n)),
        Choice::Windows => match windows.map(unit) {
            // a card of this hue, as dark as one's own
            Some(c) if group == Group::Ground => from_hsl(hsl(c).0, OWN_SAT, OWN_LIGHT),
            Some(c) => c,
            None => ready(0),
        },
        Choice::Own => mine(group, wear.hue, wear.strength),
    })
}

/// The theme that an outfit is: every group wears the same column. `None` = a mixture.
fn theme_of(groups: &Outfit) -> Option<u8> {
    let Choice::Ready(n) = groups[0].choice else { return None };
    groups.iter().all(|w| w.choice == Choice::Ready(n)).then_some(n)
}

impl Look {
    pub fn pick(&self, group: Group, windows: Option<Rgb>) -> Option<Colour> {
        pick(group, self.groups[group as usize], windows)
    }

    fn card(&self, windows: Option<Rgb>) -> Colour {
        self.pick(Group::Ground, windows).unwrap_or([0.0; 3])
    }

    fn accent(&self, windows: Option<Rgb>) -> Colour {
        self.pick(Group::Accent, windows).unwrap_or_else(|| unit(Group::Accent.ready()[0]))
    }

    pub fn picked(&self, windows: Option<Rgb>) -> Picked {
        let of = |group| self.pick(group, windows);
        Picked {
            ground: self.card(windows),
            accent: self.accent(windows),
            arc: of(Group::Arc),
            presets: of(Group::Presets),
            controls: of(Group::Controls),
            labels: of(Group::Labels),
            hover: of(Group::Hover),
        }
    }

    pub fn palette(&self, windows: Option<Rgb>) -> Palette {
        paint(&self.picked(windows), self.glass)
    }

    /// The theme that is on.
    pub fn theme(&self) -> Option<u8> {
        theme_of(&self.groups)
    }

    /// The place of what is worn in a row of the themes followed by the mixture.
    pub fn circle(&self) -> u8 {
        self.theme().unwrap_or(READY as u8)
    }

    /// Puts on the theme `i`, or with [`READY`] the mixture, if there is one.
    pub fn dress(&mut self, i: u8) {
        if usize::from(i) < READY {
            self.groups.iter_mut().for_each(|w| w.choice = Choice::Ready(i));
        } else if let Some(mix) = self.mix {
            self.groups = mix;
        }
        self.remember();
    }

    /// Keeps what is worn as the mixture, unless it is a theme.
    pub fn remember(&mut self) {
        if self.theme().is_none() {
            self.mix = Some(self.groups);
        }
    }

    /// The card, the arc and the time of the mixture.
    pub fn mix_face(&self, windows: Option<Rgb>) -> Option<[Rgb; 3]> {
        let look = Look { groups: self.mix?, ..*self };
        let (ground, time) = (look.card(windows), look.accent(windows));
        let arc = look.pick(Group::Arc, windows).unwrap_or_else(|| {
            // an arc that follows the time is its second step
            let (h, s, _) = hsl(time);
            if lum(ground) > LIGHT { time } else { at(h, s, second(time) - 0.05) }
        });
        Some([ground, arc, time].map(bytes))
    }

    /// Where the lines of hue and of strength stand for what the group wears.
    pub fn lines(&self, group: Group, windows: Option<Rgb>) -> (u16, u8) {
        let wear = self.groups[group as usize];
        if wear.choice == Choice::Own {
            return (wear.hue, wear.strength);
        }
        let (h, s, l) = hsl(self.pick(group, windows).unwrap_or_else(|| self.accent(windows)));
        let part = if s < 0.08 {
            0.0
        } else if group == Group::Ground {
            s / OWN_SAT
        } else {
            (PALE - l) / (PALE - VIVID)
        };
        ((h.round() as u16) % 360, (100.0 * part.clamp(0.0, 1.0)).round() as u8)
    }

    /// Moves a line. Touching the hue or the strength makes the colour one's own, starting from what was worn.
    pub fn slide(&mut self, group: Group, line: Line, value: i32, windows: Option<Rgb>) {
        if line == Line::Glass {
            self.glass = value.clamp(0, i32::from(MAX_GLASS)) as u8;
        } else {
            let (hue, strength) = self.lines(group, windows);
            let wear = &mut self.groups[group as usize];
            if wear.choice != Choice::Own {
                wear.choice = Choice::Own;
                // a grey has no hue to start from
                if strength > 0 {
                    (wear.hue, wear.strength) = (hue, strength);
                } else {
                    wear.strength = OWN[group as usize].1;
                }
            }
            match line {
                Line::Hue => wear.hue = value.clamp(0, i32::from(MAX_HUE)) as u16,
                _ => wear.strength = value.clamp(0, i32::from(MAX_STRENGTH)) as u8,
            }
        }
        self.remember();
    }

    /// Whether the colour of a group is hardly seen on the card.
    pub fn faint(&self, group: Group, windows: Option<Rgb>) -> bool {
        // presets and labels follow a step of the time that is a grey, not the time itself
        let takes_time = matches!(group, Group::Arc | Group::Controls | Group::Hover);
        let colour = self.pick(group, windows).or_else(|| takes_time.then(|| self.accent(windows)));
        match colour {
            Some(c) if group != Group::Ground => contrast(lum(c), lum(self.card(windows))) < FAINT,
            _ => false,
        }
    }

    /// Puts a colour on a group. A new card may hide what stands on it: such a group takes the colour of its own
    /// row that is seen best.
    pub fn wear(&mut self, group: Group, choice: Choice, windows: Option<Rgb>) {
        self.groups[group as usize].choice = choice;
        if group == Group::Ground {
            let card = lum(self.card(windows));
            let far = |c: Colour| contrast(lum(c), card);
            for other in &Group::ALL[1..] {
                if self.pick(*other, windows).is_some_and(|c| far(c) < LOST) {
                    let mut best = 0;
                    for n in 1..READY {
                        if far(unit(other.ready()[n])) > far(unit(other.ready()[best])) {
                            best = n;
                        }
                    }
                    self.groups[*other as usize].choice = Choice::Ready(best as u8);
                }
            }
        }
        self.remember();
    }
}

/// The colour of everything, from the picked ones. The time and the arc are as chosen; only the weaker steps of
/// the time follow the card, keeping on it the contrast that they have on black. A group with a colour of its own
/// has exactly that one; only its weaker signs are a darker shade of it.
pub fn paint(picked: &Picked, glass: u8) -> Palette {
    let glass = glass.min(MAX_GLASS);
    let (solid, top) = (picked.ground, picked.accent);
    let opacity = 1.0 - f64::from(glass) / 100.0;
    let day = lum(solid) > LIGHT;
    let behind = if day { 1.0 - BEHIND } else { BEHIND };
    let seen = solid.map(|v| v * opacity + behind * (1.0 - opacity));
    // how many times lighter than black the card is, over a window and by itself
    let over_window = (lum(seen) + 0.05) / 0.05;
    let by_itself = (lum(solid) + 0.05) / 0.05;
    let base = base();
    let (h, s, _) = hsl(top);
    let white = s < 0.08 && lum(top) > 0.5;
    let high = lum(top) + 0.05;
    let second = second(top);
    // the brightness that a step of brightness `b` on black has on a card `k` times lighter
    let level = |k: f64, b: f64| {
        if day {
            // the same contrast, the other way round
            return if b == base[1] { high - 0.05 } else { (k * 0.05 * 0.05 / b - 0.05).max(0.003) };
        }
        let low = (base[4] * k).min(if white { second / 1.08 } else { 0.62 });
        let dim = 1.5 - 0.3 * f64::from(glass) / f64::from(MAX_GLASS);
        let roof = if white { second } else { second.max((low * dim).min(0.9)) };
        let v = if b < base[4] {
            low * b / base[4]
        } else if b == base[1] {
            second
        } else {
            between(low, roof, base[4], base[1], b)
        };
        v - 0.05
    };
    let grey = |b: f64, i: usize| bytes(vivid(h, s * TINT[i], level(by_itself, b), level(over_window, b)));
    // a black card under the brightest grey: the steps as they are, to the last digit
    let same = bytes(top) == STEPS[0] && over_window == 1.0;
    let steps: [Rgb; 6] = std::array::from_fn(|i| match i {
        _ if same => STEPS[i],
        0 => bytes(top),
        _ => grey(base[i], i),
    });
    let dot = |v: Rgb| if same { v } else { grey(lum(unit(v)) + 0.05, 5) };
    let towards = |c: Colour, part: f64| c.map(|v| v + (if day { 0.0 } else { 1.0 } - v) * part);
    let legible = |c: Colour| bytes(if day { lower(c, over_window * 0.05 / 4.5 - 0.05) } else { lift(c, LEAST) });
    let [p1, p2, p3, p4, p5, p6] = steps;

    // a colour of a group's own and the darker shade of it
    let part = |own: Colour| {
        let (h, s, _) = hsl(own);
        let l = lum(own);
        let low = if day {
            std::array::from_fn(|i| own[i] + (solid[i] - own[i]) * 0.35)
        } else {
            at(h, s, (l * 0.8).min((l * 0.4).max(level(over_window, base[5]))))
        };
        (bytes(own), bytes(low))
    };
    let presets = picked.presets.map(part).map_or(Presets { ink: p3, low: p5 }, |(ink, low)| Presets { ink, low });
    let controls = match picked.controls.map(part) {
        Some((c, low)) => Controls { start: c, nothing: low, pause: c, resume: c, stop: low },
        None => Controls { start: p1, nothing: p6, pause: p3, resume: p2, stop: p5 },
    };
    let labels = match (picked.labels, picked.labels.map(part)) {
        (Some(own), Some((c, low))) => {
            let (h, s, _) = hsl(own);
            let l = lum(own);
            // a muted timer is worth noticing: its sign stands out from the usual level
            let muted = bytes(at(h, s, if day { l * 0.35 } else { (l * 1.8 + 0.02).min(0.95) }));
            Labels { caption: c, time: c, muted, pin: low, dot_on: low, dot: low, dot_busy: c, sign: c, sign_on: c }
        }
        _ => Labels {
            caption: p5,
            time: p4,
            muted: p3,
            pin: p6,
            dot_on: p6,
            dot: dot(DOT),
            dot_busy: dot(DOT_BUSY),
            sign: p3,
            sign_on: p1,
        },
    };

    let inverse = (0..3).map(|i| (top[i] - unit(RED[0])[i]).powi(2)).sum::<f64>().sqrt() < NEAR_RED;
    let end = if inverse { INVERSE } else { RED };
    let (done, done_low) = if day && inverse { (rgb(0x111111), rgb(0x555555)) } else { (end[0], end[1]) };

    let own = lift(top, LEAST);
    let on_dark = if same || bytes(top) == STEPS[0] {
        Tone { ink: rgb(0xffffff), dim: rgb(0xa6a6a6) }
    } else {
        Tone { ink: bytes(own), dim: bytes(at(h, s * 0.4, (lum(own) * 0.7).min(0.38))) }
    };
    let on_light = if s < 0.08 {
        Tone { ink: rgb(0x000000), dim: rgb(0x666666) }
    } else {
        Tone { ink: bytes(at(h, s, 0.03)), dim: bytes(at(h, s * 0.4, 0.133)) }
    };

    Palette {
        ground: bytes(solid),
        glass,
        over: if day { [0; 3] } else { [255; 3] },
        pop: bytes(towards(solid, 18.0 / 255.0)),
        tip: if day { bytes(towards(solid, 0.07)) } else { rgb(0x1a1a1a) },
        ui: legible(top),
        ui_hover: legible(picked.hover.unwrap_or(top)),
        steps,
        hover: picked.hover.map_or(p1, bytes),
        arc: picked.arc.map_or(p2, bytes),
        done,
        done_low,
        done_small: end[0],
        presets,
        controls,
        labels,
        on_dark,
        on_light,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Group = Group::Ground;
    const A: Group = Group::Accent;

    fn choices(look: &Look) -> [Choice; GROUPS] {
        look.groups.map(|w| w.choice)
    }

    #[test]
    fn the_default_is_the_first_column_and_solid() {
        let look = Look::default();
        assert_eq!(look.glass, 0);
        assert_eq!(look.mix, None);
        assert_eq!(choices(&look), [Choice::Ready(0); GROUPS]);
        assert_eq!((look.groups[0].hue, look.groups[0].strength), (210, 60));
        assert_eq!((look.groups[5].hue, look.groups[5].strength), (330, 40));
        assert_eq!(look.theme(), Some(0));
        let p = look.palette(None);
        assert_eq!((p.ground, p.steps[0], p.arc), (rgb(0), rgb(0xdbdbdb), rgb(0x999999)));
        assert_eq!((p.presets.ink, p.controls.start, p.labels.caption), (rgb(0x969696), rgb(0xe0e0e0), rgb(0x9e9e9e)));
    }

    #[test]
    fn the_lists_are_in_the_order_of_the_groups() {
        assert_eq!(Group::Ground.ready()[1], rgb(0xffffff));
        assert_eq!(Group::Accent.ready()[4], rgb(0x22e0ff));
        assert_eq!(Group::Hover.ready()[4], rgb(0x00dbff));
        assert!(!Group::Ground.can_follow() && !Group::Accent.can_follow() && Group::Arc.can_follow());
    }

    #[test]
    fn a_black_card_with_the_brightest_time_gives_the_greys_to_the_digit() {
        let p = paint(&Picked::plain(rgb(0), STEPS[0]), 0);
        assert_eq!(p.steps, STEPS);
        assert_eq!((p.arc, p.hover), (STEPS[1], STEPS[0]));
        assert_eq!((p.labels.dot, p.labels.dot_busy), (DOT, DOT_BUSY));
        assert_eq!((p.pop, p.tip, p.over), (rgb(0x121212), rgb(0x1a1a1a), rgb(0xffffff)));
        assert_eq!((p.done, p.done_low, p.done_small), (RED[0], RED[1], RED[0]));
        assert_eq!(p.on_dark, Tone { ink: rgb(0xffffff), dim: rgb(0xa6a6a6) });
        assert_eq!(p.on_light, Tone { ink: rgb(0), dim: rgb(0x666666) });
    }

    #[test]
    fn a_white_card_turns_the_steps_round_and_a_red_time_ends_in_black_on_it() {
        let p = paint(&Picked::plain(rgb(0xffffff), rgb(0x333333)), 0);
        assert_eq!((p.over, p.glow_rgb()), ([0; 3], [255; 3]));
        assert_eq!(p.over, rgb(0));
        // weaker steps are lighter on white
        assert!(p.steps[5][0] > p.steps[2][0]);
        let p = paint(&Picked::plain(rgb(0xffffff), rgb(0xe0303a)), 0);
        assert_eq!((p.done, p.done_small), (rgb(0x111111), INVERSE[0]));
    }

    #[test]
    fn see_through_is_kept_in_bounds() {
        let p = paint(&Picked::plain(rgb(0), STEPS[0]), 90);
        assert_eq!((p.glass, p.glow(), p.opacity()), (40, 1.0, 0.6));
    }

    #[test]
    fn a_theme_is_one_column_everywhere() {
        let mut look = Look::default();
        look.dress(3);
        assert_eq!((look.theme(), look.circle()), (Some(3), 3));
        assert_eq!(look.mix, None);
        look.wear(Group::Hover, Choice::Same, None);
        assert_eq!((look.theme(), look.circle()), (None, 5));
        assert_eq!(look.mix, Some(look.groups));
    }

    #[test]
    fn the_mixture_comes_back_after_a_theme() {
        let mut look = Look::default();
        look.wear(A, Choice::Ready(2), None);
        let mixed = look.groups;
        look.dress(1);
        assert_eq!(look.mix, Some(mixed));
        look.dress(5);
        assert_eq!(look.groups, mixed);
    }

    #[test]
    fn without_a_mixture_the_last_circle_changes_nothing() {
        let mut look = Look::default();
        look.dress(5);
        assert_eq!(look, Look::default());
    }

    #[test]
    fn the_face_of_the_mixture_is_card_arc_and_time() {
        let mut look = Look::default();
        assert_eq!(look.mix_face(None), None);
        look.wear(A, Choice::Ready(2), None);
        assert_eq!(look.mix_face(None), Some([rgb(0), rgb(0x999999), rgb(0xff58a8)]));
        look.wear(Group::Arc, Choice::Same, None);
        let [_, arc, time] = look.mix_face(None).unwrap();
        assert_ne!(arc, time);
        assert_eq!(arc, look.palette(None).steps[1]);
    }

    #[test]
    fn a_white_card_takes_off_what_it_would_hide() {
        let mut look = Look::default();
        look.wear(G, Choice::Ready(1), None);
        // the pale time and the white hover are not seen on white; the darkest of their rows is
        assert_eq!(look.groups[A as usize].choice, Choice::Ready(1));
        assert_eq!(look.groups[Group::Hover as usize].choice, Choice::Ready(1));
        // grey labels are seen there
        assert_eq!(look.groups[Group::Labels as usize].choice, Choice::Ready(0));
    }

    #[test]
    fn a_colour_without_one_of_its_own_stays_so_on_a_new_card() {
        let mut look = Look::default();
        look.wear(Group::Arc, Choice::Same, None);
        look.wear(G, Choice::Ready(1), None);
        assert_eq!(look.groups[Group::Arc as usize].choice, Choice::Same);
    }

    #[test]
    fn the_lines_stand_where_the_colour_is() {
        let mut look = Look::default();
        // a grey has no strength
        assert_eq!(look.lines(A, None), (0, 0));
        look.wear(A, Choice::Ready(2), None);
        let (hue, strength) = look.lines(A, None);
        assert_eq!(hue, 331);
        assert!(strength > 0);
        look.slide(A, Line::Hue, 100, None);
        let wear = look.groups[A as usize];
        assert_eq!((wear.choice, wear.hue, wear.strength), (Choice::Own, 100, strength));
        assert_eq!(look.lines(A, None), (100, strength));
    }

    #[test]
    fn sliding_from_a_grey_starts_at_the_usual_strength() {
        let mut look = Look::default();
        look.slide(Group::Labels, Line::Hue, 999, None);
        let wear = look.groups[Group::Labels as usize];
        assert_eq!((wear.choice, wear.hue, wear.strength), (Choice::Own, MAX_HUE, 40));
        look.slide(Group::Labels, Line::Glass, 77, None);
        assert_eq!(look.glass, MAX_GLASS);
        assert!(look.mix.is_some());
    }

    #[test]
    fn a_dark_colour_on_a_dark_card_is_faint() {
        let mut look = Look::default();
        assert!(!look.faint(A, None));
        look.wear(Group::Controls, Choice::Ready(1), None);
        assert!(look.faint(Group::Controls, None));
        assert!(!look.faint(G, None));
        // labels that follow the time are a grey step of it, which is always seen
        look.wear(Group::Labels, Choice::Same, None);
        assert!(!look.faint(Group::Labels, None));
    }

    #[test]
    fn windows_gives_its_colour_and_a_dark_card_of_its_hue() {
        let red = Some(rgb(0xd0000c));
        let mut look = Look::default();
        look.groups[G as usize].choice = Choice::Windows;
        look.groups[A as usize].choice = Choice::Windows;
        let p = look.palette(red);
        assert_eq!(p.steps[0], rgb(0xd0000c));
        assert_eq!(p.ground, rgb(0x290a0c));
        // where Windows tells none, the first of the row
        let p = look.palette(None);
        assert_eq!((p.ground, p.steps[0]), (rgb(0), rgb(0xdbdbdb)));
    }
}
