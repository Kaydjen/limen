//! The state file: what is kept between runs, as `key = value` lines.

use crate::consts::*;
use crate::core::{Countdown, Kind};
use crate::geometry::{Anchor, Edge, Place};
use crate::hotkey::Hotkey;
use crate::look::{self, Choice, GROUPS, Look, Outfit, Wear};

const DAY_MS: i64 = 86_400_000;
/// Upper bound for durations read from a file.
const MAX_TOTAL_MS: i64 = 7 * DAY_MS;

#[derive(Clone, Debug, PartialEq)]
pub struct SavedCd {
    pub kind: Kind,
    pub base: i64,
    pub total_ms: i64,
    pub left_ms: i64,
    /// Wall time in ms since 1970.
    pub deadline_wall: i64,
    pub ended_wall: i64,
    pub ack: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub place: Place,
    pub pinned: bool,
    pub vol: [i64; 2],
    pub muted: [bool; 2],
    pub armed: [i64; 2],
    pub cd: [SavedCd; 2],
    pub nonstop: [bool; 2],
    pub games_once: bool,
    /// The three presets in seconds, shared by both countdowns.
    pub presets: [i64; 3],
    pub look: Look,
    pub hotkey: Option<Hotkey>,
}

impl SavedCd {
    fn idle(armed: i64) -> SavedCd {
        SavedCd { kind: Kind::Idle, base: armed, total_ms: armed * 1000, left_ms: 0, deadline_wall: 0, ended_wall: 0, ack: false }
    }
}

impl Default for Saved {
    fn default() -> Saved {
        Saved {
            place: Place::default(),
            pinned: false,
            vol: [VOLUME_DEF; 2],
            muted: [false; 2],
            armed: [DEF_MAIN_SECS, DEF_SECOND_SECS],
            cd: [SavedCd::idle(DEF_MAIN_SECS), SavedCd::idle(DEF_SECOND_SECS)],
            nonstop: [false; 2],
            games_once: true,
            presets: PRESETS_DEF,
            look: Look::default(),
            hotkey: Some(Hotkey::default()),
        }
    }
}

const NAMES: [&str; 2] = ["main", "second"];
/// The groups of the look in the order of `Group::ALL`.
const GROUP_NAMES: [&str; GROUPS] = ["panel", "time", "running", "presets", "controls", "labels", "hover"];
const LOOK: &str = "look_";
const MIX: &str = "look_mix_";
const OWN: &str = "_own";

fn edge_name(e: Edge) -> &'static str {
    match e {
        Edge::Bottom => "bottom",
        Edge::Top => "top",
        Edge::Left => "left",
        Edge::Right => "right",
    }
}

fn anchor_name(a: Anchor) -> &'static str {
    match a {
        Anchor::Start => "start",
        Anchor::Center => "center",
        Anchor::End => "end",
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Idle => "idle",
        Kind::Running => "running",
        Kind::Paused => "paused",
        Kind::Finished => "finished",
    }
}

fn parse_edge(v: &str) -> Option<Edge> {
    [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right].into_iter().find(|e| edge_name(*e) == v)
}

fn parse_anchor(v: &str) -> Option<Anchor> {
    [Anchor::Start, Anchor::Center, Anchor::End].into_iter().find(|a| anchor_name(*a) == v)
}

fn parse_kind(v: &str) -> Option<Kind> {
    [Kind::Idle, Kind::Running, Kind::Paused, Kind::Finished].into_iter().find(|k| kind_name(*k) == v)
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_int(v: &str, lo: i64, hi: i64) -> Option<i64> {
    v.parse::<i64>().ok().map(|n| n.clamp(lo, hi))
}

/// Three times of 1 to `MAX_SECS` seconds; anything else is broken as a whole.
fn parse_presets(v: &str) -> Option<[i64; 3]> {
    let all: Option<Vec<i64>> = v.split(',').map(|n| n.trim().parse().ok().filter(|n| (1..=MAX_SECS).contains(n))).collect();
    all?.try_into().ok()
}

fn choice_name(c: Choice) -> String {
    match c {
        Choice::Ready(n) => format!("ready:{n}"),
        Choice::Windows => "windows".into(),
        Choice::Own => "own".into(),
        Choice::Same => "same".into(),
    }
}

fn parse_choice(v: &str, group: usize) -> Option<Choice> {
    match v {
        "windows" => Some(Choice::Windows),
        "own" => Some(Choice::Own),
        "same" => look::Group::ALL[group].can_follow().then_some(Choice::Same),
        _ => v.strip_prefix("ready:")?.parse().ok().filter(|&n| usize::from(n) < look::READY).map(Choice::Ready),
    }
}

/// Hue and strength of a group's own colour.
fn parse_own(v: &str) -> Option<(u16, u8)> {
    let (hue, strength) = v.split_once(',')?;
    let hue = hue.trim().parse().ok().filter(|&h| h <= look::MAX_HUE)?;
    let strength = strength.trim().parse().ok().filter(|&s| s <= look::MAX_STRENGTH)?;
    Some((hue, strength))
}

/// The mixture is taken only whole: every line of every group, and no theme.
fn parse_mix(text: &str) -> Option<Outfit> {
    let mut choices = [None; GROUPS];
    let mut owns = [None; GROUPS];
    for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
        let Some(name) = k.trim().strip_prefix(MIX) else { continue };
        let (name, own) = name.strip_suffix(OWN).map_or((name, false), |n| (n, true));
        let Some(i) = GROUP_NAMES.iter().position(|x| *x == name) else { continue };
        if own {
            owns[i] = parse_own(v.trim());
        } else {
            choices[i] = parse_choice(v.trim(), i);
        }
    }
    let mut mix = Look::default().groups;
    for (i, w) in mix.iter_mut().enumerate() {
        let (hue, strength) = owns[i]?;
        *w = Wear { choice: choices[i]?, hue, strength };
    }
    Look { groups: mix, ..Look::default() }.theme().is_none().then_some(mix)
}

impl Saved {
    pub fn to_text(&self) -> String {
        let mut t = String::new();
        let mut line = |k: &str, v: String| t.push_str(&format!("{k} = {v}\n"));
        line("edge", edge_name(self.place.edge).into());
        line("anchor", anchor_name(self.place.anchor).into());
        line("offset", self.place.offset.to_string());
        line("pinned", self.pinned.to_string());
        line("games_once", self.games_once.to_string());
        line("hotkey", self.hotkey.map_or_else(|| "off".into(), Hotkey::label));
        line("presets", self.presets.map(|p| p.to_string()).join(","));
        line(&format!("{LOOK}glass"), self.look.glass.to_string());
        let outfits = [(LOOK, Some(&self.look.groups)), (MIX, self.look.mix.as_ref())];
        for (prefix, outfit) in outfits {
            for (name, w) in GROUP_NAMES.iter().zip(outfit.into_iter().flatten()) {
                line(&format!("{prefix}{name}"), choice_name(w.choice));
                line(&format!("{prefix}{name}{OWN}"), format!("{},{}", w.hue, w.strength));
            }
        }
        for i in 0..2 {
            let n = NAMES[i];
            let c = &self.cd[i];
            line(&format!("{n}_volume"), self.vol[i].to_string());
            line(&format!("{n}_muted"), self.muted[i].to_string());
            line(&format!("{n}_nonstop"), self.nonstop[i].to_string());
            line(&format!("{n}_armed"), self.armed[i].to_string());
            line(&format!("{n}_kind"), kind_name(c.kind).into());
            line(&format!("{n}_base"), c.base.to_string());
            line(&format!("{n}_total_ms"), c.total_ms.to_string());
            line(&format!("{n}_left_ms"), c.left_ms.to_string());
            line(&format!("{n}_deadline"), c.deadline_wall.to_string());
            line(&format!("{n}_ended_at"), c.ended_wall.to_string());
            line(&format!("{n}_ack"), c.ack.to_string());
        }
        t
    }

    /// Never fails: an unknown key or a broken value is ignored and the default stays.
    pub fn from_text(text: &str) -> Saved {
        let mut s = Saved::default();
        for raw in text.lines() {
            if let Some((k, v)) = raw.split_once('=') {
                s.set(k.trim(), v.trim());
            }
        }
        s.look.mix = parse_mix(text);
        for i in 0..2 {
            if s.cd[i].base < 1 {
                s.cd[i].base = s.armed[i];
            }
        }
        s
    }

    fn set(&mut self, key: &str, v: &str) {
        match key {
            "edge" => self.place.edge = parse_edge(v).unwrap_or(self.place.edge),
            "anchor" => self.place.anchor = parse_anchor(v).unwrap_or(self.place.anchor),
            "offset" => {
                if let Some(o) = v.parse::<f32>().ok().filter(|o| o.is_finite()) {
                    self.place.offset = o.clamp(0.0, 20_000.0);
                }
            }
            "pinned" => self.pinned = parse_bool(v).unwrap_or(self.pinned),
            "games_once" => self.games_once = parse_bool(v).unwrap_or(self.games_once),
            "hotkey" => self.hotkey = (v != "off").then(|| Hotkey::parse(v).unwrap_or_default()),
            "presets" => self.presets = parse_presets(v).unwrap_or(PRESETS_DEF),
            "look_glass" => self.look.glass = v.parse().ok().filter(|&n| n <= look::MAX_GLASS).unwrap_or(0),
            _ if key.starts_with(LOOK) => self.set_look(&key[LOOK.len()..], v),
            _ => {
                let named = key.split_once('_').and_then(|(n, f)| NAMES.iter().position(|x| *x == n).map(|i| (i, f)));
                if let Some((i, field)) = named {
                    self.set_countdown(i, field, v);
                }
            }
        }
    }

    /// One line of what is worn; the lines of the mixture are read apart, as one.
    fn set_look(&mut self, key: &str, v: &str) {
        let (name, own) = key.strip_suffix(OWN).map_or((key, false), |n| (n, true));
        let Some(i) = GROUP_NAMES.iter().position(|x| *x == name) else { return };
        let fresh = Look::default().groups[i];
        let w = &mut self.look.groups[i];
        if own {
            (w.hue, w.strength) = parse_own(v).unwrap_or((fresh.hue, fresh.strength));
        } else {
            w.choice = parse_choice(v, i).unwrap_or(fresh.choice);
        }
    }

    fn set_countdown(&mut self, i: usize, field: &str, v: &str) {
        let c = &mut self.cd[i];
        match field {
            "volume" => self.vol[i] = parse_int(v, 0, 100).unwrap_or(self.vol[i]),
            "muted" => self.muted[i] = parse_bool(v).unwrap_or(self.muted[i]),
            "nonstop" => self.nonstop[i] = parse_bool(v).unwrap_or(self.nonstop[i]),
            "armed" => self.armed[i] = parse_int(v, 0, MAX_SECS).unwrap_or(self.armed[i]),
            "kind" => c.kind = parse_kind(v).unwrap_or(c.kind),
            "base" => c.base = parse_int(v, 0, MAX_SECS).unwrap_or(c.base),
            "total_ms" => c.total_ms = parse_int(v, 0, MAX_TOTAL_MS).unwrap_or(c.total_ms),
            "left_ms" => c.left_ms = parse_int(v, 0, MAX_TOTAL_MS).unwrap_or(c.left_ms),
            "deadline" => c.deadline_wall = parse_int(v, 0, i64::MAX / 4).unwrap_or(c.deadline_wall),
            "ended_at" => c.ended_wall = parse_int(v, 0, i64::MAX / 4).unwrap_or(c.ended_wall),
            "ack" => c.ack = parse_bool(v).unwrap_or(c.ack),
            _ => {}
        }
    }
}

/// The countdown as it was saved, on the monotonic clock. Also tells whether it ended while the app was off.
pub(super) fn load_countdown(armed: i64, sc: &SavedCd, now: i64, wall_ms: i64) -> (Countdown, bool) {
    let mut c = Countdown::idle(armed);
    c.base = sc.base;
    c.total_ms = sc.total_ms;
    c.ack = sc.ack;
    match sc.kind {
        Kind::Running if sc.deadline_wall > wall_ms => {
            c.kind = Kind::Running;
            // a clock that is behind must not give more time than was set
            let most = if sc.total_ms > 0 { sc.total_ms } else { i64::MAX };
            c.deadline = now + (sc.deadline_wall - wall_ms).min(most);
        }
        Kind::Running if sc.deadline_wall > 0 => {
            c.kind = Kind::Finished;
            c.ack = false;
            c.ended_at = now - (wall_ms - sc.deadline_wall);
            return (c, true);
        }
        Kind::Paused if sc.left_ms > 0 => {
            c.kind = Kind::Paused;
            c.left_ms = sc.left_ms;
        }
        Kind::Finished => {
            c.kind = Kind::Finished;
            c.ended_at = now - (wall_ms - sc.ended_wall).max(0);
        }
        _ => {}
    }
    (c, false)
}

pub(super) fn save_countdown(c: &Countdown, now: i64, wall_ms: i64) -> SavedCd {
    let wall = |t: i64| (wall_ms + (t - now)).max(0);
    SavedCd {
        kind: c.kind,
        base: c.base,
        total_ms: c.total_ms,
        left_ms: c.left_ms,
        deadline_wall: if c.kind == Kind::Running { wall(c.deadline) } else { 0 },
        ended_wall: if c.kind == Kind::Finished { wall(c.ended_at) } else { 0 },
        ack: c.ack,
    }
}
