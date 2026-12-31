//! Presentation cues timed independently of damage and encounter progression.

use crate::engine::{Color, lighting::PointLight};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum BossCue {
    #[default]
    Quiet,
    Entrance,
    Opening,
    Defeat,
}

#[derive(Default)]
pub(crate) struct BossPresentation {
    cue: BossCue,
    remaining: f32,
    duration: f32,
}

impl BossPresentation {
    pub fn start(&mut self, cue: BossCue, duration: f32) {
        self.cue = cue;
        self.duration = duration;
        self.remaining = duration;
    }

    pub fn update(&mut self, dt: f32) {
        self.remaining = (self.remaining - dt).max(0.0);
    }

    pub fn cue(&self) -> BossCue {
        if self.remaining > 0.0 {
            self.cue
        } else {
            BossCue::Quiet
        }
    }

    pub fn light(&self, anchor: (f32, f32), color: Color) -> Option<PointLight> {
        let strength = match self.cue() {
            BossCue::Quiet => return None,
            BossCue::Entrance => 0.26,
            BossCue::Opening => 0.40,
            BossCue::Defeat => 0.31,
        };
        let fade = (self.remaining / self.duration).clamp(0.0, 1.0);
        Some(PointLight {
            x: anchor.0,
            y: anchor.1,
            radius: 50.0 + (1.0 - fade) * 18.0,
            intensity: strength * fade,
            color,
            flicker_amount: 0.0,
        })
    }
}
