//! Translates `winit` keyboard, mouse, and scroll events into Atrocitus's
//! platform-agnostic `InputState` so gameplay logic stays identical across backends.

use crate::engine::input::{InputState, VirtualKey};
use std::time::Instant;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

pub fn map_winit_key(event: &KeyEvent) -> ([VirtualKey; 5], usize) {
    let mut keys = [VirtualKey::Any; 5];
    let mut count = 0usize;
    let mut push = |vk: VirtualKey| {
        if count < keys.len() {
            keys[count] = vk;
            count += 1;
        }
    };

    match event.physical_key {
        PhysicalKey::Code(KeyCode::ArrowUp) => push(VirtualKey::Up),
        PhysicalKey::Code(KeyCode::ArrowDown) => push(VirtualKey::Down),
        PhysicalKey::Code(KeyCode::ArrowLeft) => push(VirtualKey::Left),
        PhysicalKey::Code(KeyCode::ArrowRight) => push(VirtualKey::Right),
        PhysicalKey::Code(KeyCode::Enter) | PhysicalKey::Code(KeyCode::NumpadEnter) => {
            push(VirtualKey::Enter)
        }
        PhysicalKey::Code(KeyCode::Tab) => push(VirtualKey::Tab),
        PhysicalKey::Code(KeyCode::Escape) => push(VirtualKey::Escape),
        PhysicalKey::Code(KeyCode::Space) => push(VirtualKey::Space),
        PhysicalKey::Code(KeyCode::ShiftLeft) | PhysicalKey::Code(KeyCode::ShiftRight) => {
            push(VirtualKey::Shift)
        }
        PhysicalKey::Code(KeyCode::F1) => push(VirtualKey::F1),
        PhysicalKey::Code(KeyCode::F2) => push(VirtualKey::F2),
        PhysicalKey::Code(KeyCode::F3) => push(VirtualKey::F3),
        PhysicalKey::Code(KeyCode::F4) => push(VirtualKey::F4),
        PhysicalKey::Code(KeyCode::F5) => push(VirtualKey::F5),
        PhysicalKey::Code(KeyCode::F6) => push(VirtualKey::F6),
        PhysicalKey::Code(KeyCode::F7) => push(VirtualKey::F7),
        PhysicalKey::Code(KeyCode::F8) => push(VirtualKey::F8),
        PhysicalKey::Code(KeyCode::F9) => push(VirtualKey::F9),
        PhysicalKey::Code(KeyCode::F10) => push(VirtualKey::F10),
        PhysicalKey::Code(KeyCode::KeyW) => {
            push(VirtualKey::W);
            push(VirtualKey::Up);
            push(VirtualKey::Char('w'));
        }
        PhysicalKey::Code(KeyCode::KeyS) => {
            push(VirtualKey::S);
            push(VirtualKey::Down);
            push(VirtualKey::Char('s'));
        }
        PhysicalKey::Code(KeyCode::KeyA) => {
            push(VirtualKey::A);
            push(VirtualKey::Left);
            push(VirtualKey::Char('a'));
        }
        PhysicalKey::Code(KeyCode::KeyD) => {
            push(VirtualKey::D);
            push(VirtualKey::Right);
            push(VirtualKey::Char('d'));
        }
        PhysicalKey::Code(KeyCode::KeyE) => {
            push(VirtualKey::E);
            push(VirtualKey::Char('e'));
        }
        PhysicalKey::Code(KeyCode::KeyR) => {
            push(VirtualKey::R);
            push(VirtualKey::Char('r'));
        }
        PhysicalKey::Code(KeyCode::KeyB) => {
            push(VirtualKey::B);
            push(VirtualKey::Char('b'));
        }
        PhysicalKey::Code(KeyCode::KeyM) => {
            push(VirtualKey::M);
            push(VirtualKey::Char('m'));
        }
        PhysicalKey::Code(KeyCode::KeyK) => {
            push(VirtualKey::K);
            push(VirtualKey::Char('k'));
        }
        _ => match &event.logical_key {
            Key::Named(NamedKey::Space) => push(VirtualKey::Space),
            Key::Named(NamedKey::Enter) => push(VirtualKey::Enter),
            Key::Named(NamedKey::Escape) => push(VirtualKey::Escape),
            Key::Character(s) => {
                if let Some(ch) = s.chars().next() {
                    push(VirtualKey::Char(ch.to_ascii_lowercase()));
                }
            }
            _ => {}
        },
    }

    (keys, count)
}

pub fn apply_key_event(input: &mut InputState, event: &KeyEvent, now: Instant) {
    let (keys, count) = map_winit_key(event);
    if count == 0 {
        return;
    }
    match event.state {
        ElementState::Pressed => input.inject_key_press(&keys[..count], now, event.repeat),
        ElementState::Released => input.inject_key_release(&keys[..count]),
    }
}

pub fn apply_mouse_button(input: &mut InputState, button: MouseButton, state: ElementState) {
    let pressed = state == ElementState::Pressed;
    match button {
        MouseButton::Left => input.inject_mouse_button(true, pressed),
        MouseButton::Right => input.inject_mouse_button(false, pressed),
        _ => {}
    }
}

pub fn apply_scroll(input: &mut InputState, delta: MouseScrollDelta) {
    let steps = match delta {
        MouseScrollDelta::LineDelta(_, y) => y.round() as i32,
        MouseScrollDelta::PixelDelta(pos) => (pos.y / 24.0).round() as i32,
    };
    if steps != 0 {
        input.inject_scroll(steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_buttons_and_scroll_feed_input_state_consistently() {
        let mut input = InputState::new();
        input.inject_mouse_move(42.5, 19.0);
        apply_mouse_button(&mut input, MouseButton::Left, ElementState::Pressed);
        apply_scroll(&mut input, MouseScrollDelta::LineDelta(0.0, 2.0));
        assert!(input.mouse_ever_detected);
        assert_eq!(input.mouse_pos, (42.5, 19.0));
        assert!(input.mouse_left_held && input.mouse_left_just_pressed);
        assert_eq!(input.mouse_scroll_delta, 2);

        input.consume_edges();
        assert!(input.mouse_left_held && !input.mouse_left_just_pressed);
        apply_mouse_button(&mut input, MouseButton::Left, ElementState::Released);
        assert!(!input.mouse_left_held && input.mouse_left_just_released);
    }
}
