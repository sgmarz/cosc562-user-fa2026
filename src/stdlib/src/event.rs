//! # Input Events (Keyboard and Mouse)
//! ## Authors
//! * © Stephen Marz - 10 August 2026

use core::slice::{from_raw_parts, from_raw_parts_mut};

/// # Event types for the [`InputEvent::etype`] field.
pub mod event_types {
    pub const ET_SYN: u16 = 0;
    pub const ET_KEY: u16 = 1;
    pub const ET_REL: u16 = 2;
    pub const ET_ABS: u16 = 3;
}

/// # Event codes for the [`InputEvent::code`] field.
pub mod event_codes {
    pub const EC_ABS_X: u16 = 0;
    pub const EC_ABS_Y: u16 = 1;
    pub const EC_ABS_Z: u16 = 2;

    pub const EC_REL_X: u16 = 0;
    pub const EC_REL_Y: u16 = 1;
    pub const EC_REL_Z: u16 = 2;
}

/// # Event values for the [`InputEvent::value`] field.
pub mod event_values {
    pub const KEY_RELEASED: u32 = 0;
    pub const KEY_PRESSED: u32 = 1;
    pub const KEY_REPEAT: u32 = 2;
}

/// # Event key codes for the [`InputEvent::code`] field.
pub mod event_key_codes {
    pub const KEY_RESERVED: u16 = 0;
    pub const KEY_ESC: u16 = 1;
    pub const KEY_1: u16 = 2;
    pub const KEY_2: u16 = 3;
    pub const KEY_3: u16 = 4;
    pub const KEY_4: u16 = 5;
    pub const KEY_5: u16 = 6;
    pub const KEY_6: u16 = 7;
    pub const KEY_7: u16 = 8;
    pub const KEY_8: u16 = 9;
    pub const KEY_9: u16 = 10;
    pub const KEY_0: u16 = 11;
    pub const KEY_MINUS: u16 = 12;
    pub const KEY_EQUAL: u16 = 13;
    pub const KEY_BACKSPACE: u16 = 14;
    pub const KEY_TAB: u16 = 15;
    pub const KEY_Q: u16 = 16;
    pub const KEY_W: u16 = 17;
    pub const KEY_E: u16 = 18;
    pub const KEY_R: u16 = 19;
    pub const KEY_T: u16 = 20;
    pub const KEY_Y: u16 = 21;
    pub const KEY_U: u16 = 22;
    pub const KEY_I: u16 = 23;
    pub const KEY_O: u16 = 24;
    pub const KEY_P: u16 = 25;
    pub const KEY_LEFTBRACE: u16 = 26;
    pub const KEY_RIGHTBRACE: u16 = 27;
    pub const KEY_ENTER: u16 = 28;
    pub const KEY_LEFTCTRL: u16 = 29;
    pub const KEY_A: u16 = 30;
    pub const KEY_S: u16 = 31;
    pub const KEY_D: u16 = 32;
    pub const KEY_F: u16 = 33;
    pub const KEY_G: u16 = 34;
    pub const KEY_H: u16 = 35;
    pub const KEY_J: u16 = 36;
    pub const KEY_K: u16 = 37;
    pub const KEY_L: u16 = 38;
    pub const KEY_SEMICOLON: u16 = 39;
    pub const KEY_APOSTROPHE: u16 = 40;
    pub const KEY_GRAVE: u16 = 41;
    pub const KEY_LEFTSHIFT: u16 = 42;
    pub const KEY_BACKSLASH: u16 = 43;
    pub const KEY_Z: u16 = 44;
    pub const KEY_X: u16 = 45;
    pub const KEY_C: u16 = 46;
    pub const KEY_V: u16 = 47;
    pub const KEY_B: u16 = 48;
    pub const KEY_N: u16 = 49;
    pub const KEY_M: u16 = 50;
    pub const KEY_COMMA: u16 = 51;
    pub const KEY_DOT: u16 = 52;
    pub const KEY_SLASH: u16 = 53;
    pub const KEY_RIGHTSHIFT: u16 = 54;
    pub const KEY_KPASTERISK: u16 = 55;
    pub const KEY_LEFTALT: u16 = 56;
    pub const KEY_SPACE: u16 = 57;
    pub const KEY_CAPSLOCK: u16 = 58;
    pub const KEY_F1: u16 = 59;
    pub const KEY_F2: u16 = 60;
    pub const KEY_F3: u16 = 61;
    pub const KEY_F4: u16 = 62;
    pub const KEY_F5: u16 = 63;
    pub const KEY_F6: u16 = 64;
    pub const KEY_F7: u16 = 65;
    pub const KEY_F8: u16 = 66;
    pub const KEY_F9: u16 = 67;
    pub const KEY_F10: u16 = 68;
    pub const KEY_NUMLOCK: u16 = 69;
    pub const KEY_SCROLLLOCK: u16 = 70;
}

/// # An input event
#[repr(C)]
#[derive(Clone, Default)]
pub struct InputEvent {
    /// The event type, codes in [`event_types`]
    pub etype: u16,
    /// The event code, codes in [`event_codes`]
    pub code: u16,
    /// The event value. For keys (0 = released, 1 = pressed, 2 = repeat).
    pub value: u32,
}
impl InputEvent {
    pub fn new(etype: u16, code: u16, value: u32) -> Self {
        Self { etype, code, value }
    }
    pub fn to_bytes(&self) -> [u8; 8] {
        let ptr = self as *const InputEvent as *const u8;
        let slice = unsafe { from_raw_parts(ptr, size_of::<InputEvent>()) };
        let mut ret = [0_u8; 8];
        ret.copy_from_slice(slice);
        ret
    }
    pub fn as_bytes(&self) -> &[u8] {
        let ptr = self as *const InputEvent as *const u8;
        unsafe { from_raw_parts(ptr, size_of::<InputEvent>()) }
    }
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        let ptr = self as *mut InputEvent as *mut u8;
        unsafe { from_raw_parts_mut(ptr, size_of::<InputEvent>()) }
    }
    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        let ptr = &raw const bytes as *const InputEvent;
        unsafe { (*ptr).clone() }
    }
    pub fn as_u8(&self, shift: bool) -> Option<u8> {
        if self.etype != event_types::ET_KEY {
            return None;
        }
        event_code_to_char(self.code).map(|x| {
            if shift {
                x.to_ascii_uppercase()
            } else {
                x.to_ascii_lowercase()
            }
        })
    }
}

fn event_code_to_char(value: u16) -> Option<u8> {
    use event_key_codes as kcode;
    let key = match value {
        // Numbers
        kcode::KEY_0 => b'0',
        kcode::KEY_1 => b'1',
        kcode::KEY_2 => b'2',
        kcode::KEY_3 => b'3',
        kcode::KEY_4 => b'4',
        kcode::KEY_5 => b'5',
        kcode::KEY_6 => b'6',
        kcode::KEY_7 => b'7',
        kcode::KEY_8 => b'8',
        kcode::KEY_9 => b'9',
        // Characters
        kcode::KEY_A => b'a',
        kcode::KEY_B => b'b',
        kcode::KEY_C => b'c',
        kcode::KEY_D => b'd',
        kcode::KEY_E => b'e',
        kcode::KEY_F => b'f',
        kcode::KEY_G => b'g',
        kcode::KEY_H => b'h',
        kcode::KEY_I => b'i',
        kcode::KEY_J => b'j',
        kcode::KEY_K => b'k',
        kcode::KEY_L => b'l',
        kcode::KEY_M => b'm',
        kcode::KEY_N => b'n',
        kcode::KEY_O => b'o',
        kcode::KEY_P => b'p',
        kcode::KEY_Q => b'q',
        kcode::KEY_R => b'r',
        kcode::KEY_S => b's',
        kcode::KEY_T => b't',
        kcode::KEY_U => b'u',
        kcode::KEY_V => b'v',
        kcode::KEY_W => b'w',
        kcode::KEY_X => b'x',
        kcode::KEY_Y => b'y',
        kcode::KEY_Z => b'z',
        // Other keys
        kcode::KEY_SPACE => b' ',
        kcode::KEY_EQUAL => b'=',
        kcode::KEY_MINUS => b'-',
        kcode::KEY_COMMA => b',',
        kcode::KEY_BACKSLASH => b'\\',
        kcode::KEY_APOSTROPHE => b'\'',
        kcode::KEY_DOT => b'.',
        kcode::KEY_SLASH => b'/',
        kcode::KEY_LEFTBRACE => b'{',
        kcode::KEY_RIGHTBRACE => b'}',
        kcode::KEY_SEMICOLON => b';',
        kcode::KEY_BACKSPACE => 8,
        kcode::KEY_ENTER => b'\n',
        // All other keys return `None`
        _ => {
            return None;
        }
    };
    Some(key)
}
