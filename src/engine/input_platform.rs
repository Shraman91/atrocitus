//! Platform-specific keyboard polling isolated from core input logic.
//! This is the only module in Atrocitus permitted to call OS key-state FFI.

use super::input::VirtualKey;

#[cfg(target_os = "windows")]
pub(super) fn is_key_physically_down(key: VirtualKey) -> Option<bool> {
    unsafe extern "system" {
        fn GetAsyncKeyState(vKey: i32) -> i16;
    }
    let vk = match key {
        VirtualKey::W => b'W' as i32,
        VirtualKey::A => b'A' as i32,
        VirtualKey::S => b'S' as i32,
        VirtualKey::D => b'D' as i32,
        VirtualKey::R => b'R' as i32,
        VirtualKey::E => b'E' as i32,
        VirtualKey::B => b'B' as i32,
        VirtualKey::M => b'M' as i32,
        VirtualKey::K => b'K' as i32,
        VirtualKey::Space => 0x20,  // VK_SPACE
        VirtualKey::Shift => 0x10,  // VK_SHIFT
        VirtualKey::Up => 0x26,     // VK_UP
        VirtualKey::Down => 0x28,   // VK_DOWN
        VirtualKey::Left => 0x25,   // VK_LEFT
        VirtualKey::Right => 0x27,  // VK_RIGHT
        VirtualKey::Tab => 0x09,    // VK_TAB
        VirtualKey::Escape => 0x1B, // VK_ESCAPE
        VirtualKey::Enter => 0x0D,  // VK_RETURN
        VirtualKey::Char(ch) if ch.is_ascii_alphanumeric() => ch.to_ascii_uppercase() as i32,
        _ => return None,
    };
    unsafe {
        let state = GetAsyncKeyState(vk);
        Some((state as u16 & 0x8000) != 0)
    }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn is_key_physically_down(_key: VirtualKey) -> Option<bool> {
    None
}
