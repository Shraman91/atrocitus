//! Core renderer-independent simulation primitives: stable entity IDs,
//! deterministic seeded RNG, event queue, and fixed-timestep interpolation state.

use crate::engine::audio::SoundCue;

/// Stable monotonic identifier for runtime gameplay entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

/// Monotonic generator guaranteeing unique `EntityId`s within a simulation instance.
#[derive(Debug, Clone)]
pub struct EntityIdGen {
    next: u64,
}

impl Default for EntityIdGen {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityIdGen {
    pub const fn new() -> Self {
        Self { next: 1 }
    }

    pub fn alloc(&mut self) -> EntityId {
        let id = EntityId(self.next);
        self.next = self.next.saturating_add(1);
        id
    }
}

/// Small deterministic xorshift64* PRNG for reproducible headless simulation and tests.
#[derive(Debug, Clone)]
pub struct SimRng {
    state: u64,
}

impl SimRng {
    pub const fn seeded(seed: u64) -> Self {
        let nonzero = if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed };
        Self { state: nonzero }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / (1u32 << 24) as f32)
    }

    #[inline]
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

/// Renderer-independent gameplay event emitted by simulation systems.
#[derive(Debug, Clone, PartialEq)]
pub enum GameEvent {
    Sound(SoundCue),
    EnemySlain { entity_id: EntityId, souls: u32, x: f32, y: f32 },
    BossHit { damage: i32 },
    PlayerDamaged { damage: i32 },
    ScreenShake { trauma: f32 },
    FloatingLabel { x: f32, y: f32, text: String },
}

/// Tracks previous and current fixed-tick positions so renderers can interpolate cleanly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpolationState {
    pub prev_x: f32,
    pub prev_y: f32,
    pub curr_x: f32,
    pub curr_y: f32,
}

impl InterpolationState {
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            prev_x: x,
            prev_y: y,
            curr_x: x,
            curr_y: y,
        }
    }

    #[inline]
    pub fn snapshot(&mut self, x: f32, y: f32) {
        self.prev_x = self.curr_x;
        self.prev_y = self.curr_y;
        self.curr_x = x;
        self.curr_y = y;
    }

    #[inline]
    pub fn sample(&self, alpha: f32) -> (f32, f32) {
        let t = alpha.clamp(0.0, 1.0);
        (
            self.prev_x + (self.curr_x - self.prev_x) * t,
            self.prev_y + (self.curr_y - self.prev_y) * t,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_rng_and_entity_ids_are_deterministic() {
        let mut a = SimRng::seeded(42);
        let mut b = SimRng::seeded(42);
        for _ in 0..16 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut ids = EntityIdGen::new();
        assert_eq!(ids.alloc(), EntityId(1));
        assert_eq!(ids.alloc(), EntityId(2));
        let mut interp = InterpolationState::new(10.0, 20.0);
        interp.snapshot(30.0, 60.0);
        assert_eq!(interp.sample(0.5), (20.0, 40.0));
    }
}
