//! Global shortcut: a modifier set and a key, with checks against combinations other programs rely on.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, win: false };
    pub const CTRL: Mods = Mods { ctrl: true, ..Mods::NONE };
    pub const ALT: Mods = Mods { alt: true, ..Mods::NONE };
    pub const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
    pub const WIN: Mods = Mods { win: true, ..Mods::NONE };

    pub fn is_empty(self) -> bool {
        self == Mods::NONE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Code {
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Pause,
    ScrollLock,
    Space,
    Tab,
    /// Function key, 1..=24.
    F(u8),
    /// ASCII uppercase letter, `b'A'..=b'Z'`.
    Letter(u8),
    /// Top-row digit, 0..=9.
    Digit(u8),
    /// Numpad digit, 0..=9.
    Num(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hotkey {
    mods: Mods,
    code: Code,
}

/// What a key press means while recording a new shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    Cancel,
    Clear,
    Key(Hotkey),
}

fn valid_code(code: Code) -> bool {
    match code {
        Code::F(n) => (1..=24).contains(&n),
        Code::Letter(b) => b.is_ascii_uppercase(),
        Code::Digit(n) | Code::Num(n) => n <= 9,
        _ => true,
    }
}

fn allowed_bare(code: Code) -> bool {
    matches!(code, Code::Insert | Code::Pause | Code::ScrollLock | Code::F(1..=24))
}

fn parse_code(s: &str) -> Option<Code> {
    match s {
        "Ins" => Some(Code::Insert),
        "Del" => Some(Code::Delete),
        "Home" => Some(Code::Home),
        "End" => Some(Code::End),
        "PgUp" => Some(Code::PageUp),
        "PgDn" => Some(Code::PageDown),
        "Pause" => Some(Code::Pause),
        "ScrLk" => Some(Code::ScrollLock),
        "Space" => Some(Code::Space),
        "Tab" => Some(Code::Tab),
        _ => {
            // the letter F alone is no function key
            if let Some(rest) = s.strip_prefix('F').filter(|r| !r.is_empty()) {
                return rest.parse::<u8>().ok().filter(|n| (1..=24).contains(n)).map(Code::F);
            }
            if let Some(rest) = s.strip_prefix("Num") {
                let [b] = rest.as_bytes() else { return None };
                return b.is_ascii_digit().then(|| Code::Num(b - b'0'));
            }
            let [b] = s.as_bytes() else { return None };
            if b.is_ascii_uppercase() {
                Some(Code::Letter(*b))
            } else if b.is_ascii_digit() {
                Some(Code::Digit(b - b'0'))
            } else {
                None
            }
        }
    }
}

impl Hotkey {
    pub fn new(mods: Mods, code: Code) -> Option<Hotkey> {
        if !valid_code(code) {
            return None;
        }
        // Without Ctrl, Alt or Win (Shift alone does not count), only keys ordinary typing leaves alone.
        if !mods.ctrl && !mods.alt && !mods.win && !allowed_bare(code) {
            return None;
        }
        if mods == Mods::ALT && matches!(code, Code::F(4) | Code::Tab | Code::Space) {
            return None;
        }
        if mods == Mods::CTRL && matches!(code, Code::Letter(b'A' | b'C' | b'S' | b'V' | b'X' | b'Y' | b'Z')) {
            return None;
        }
        Some(Hotkey { mods, code })
    }

    pub fn mods(self) -> Mods {
        self.mods
    }

    pub fn code(self) -> Code {
        self.code
    }

    pub fn label(self) -> String {
        let mut out = String::new();
        for (on, name) in [(self.mods.ctrl, "Ctrl"), (self.mods.alt, "Alt"), (self.mods.shift, "Shift"), (self.mods.win, "Win")] {
            if on {
                out.push_str(name);
                out.push('+');
            }
        }
        match self.code {
            Code::Insert => out.push_str("Ins"),
            Code::Delete => out.push_str("Del"),
            Code::Home => out.push_str("Home"),
            Code::End => out.push_str("End"),
            Code::PageUp => out.push_str("PgUp"),
            Code::PageDown => out.push_str("PgDn"),
            Code::Pause => out.push_str("Pause"),
            Code::ScrollLock => out.push_str("ScrLk"),
            Code::Space => out.push_str("Space"),
            Code::Tab => out.push_str("Tab"),
            Code::F(n) => {
                out.push('F');
                out.push_str(&n.to_string());
            }
            Code::Letter(b) => out.push(b as char),
            Code::Digit(n) => out.push((b'0' + n) as char),
            Code::Num(n) => {
                out.push_str("Num");
                out.push((b'0' + n) as char);
            }
        }
        out
    }

    pub fn parse(s: &str) -> Option<Hotkey> {
        let mut mods = Mods::NONE;
        let mut parts = s.split('+');
        let last = parts.next_back()?;
        let mut rank = 0u8;
        for part in parts {
            let next = match part {
                "Ctrl" => {
                    mods.ctrl = true;
                    1
                }
                "Alt" => {
                    mods.alt = true;
                    2
                }
                "Shift" => {
                    mods.shift = true;
                    3
                }
                "Win" => {
                    mods.win = true;
                    4
                }
                _ => return None,
            };
            if next <= rank {
                return None;
            }
            rank = next;
        }
        let code = parse_code(last)?;
        let key = Hotkey::new(mods, code)?;
        (key.label() == s).then_some(key)
    }
}

impl Default for Hotkey {
    fn default() -> Hotkey {
        Hotkey { mods: Mods::NONE, code: Code::Insert }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_codes() -> Vec<Code> {
        let mut codes = vec![
            Code::Insert,
            Code::Delete,
            Code::Home,
            Code::End,
            Code::PageUp,
            Code::PageDown,
            Code::Pause,
            Code::ScrollLock,
            Code::Space,
            Code::Tab,
        ];
        codes.extend((1..=24).map(Code::F));
        codes.extend((b'A'..=b'Z').map(Code::Letter));
        codes.extend((0..=9).map(Code::Digit));
        codes.extend((0..=9).map(Code::Num));
        codes
    }

    #[test]
    fn default_is_bare_insert() {
        let d = Hotkey::default();
        assert_eq!((d.mods(), d.code(), d.label().as_str()), (Mods::NONE, Code::Insert, "Ins"));
        assert_eq!(Hotkey::parse("Ins"), Some(d));
    }

    #[test]
    fn every_allowed_code_round_trips_through_label_and_parse() {
        let all_mods = Mods { ctrl: true, alt: true, shift: true, win: true };
        for code in all_codes() {
            let h = Hotkey::new(all_mods, code).expect("all modifiers allow every code");
            let text = h.label();
            assert_eq!(Hotkey::parse(&text), Some(h), "{text}");
            if allowed_bare(code) {
                for m in [Mods::NONE, Mods::SHIFT] {
                    let h = Hotkey::new(m, code).expect("allowed bare or with Shift");
                    assert_eq!(Hotkey::parse(&h.label()), Some(h));
                }
            }
        }
        let sample = Hotkey::new(all_mods, Code::Letter(b'T')).unwrap();
        assert_eq!(sample.label(), "Ctrl+Alt+Shift+Win+T");
        assert_eq!(Hotkey::new(Mods::CTRL, Code::Num(1)).unwrap().label(), "Ctrl+Num1");
        assert_eq!(Hotkey::new(Mods::NONE, Code::ScrollLock).unwrap().label(), "ScrLk");
        assert_eq!(Hotkey::new(Mods::CTRL, Code::PageUp).unwrap().label(), "Ctrl+PgUp");
        assert_eq!(Hotkey::new(Mods::CTRL, Code::PageDown).unwrap().label(), "Ctrl+PgDn");
    }

    #[test]
    fn dangerous_or_bare_typing_keys_are_refused() {
        for m in [Mods::NONE, Mods::SHIFT] {
            for code in [
                Code::Delete,
                Code::Home,
                Code::End,
                Code::PageUp,
                Code::PageDown,
                Code::Space,
                Code::Tab,
                Code::Letter(b'T'),
                Code::Digit(1),
                Code::Num(1),
            ] {
                assert_eq!(Hotkey::new(m, code), None, "{m:?} {code:?}");
            }
        }
        for code in [Code::F(4), Code::Tab, Code::Space] {
            assert_eq!(Hotkey::new(Mods::ALT, code), None, "Alt+{code:?}");
            assert!(Hotkey::new(Mods { ctrl: true, alt: true, ..Mods::NONE }, code).is_some());
        }
        for b in *b"ACSVXYZ" {
            assert_eq!(Hotkey::new(Mods::CTRL, Code::Letter(b)), None, "Ctrl+{}", b as char);
            assert!(Hotkey::new(Mods { ctrl: true, shift: true, ..Mods::NONE }, Code::Letter(b)).is_some());
        }
        assert!(Hotkey::new(Mods::CTRL, Code::Letter(b'T')).is_some());
        assert_eq!(Hotkey::new(Mods::CTRL, Code::F(0)), None);
        assert_eq!(Hotkey::new(Mods::CTRL, Code::F(25)), None);
        assert_eq!(Hotkey::new(Mods::CTRL, Code::Letter(b'a')), None);
        assert_eq!(Hotkey::new(Mods::CTRL, Code::Digit(10)), None);
        assert_eq!(Hotkey::new(Mods::CTRL, Code::Num(10)), None);
    }

    #[test]
    fn parse_is_the_exact_inverse_of_label() {
        for bad in ["", "off", "Ctrl+", "+T", "Alt+Ctrl+T", "Ctrl+Ctrl+T", "ctrl+T", "Ctrl+t", "F01", "F0", "F25", "Num10", "Alt+F4", "Ctrl+C", "Space", "Shift+A"] {
            assert_eq!(Hotkey::parse(bad), None, "{bad}");
        }
    }
}
