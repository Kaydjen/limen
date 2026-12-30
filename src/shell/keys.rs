//! Keys of the typing state and shortcut recording turned into the app's keys.

use crate::hotkey::{Code, Hotkey, Mods, Record};
use crate::picker::Key;

/// VK codes used by the typing state and shortcut recording.
const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_PAUSE: u32 = 0x13;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_INSERT: u32 = 0x2D;
const VK_DELETE: u32 = 0x2E;
const VK_NUMPAD0: u32 = 0x60;
const VK_F1: u32 = 0x70;
const VK_SCROLL: u32 = 0x91;

/// Typed characters: digits (also from the numpad, which sends characters while NumLock is on),
/// the colon and the space.
pub fn from_char(ch: char) -> Option<Key> {
    match ch {
        '0'..='9' => Some(Key::Digit(ch as u8 - b'0')),
        ':' => Some(Key::Colon),
        ' ' => Some(Key::Space),
        _ => None,
    }
}

/// Keys that send no character.
pub fn from_vk(vk: u32, shift: bool) -> Option<Key> {
    match vk {
        VK_BACK => Some(Key::Backspace),
        VK_TAB if shift => Some(Key::ShiftTab),
        VK_TAB => Some(Key::Tab),
        VK_RETURN => Some(Key::Enter),
        VK_ESCAPE => Some(Key::Escape),
        VK_LEFT => Some(Key::Left),
        VK_UP => Some(Key::Up),
        VK_RIGHT => Some(Key::Right),
        VK_DOWN => Some(Key::Down),
        _ => None,
    }
}

fn code_from_vk(vk: u32) -> Option<Code> {
    match vk {
        VK_INSERT => Some(Code::Insert),
        VK_DELETE => Some(Code::Delete),
        VK_HOME => Some(Code::Home),
        VK_END => Some(Code::End),
        VK_PRIOR => Some(Code::PageUp),
        VK_NEXT => Some(Code::PageDown),
        VK_PAUSE => Some(Code::Pause),
        VK_SCROLL => Some(Code::ScrollLock),
        VK_SPACE => Some(Code::Space),
        VK_TAB => Some(Code::Tab),
        VK_F1..=0x87 => Some(Code::F((vk - VK_F1 + 1) as u8)),
        0x41..=0x5A => Some(Code::Letter(vk as u8)),
        0x30..=0x39 => Some(Code::Digit((vk - 0x30) as u8)),
        VK_NUMPAD0..=0x69 => Some(Code::Num((vk - VK_NUMPAD0) as u8)),
        _ => None,
    }
}

/// What a pressed key means while recording a shortcut; `None` = a modifier alone or a refused key.
pub fn record(vk: u32, mods: Mods) -> Option<Record> {
    if mods.is_empty() {
        match vk {
            VK_ESCAPE => return Some(Record::Cancel),
            VK_BACK => return Some(Record::Clear),
            _ => {}
        }
    }
    Hotkey::new(mods, code_from_vk(vk)?).map(Record::Key)
}

/// Modifiers and virtual-key code for `RegisterHotKey`.
pub fn hotkey_vk(key: &Hotkey) -> (Mods, u32) {
    let vk = match key.code() {
        Code::Insert => VK_INSERT,
        Code::Delete => VK_DELETE,
        Code::Home => VK_HOME,
        Code::End => VK_END,
        Code::PageUp => VK_PRIOR,
        Code::PageDown => VK_NEXT,
        Code::Pause => VK_PAUSE,
        Code::ScrollLock => VK_SCROLL,
        Code::Space => VK_SPACE,
        Code::Tab => VK_TAB,
        Code::F(n) => VK_F1 + u32::from(n - 1),
        Code::Letter(b) => u32::from(b),
        Code::Digit(n) => 0x30 + u32::from(n),
        Code::Num(n) => VK_NUMPAD0 + u32::from(n),
    };
    (key.mods(), vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_map_to_digits_colon_and_space() {
        assert_eq!(from_char('0'), Some(Key::Digit(0)));
        assert_eq!(from_char('7'), Some(Key::Digit(7)));
        assert_eq!(from_char(':'), Some(Key::Colon));
        assert_eq!(from_char(' '), Some(Key::Space));
        assert_eq!(from_char('a'), None);
        assert_eq!(from_char('\u{661}'), None);
    }

    #[test]
    fn named_keys_map_and_tab_follows_shift() {
        assert_eq!(from_vk(0x09, false), Some(Key::Tab));
        assert_eq!(from_vk(0x09, true), Some(Key::ShiftTab));
        assert_eq!(from_vk(0x08, false), Some(Key::Backspace));
        assert_eq!(from_vk(0x0D, false), Some(Key::Enter));
        assert_eq!(from_vk(0x1B, false), Some(Key::Escape));
        assert_eq!(from_vk(0x25, false), Some(Key::Left));
        assert_eq!(from_vk(0x28, false), Some(Key::Down));
        assert_eq!(from_vk(0x41, false), None);
        assert_eq!(from_vk(0x60, false), None, "numpad digits arrive as characters");
    }

    #[test]
    fn hotkey_vk_and_record_agree_for_every_code() {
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
        let mods = Mods { ctrl: true, alt: true, shift: true, win: false };
        for code in codes {
            let h = Hotkey::new(mods, code).unwrap();
            let (m, vk) = hotkey_vk(&h);
            assert_eq!(m, mods);
            assert_eq!(record(vk, m), Some(Record::Key(h)), "{code:?}");
        }
        assert_eq!(record(VK_ESCAPE, Mods::NONE), Some(Record::Cancel));
        assert_eq!(record(VK_ESCAPE, Mods::CTRL), None);
        assert_eq!(record(VK_BACK, Mods::NONE), Some(Record::Clear));
        assert_eq!(record(VK_BACK, Mods::ALT), None);
        // modifiers alone and refused combinations keep recording going
        for vk in [0x10, 0x11, 0x12, 0x5B, 0x5C] {
            assert_eq!(record(vk, Mods::CTRL), None);
        }
        assert_eq!(record(0x41, Mods::NONE), None);
        assert_eq!(record(0x43, Mods::CTRL), None);
        assert_eq!(record(VK_F1 + 3, Mods::ALT), None);
    }
}
