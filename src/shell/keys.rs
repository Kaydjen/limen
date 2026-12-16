//! Keys of the typing state turned into the app's keys.

use crate::picker::Key;

/// VK codes used by the typing state.
const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;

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
}
