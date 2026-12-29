use super::input_platform::is_key_physically_down;
use crate::game::settings::{Action, KeyBindings};
use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const FIRST_PRESS_TIMEOUT: Duration = Duration::from_millis(120);
const REPEAT_TIMEOUT: Duration = Duration::from_millis(100);

/// Renderer-independent gameplay action snapshot decoupled from terminal key events.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputFrame {
    pub move_vec: (f32, f32),
    pub aim_world: (f32, f32),
    pub aim_active: bool,
    pub roll_pressed: bool,
    pub primary_pressed: bool,
    pub primary_held: bool,
    pub secondary_pressed: bool,
    pub secondary_held: bool,
    pub interact_pressed: bool,
    pub interact_held: bool,
    pub toggle_run_pressed: bool,
    pub sprint_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum VirtualKey {
    Up,
    Down,
    Left,
    Right,
    W,
    A,
    S,
    D,
    R,
    E,
    B,
    M,
    K,
    Space,
    Shift,
    Tab,
    Enter,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    Char(char),
    Any,
}

impl VirtualKey {
    pub fn bindable(self) -> Option<Self> {
        match self {
            Self::Char(c) => match c.to_ascii_lowercase() {
                'w' => Some(Self::W),
                'a' => Some(Self::A),
                's' => Some(Self::S),
                'd' => Some(Self::D),
                'r' => Some(Self::R),
                'e' => Some(Self::E),
                'b' => Some(Self::B),
                'm' => Some(Self::M),
                'k' => Some(Self::K),
                c if c.is_ascii_alphanumeric() => Some(Self::Char(c)),
                _ => None,
            },
            Self::W | Self::A | Self::S | Self::D | Self::R | Self::E | Self::B | Self::M
            | Self::K | Self::Space | Self::Shift | Self::Tab => Some(self),
            _ => None,
        }
    }

    pub fn label(self) -> String {
        if let Self::Char(ch) = self {
            ch.to_ascii_uppercase().to_string()
        } else {
            format!("{self:?}")
        }
    }
}

pub struct InputState {
    // (last_seen, is_repeat)
    held_keys: HashMap<VirtualKey, (Instant, bool)>,
    just_pressed: HashSet<VirtualKey>,
    just_released: HashSet<VirtualKey>,
    expired_scratch: Vec<VirtualKey>,
    bindings: KeyBindings,
    pub any_key_just_pressed: bool,

    // Mouse Tracking
    pub mouse_pos: (f32, f32),          // Screen logical pixels (0..width, 0..height)
    pub mouse_cell: (usize, usize),     // Terminal grid cell (col, row)
    pub mouse_world_pos: (f32, f32),    // Ground plane coordinates (screen + camera)
    pub mouse_left_held: bool,
    pub mouse_left_just_pressed: bool,
    pub mouse_left_just_released: bool,
    pub mouse_right_held: bool,
    pub mouse_right_just_pressed: bool,
    pub mouse_right_just_released: bool,
    pub mouse_scroll_delta: i32,
    pub mouse_ever_detected: bool,
    pub mouse_moved: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self::new()
    }
}

impl InputState {
    pub fn new() -> Self {
        Self {
            held_keys: HashMap::with_capacity(32),
            just_pressed: HashSet::with_capacity(16),
            just_released: HashSet::with_capacity(16),
            expired_scratch: Vec::with_capacity(16),
            bindings: KeyBindings::default(),
            any_key_just_pressed: false,
            mouse_pos: (60.0, 40.0),
            mouse_cell: (60, 20),
            mouse_world_pos: (120.0, 80.0),
            mouse_left_held: false,
            mouse_left_just_pressed: false,
            mouse_left_just_released: false,
            mouse_right_held: false,
            mouse_right_just_pressed: false,
            mouse_right_just_released: false,
            mouse_scroll_delta: 0,
            mouse_ever_detected: false,
            mouse_moved: false,
        }
    }

    pub fn press_key_for_test(&mut self, key: VirtualKey) {
        self.just_pressed.insert(key);
        self.held_keys.insert(key, (Instant::now(), false));
        self.any_key_just_pressed = true;
    }

    /// Prepares state for a new frame, decaying transient press/release events
    /// and checking held key timeouts for terminals without release event reporting.
    pub fn consume_edges(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
        self.any_key_just_pressed = false;

        self.mouse_left_just_pressed = false;
        self.mouse_left_just_released = false;
        self.mouse_right_just_pressed = false;
        self.mouse_right_just_released = false;
        self.mouse_scroll_delta = 0;
        self.mouse_moved = false;

    }

    /// Clears held keys and mouse buttons on terminal focus loss so movement never sticks.
    pub fn clear_all_held(&mut self) {
        for key in self.held_keys.keys().copied() {
            self.just_released.insert(key);
        }
        self.held_keys.clear();
        self.mouse_left_held = false;
        self.mouse_right_held = false;
    }

    pub fn begin_frame(&mut self, now: Instant) {
        // Check fallback timeout or physical key state for keys that might not receive release events.
        // On Windows, `input_platform::is_key_physically_down` checks physical key state.
        self.expired_scratch.clear();
        for (&key, val) in self.held_keys.iter_mut() {
            if let Some(is_down) = is_key_physically_down(key) {
                if is_down {
                    val.0 = now; // Actively held physically
                } else {
                    self.expired_scratch.push(key); // Physical key released
                }
            } else {
                let timeout = if val.1 { REPEAT_TIMEOUT } else { FIRST_PRESS_TIMEOUT };
                if now.duration_since(val.0) > timeout {
                    self.expired_scratch.push(key);
                }
            }
        }

        for key in self.expired_scratch.drain(..) {
            self.held_keys.remove(&key);
            self.just_released.insert(key);
        }
    }

    pub fn process_key_event(&mut self, key_event: KeyEvent, now: Instant) {
        let (vkeys, count) = map_crossterm_key(&key_event);

        match key_event.kind {
            KeyEventKind::Press | KeyEventKind::Repeat => {
                for &vk in &vkeys[..count] {
                    let is_repeat = self.held_keys.contains_key(&vk) || key_event.kind == KeyEventKind::Repeat;
                    if !is_repeat {self.just_pressed.insert(vk);self.any_key_just_pressed=true;}
                    self.held_keys.insert(vk, (now, is_repeat));
                }
            }
            KeyEventKind::Release => {
                for &vk in &vkeys[..count] {
                    self.held_keys.remove(&vk);
                    self.just_released.insert(vk);
                }
            }
        }
    }

    /// Produces a renderer-independent gameplay action snapshot.
    pub fn action_frame(&self, aim_world: (f32, f32), aim_active: bool) -> InputFrame {
        InputFrame {
            move_vec: self.movement_vector(),
            aim_world,
            aim_active,
            roll_pressed: self.action_pressed(Action::Roll),
            primary_pressed: self.mouse_left_just_pressed,
            primary_held: self.mouse_left_held,
            secondary_pressed: self.mouse_right_just_pressed,
            secondary_held: self.mouse_right_held,
            interact_pressed: self.action_pressed(Action::Interact),
            interact_held: self.action_held(Action::Interact),
            toggle_run_pressed: self.action_pressed(Action::TogglePace),
            sprint_held: self.action_held(Action::Sprint),
        }
    }

    pub fn process_mouse_event(&mut self, mouse: MouseEvent, cam_x: f32, cam_y: f32) {
        self.mouse_ever_detected = true;
        self.mouse_moved = true;

        // Convert terminal column/row into logical pixels (each cell is 1 col x 2 rows in half-block mode)
        let sx = mouse.column as f32;
        let sy = (mouse.row as f32) * 2.0 + 0.5;

        self.mouse_pos = (sx, sy);
        self.mouse_cell = (mouse.column as usize, mouse.row as usize);
        self.mouse_world_pos = (sx + cam_x, sy + cam_y);

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.mouse_left_held = true;
                self.mouse_left_just_pressed = true;
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.mouse_left_held = false;
                self.mouse_left_just_released = true;
            }
            MouseEventKind::Down(MouseButton::Right) => {
                self.mouse_right_held = true;
                self.mouse_right_just_pressed = true;
            }
            MouseEventKind::Up(MouseButton::Right) => {
                self.mouse_right_held = false;
                self.mouse_right_just_released = true;
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                self.mouse_left_held = true;
            }
            MouseEventKind::Drag(MouseButton::Right) => {
                self.mouse_right_held = true;
            }
            MouseEventKind::ScrollUp => {
                self.mouse_scroll_delta += 1;
            }
            MouseEventKind::ScrollDown => {
                self.mouse_scroll_delta -= 1;
            }
            MouseEventKind::Moved => {}
            _ => {}
        }
    }

    pub fn update_camera_projection(&mut self, cam_x: f32, cam_y: f32) {
        self.mouse_world_pos = (self.mouse_pos.0 + cam_x, self.mouse_pos.1 + cam_y);
    }

    /// Feeds a platform-agnostic key press (used by native `winit` GPU input).
    pub fn inject_key_press(&mut self, keys: &[VirtualKey], now: Instant, is_repeat: bool) {
        for &vk in keys {
            let repeat = is_repeat || self.held_keys.contains_key(&vk);
            if !repeat {
                self.just_pressed.insert(vk);
                self.any_key_just_pressed = true;
            }
            self.held_keys.insert(vk, (now, repeat));
        }
    }

    /// Feeds a platform-agnostic key release (used by native `winit` GPU input).
    pub fn inject_key_release(&mut self, keys: &[VirtualKey]) {
        for &vk in keys {
            self.held_keys.remove(&vk);
            self.just_released.insert(vk);
        }
    }

    /// Feeds a logical-pixel mouse move (used by native `winit` GPU input).
    pub fn inject_mouse_move(&mut self, logical_x: f32, logical_y: f32) {
        self.mouse_ever_detected = true;
        self.mouse_moved = true;
        self.mouse_pos = (logical_x, logical_y);
        self.mouse_cell = (logical_x.max(0.0) as usize, (logical_y.max(0.0) * 0.5) as usize);
    }

    /// Feeds a mouse button edge (`left = true` for LMB, `false` for RMB).
    pub fn inject_mouse_button(&mut self, left: bool, pressed: bool) {
        self.mouse_ever_detected = true;
        if left {
            if pressed {
                if !self.mouse_left_held {
                    self.mouse_left_just_pressed = true;
                }
                self.mouse_left_held = true;
            } else {
                if self.mouse_left_held {
                    self.mouse_left_just_released = true;
                }
                self.mouse_left_held = false;
            }
        } else if pressed {
            if !self.mouse_right_held {
                self.mouse_right_just_pressed = true;
            }
            self.mouse_right_held = true;
        } else {
            if self.mouse_right_held {
                self.mouse_right_just_released = true;
            }
            self.mouse_right_held = false;
        }
    }

    /// Feeds vertical scroll wheel delta in line ticks.
    pub fn inject_scroll(&mut self, delta: i32) {
        self.mouse_scroll_delta += delta;
    }

    #[inline]
    pub fn mouse_world_at(&self, cam_x: f32, cam_y: f32) -> (f32, f32) {
        (self.mouse_pos.0 + cam_x, self.mouse_pos.1 + cam_y)
    }

    #[inline]
    pub fn is_held(&self, key: VirtualKey) -> bool {
        self.held_keys.contains_key(&key)
    }

    #[inline]
    pub fn just_pressed(&self, key: VirtualKey) -> bool {
        self.just_pressed.contains(&key)
    }

    #[inline]
    pub fn just_released(&self, key: VirtualKey) -> bool {
        self.just_released.contains(&key)
    }

    pub fn set_bindings(&mut self, bindings: &KeyBindings) {
        if &self.bindings != bindings {
            self.bindings.clone_from(bindings);
        }
    }

    pub fn action_pressed(&self, action: Action) -> bool {
        self.just_pressed(self.bindings.key(action))
    }

    pub fn action_held(&self, action: Action) -> bool {
        let key = self.bindings.key(action);
        self.is_held(key) || (key == action.default_key()
            && action.arrow_alias().is_some_and(|arrow| self.is_held(arrow)))
    }

    pub fn pressed_binding(&self) -> Option<VirtualKey> {
        self.just_pressed.iter().filter_map(|key| key.bindable()).min()
    }

    /// Calculates a normalized (dx, dy) movement vector from WASD and arrow keys.
    pub fn movement_vector(&self) -> (f32, f32) {
        let mut dx = 0.0;
        let mut dy = 0.0;

        if self.action_held(Action::MoveUp) {
            dy -= 1.0;
        }
        if self.action_held(Action::MoveDown) {
            dy += 1.0;
        }
        if self.action_held(Action::MoveLeft) {
            dx -= 1.0;
        }
        if self.action_held(Action::MoveRight) {
            dx += 1.0;
        }

        if dx != 0.0 && dy != 0.0 {
            let inv_len = 1.0 / (2.0f32).sqrt();
            (dx * inv_len, dy * inv_len)
        } else {
            (dx, dy)
        }
    }
}

fn map_crossterm_key(event: &KeyEvent) -> ([VirtualKey; 5], usize) {
    let mut keys = [VirtualKey::Any; 5];
    let mut count = 0usize;
    let mut push = |vk: VirtualKey| {
        if count < keys.len() {
            keys[count] = vk;
            count += 1;
        }
    };

    match event.code {
        KeyCode::Up => push(VirtualKey::Up),
        KeyCode::Down => push(VirtualKey::Down),
        KeyCode::Left => push(VirtualKey::Left),
        KeyCode::Right => push(VirtualKey::Right),
        KeyCode::Enter => push(VirtualKey::Enter),
        KeyCode::Tab => push(VirtualKey::Tab),
        KeyCode::Esc => push(VirtualKey::Escape),
        KeyCode::F(1) => push(VirtualKey::F1),
        KeyCode::F(2) => push(VirtualKey::F2),
        KeyCode::F(3) => push(VirtualKey::F3),
        KeyCode::F(4) => push(VirtualKey::F4),
        KeyCode::F(5) => push(VirtualKey::F5),
        KeyCode::F(6) => push(VirtualKey::F6),
        KeyCode::F(7) => push(VirtualKey::F7),
        KeyCode::F(8) => push(VirtualKey::F8),
        KeyCode::F(9) => push(VirtualKey::F9),
        KeyCode::F(10) => push(VirtualKey::F10),
        KeyCode::Char(' ') => push(VirtualKey::Space),
        KeyCode::Char(c) => {
            let lower = c.to_ascii_lowercase();
            match lower {
                'w' => {
                    push(VirtualKey::W);
                    push(VirtualKey::Up);
                }
                's' => {
                    push(VirtualKey::S);
                    push(VirtualKey::Down);
                }
                'a' => {
                    push(VirtualKey::A);
                    push(VirtualKey::Left);
                }
                'd' => {
                    push(VirtualKey::D);
                    push(VirtualKey::Right);
                }
                'e' => push(VirtualKey::E),
                'r' => push(VirtualKey::R),
                'b' => push(VirtualKey::B),
                'm' => push(VirtualKey::M),
                'k' => push(VirtualKey::K),
                _ => {}
            }
            push(VirtualKey::Char(lower));
        }
        _ => {}
    }

    if event.modifiers.contains(KeyModifiers::SHIFT) {
        push(VirtualKey::Shift);
    }

    push(VirtualKey::Any);
    (keys, count)
}
