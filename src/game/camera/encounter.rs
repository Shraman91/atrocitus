use super::Camera;
use crate::game::player::wrap_angle;

const INTRO_SECONDS: f32 = 0.16;
const APPROACH_SECONDS: f32 = 1.10;
const VICTORY_HOLD: f32 = 0.85;
const RETURN_SECONDS: f32 = 1.30;
const TURN_DEADZONE: f32 = 0.16;
const TURN_RESPONSE: f32 = 1.65;
pub(crate) const TURN_CAP: f32 = 1.25;
const NEAR_SCALE: f32 = 0.15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ExplorationOrthographic,
    EncounterIntroduction,
    ProjectionTransition,
    BossPerspective,
    BossVictory,
    ReturnToExploration,
}

#[derive(Default)]
pub struct EncounterCamera {
    mode: CameraMode,
    phase_seconds: f32,
    victory_blend: f32,
    pub(crate) yaw: f32,
    locked: bool,
    aim_world: Option<(f32, f32)>,
    aim_seconds: f32,
}

impl EncounterCamera {
    pub fn mode(&self) -> CameraMode {
        self.mode
    }

    pub fn orbiting(&self) -> bool {
        self.mode != CameraMode::ExplorationOrthographic
    }

    pub fn lock_on(&self) -> bool {
        self.locked
    }

    pub fn toggle_lock(&mut self) {
        self.locked = !self.locked;
    }

    pub fn engage(&mut self, yaw: f32, reduced_motion: bool) {
        *self = Self {
            yaw,
            mode: if reduced_motion {
                CameraMode::BossPerspective
            } else {
                CameraMode::EncounterIntroduction
            },
            ..Self::default()
        };
    }

    pub fn track(&mut self, dt: f32, direction: f32, rolling: bool, reduced_motion: bool) {
        if matches!(
            self.mode,
            CameraMode::EncounterIntroduction | CameraMode::ProjectionTransition
        ) {
            self.phase_seconds += dt;
            self.mode = if reduced_motion || self.phase_seconds >= APPROACH_SECONDS {
                CameraMode::BossPerspective
            } else if self.phase_seconds >= INTRO_SECONDS {
                CameraMode::ProjectionTransition
            } else {
                CameraMode::EncounterIntroduction
            };
        }
        if !rolling {
            let difference = wrap_angle(direction - self.yaw);
            if difference.abs() > TURN_DEADZONE {
                let error = difference - difference.signum() * TURN_DEADZONE;
                let dt = dt.max(0.0);
                let limit = TURN_CAP * dt;
                self.yaw += ((1.0 - (-TURN_RESPONSE * dt).exp()) * error).clamp(-limit, limit);
            }
        }
    }

    pub fn celebrate(&mut self, reduced_motion: bool) {
        if reduced_motion {
            *self = Self::default();
            return;
        }
        self.victory_blend = self.blend();
        if self.victory_blend >= 1.0 {
            self.yaw = wrap_angle(self.yaw);
        }
        self.phase_seconds = 0.0;
        self.mode = CameraMode::BossVictory;
    }

    pub fn settle(&mut self, dt: f32, reduced_motion: bool) {
        if matches!(
            self.mode,
            CameraMode::BossVictory | CameraMode::ReturnToExploration
        ) {
            self.phase_seconds += dt;
            if reduced_motion || self.phase_seconds >= VICTORY_HOLD + RETURN_SECONDS {
                *self = Self::default();
            } else if self.phase_seconds >= VICTORY_HOLD {
                self.mode = CameraMode::ReturnToExploration;
            }
        }
    }

    pub fn blend(&self) -> f32 {
        match self.mode {
            CameraMode::ExplorationOrthographic => 0.0,
            CameraMode::EncounterIntroduction | CameraMode::ProjectionTransition => {
                ease(self.phase_seconds / APPROACH_SECONDS)
            }
            CameraMode::BossPerspective => 1.0,
            CameraMode::BossVictory => self.victory_blend,
            CameraMode::ReturnToExploration => {
                self.victory_blend
                    * ease(1.0 - (self.phase_seconds - VICTORY_HOLD) / RETURN_SECONDS)
            }
        }
    }

    pub fn projected_yaw(&self) -> f32 {
        self.yaw * self.blend()
    }

    pub fn update_aim(
        &mut self,
        fresh: Option<(f32, f32)>,
        held: bool,
        dt: f32,
    ) -> (Option<(f32, f32)>, bool) {
        if let Some(world) = fresh {
            self.aim_world = Some(world);
            self.aim_seconds = 0.45;
        } else if held {
            self.aim_seconds = self.aim_seconds.max(0.15);
        } else {
            self.aim_seconds = (self.aim_seconds - dt).max(0.0);
        }
        (self.aim_world, self.aim_seconds > 0.0)
    }

    pub fn snapshot(
        &self,
        camera: &Camera,
        player: (f32, f32),
        target: (f32, f32),
        shake: (f32, f32),
    ) -> View {
        let blend = self.blend();
        let yaw = self.projected_yaw();
        let (s, c) = yaw.sin_cos();
        let top_x = camera.x + camera.screen_w * 0.5;
        let top_y = camera.y + camera.screen_h * 0.5;
        let dist = (target.0 - player.0).hypot(target.1 - player.1);
        // A short entrance track frames the boss before settling into the usual
        // player-relative orbit. Its envelope is zero on both ends of the tilt.
        let intro = if matches!(
            self.mode,
            CameraMode::EncounterIntroduction | CameraMode::ProjectionTransition
        ) {
            4.0 * blend * (1.0 - blend)
        } else {
            0.0
        };
        let focus = if self.locked { 0.24 } else { 0.18 * intro };
        let follow_x = player.0 + s * 22.0 + (target.0 - player.0) * focus;
        let follow_z = player.1 - c * 22.0 + (target.1 - player.1) * focus;
        let clamp = |value: f32, size: f32| {
            let rim = 14.0_f32.min(size * 0.5);
            value.clamp(rim, size - rim)
        };
        let x = clamp(top_x + (follow_x - top_x + shake.0) * blend, camera.world_w);
        let y = clamp(top_y + (follow_z - top_y + shake.1) * blend, camera.world_h);
        let mut view = View {
            x,
            y,
            w: camera.screen_w,
            h: camera.screen_h,
            blend,
            yaw,
            lens: 1.0 - blend * ((dist - 45.0) * 0.0024).clamp(-0.06, 0.15),
            frame_offset: 0.0,
            samples: 1.0,
        };
        let player_ry = view.depth(player.0, player.1);
        let boss_ry = view.depth(target.0, target.1);
        let weight = ease(blend / 0.44) * ease((player_ry - boss_ry) / 24.0);
        view.frame_duel(player, target, weight);
        view
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Shared rational projection. GPU geometry uses the same homogeneous W as
/// the software projection uses for scale and floor-ray intersections.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub blend: f32,
    pub yaw: f32,
    pub lens: f32,
    pub frame_offset: f32,
    pub samples: f32,
}

impl View {
    pub fn zoom(&self) -> f32 {
        self.samples
            * self.lens
            * (1.0 + self.blend * ((self.h / self.samples / 124.0).clamp(0.6, 1.08) - 1.0))
    }

    pub fn baseline(&self) -> f32 {
        self.h * (0.5 + 0.26 * self.blend + self.frame_offset)
    }

    pub fn vertical(&self) -> f32 {
        1.0 - 0.48 * self.blend
    }

    pub fn w_at(&self, ry: f32) -> f32 {
        1.0 - self.blend * ry / 100.0
    }

    pub fn normalized_depth(&self, ry: f32) -> f32 {
        let w = self.w_at(ry);
        let z = 0.66 * (w - NEAR_SCALE * self.blend) - (1.0 - self.blend) * ry / 4096.0;
        z / w.max(NEAR_SCALE)
    }

    pub fn scale_ry(&self, ry: f32) -> f32 {
        self.zoom() / self.w_at(ry).max(NEAR_SCALE)
    }

    pub fn world_to_cam(&self, wx: f32, wy: f32) -> (f32, f32) {
        let (s, c) = self.yaw.sin_cos();
        let (dx, dy) = (wx - self.x, wy - self.y);
        (dx * c + dy * s, -dx * s + dy * c)
    }

    pub fn cam_to_world(&self, rx: f32, ry: f32) -> (f32, f32) {
        let (s, c) = self.yaw.sin_cos();
        (self.x + rx * c - ry * s, self.y + rx * s + ry * c)
    }

    pub fn depth(&self, wx: f32, wy: f32) -> f32 {
        self.world_to_cam(wx, wy).1
    }

    pub fn project(&self, wx: f32, wy: f32) -> (f32, f32, f32) {
        let (rx, ry) = self.world_to_cam(wx, wy);
        let k = self.scale_ry(ry);
        (
            self.w * 0.5 + rx * k,
            self.baseline() + ry * k * self.vertical(),
            k,
        )
    }

    pub fn ground(&self, sx: f32, sy: f32) -> Option<(f32, f32)> {
        let v = sy - self.baseline();
        let vertical_zoom = self.zoom() * self.vertical();
        let linear_ry = v * NEAR_SCALE / vertical_zoom;
        let ry = if self.w_at(linear_ry) <= NEAR_SCALE {
            linear_ry
        } else {
            let denominator = vertical_zoom + v * self.blend / 100.0;
            if denominator <= 0.01 {
                return None;
            }
            v / denominator
        };
        let rx = (sx - self.w * 0.5) / self.scale_ry(ry);
        Some(self.cam_to_world(rx, ry))
    }

    fn frame_duel(&mut self, player: (f32, f32), boss: (f32, f32), weight: f32) {
        if weight <= 0.0 {
            return;
        }
        let bounds = |view: &Self| {
            let (_, floor, scale) = view.project(boss.0, boss.1);
            let (_, feet, _) = view.project(player.0, player.1);
            (floor - 103.0 * scale, feet)
        };
        let (top, bottom) = bounds(self);
        let top_limit = self.h * 0.06;
        let bottom_limit = self.h * 0.88;
        let fit = ((bottom_limit - top_limit) / (bottom - top).max(1.0)).clamp(0.55, 1.0);
        self.lens *= 1.0 - (1.0 - fit) * weight;
        let (top, bottom) = bounds(self);
        let required_shift = top_limit - top;
        let maximum_shift = bottom_limit - bottom;
        let shift = if required_shift <= maximum_shift {
            0.0_f32.clamp(required_shift, maximum_shift)
        } else {
            (required_shift + maximum_shift) * 0.5
        };
        self.frame_offset = shift / self.h.max(1.0) * weight;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_modes_complete_a_continuous_entrance_and_return() {
        let mut rig = EncounterCamera::default();
        let camera = Camera::new(480.0, 350.0, 160.0, 100.0);
        let player = (239.0, 201.0);
        let boss = (240.0, 150.0);
        assert_eq!(rig.mode(), CameraMode::ExplorationOrthographic);
        rig.engage(0.25, false);
        assert_eq!(rig.mode(), CameraMode::EncounterIntroduction);
        let mut previous = rig.blend();
        for _ in 0..40 {
            rig.track(1.0 / 60.0, 0.25, false, false);
            assert!(rig.blend() >= previous);
            assert!(rig.blend() - previous < 0.03);
            previous = rig.blend();
        }
        assert_eq!(rig.mode(), CameraMode::ProjectionTransition);
        for _ in 0..35 {
            rig.track(1.0 / 60.0, 0.25, false, false);
        }
        assert_eq!(rig.mode(), CameraMode::BossPerspective);
        let fight = rig.snapshot(&camera, player, boss, (0.0, 0.0));
        rig.celebrate(false);
        assert_eq!(rig.mode(), CameraMode::BossVictory);
        let win = rig.snapshot(&camera, player, boss, (0.0, 0.0));
        assert!((fight.x - win.x).hypot(fight.y - win.y) < 0.001);
        assert_eq!(fight.zoom(), win.zoom());
        rig.settle(0.9, false);
        assert_eq!(rig.mode(), CameraMode::ReturnToExploration);
        let mut previous = rig.blend();
        for _ in 0..90 {
            rig.settle(1.0 / 60.0, false);
            assert!(rig.blend() <= previous);
            assert!(previous - rig.blend() < 0.03);
            previous = rig.blend();
        }
        assert_eq!(rig.mode(), CameraMode::ExplorationOrthographic);
    }

    #[test]
    fn reduced_motion_skips_camera_tracks_and_releases_lock_after_victory() {
        let mut rig = EncounterCamera::default();
        rig.engage(-0.6, true);
        assert_eq!(rig.mode(), CameraMode::BossPerspective);
        assert_eq!(rig.blend(), 1.0);
        rig.toggle_lock();
        assert!(rig.lock_on());
        rig.update_aim(Some((130.0, 80.0)), false, 0.0);
        rig.celebrate(true);
        assert_eq!(rig.mode(), CameraMode::ExplorationOrthographic);
        assert!(!rig.lock_on());
        assert_eq!(rig.update_aim(None, false, 0.0), (None, false));
    }

    #[test]
    fn near_scale_floor_projection_and_inverse_match() {
        for (w, h) in [(120.0, 80.0), (160.0, 100.0), (200.0, 120.0), (233.0, 90.0)] {
            for yaw in [-3.10, -1.2, 0.0, 1.35, std::f32::consts::PI - 0.002] {
                let view = View {
                    x: 210.0,
                    y: 180.0,
                    w,
                    h,
                    blend: 1.0,
                    yaw,
                    lens: 0.88,
                    frame_offset: 0.0,
                    samples: 1.0,
                };
                for ry in [82.0, 85.0, 87.0, 101.0] {
                    let (x, y) = view.cam_to_world(7.4, ry);
                    let (sx, sy, _) = view.project(x, y);
                    let (wx, wy) = view.ground(sx, sy).unwrap();
                    assert!((x - wx).hypot(y - wy) < 0.003);
                }
            }
        }
    }

    #[test]
    fn depth_keeps_nearer_geometry_in_front_throughout_the_tilt() {
        for step in 0..=100 {
            let view = View {
                x: 0.,
                y: 0.,
                w: 160.,
                h: 100.,
                blend: step as f32 / 100.0,
                yaw: 0.,
                lens: 1.,
                frame_offset: 0.0,
                samples: 1.,
            };
            let depths = [-100., -45., 0., 30., 70., 84.].map(|ry| view.normalized_depth(ry));
            for pair in depths.windows(2) {
                assert!(
                    (0.0..pair[0]).contains(&pair[1]),
                    "depth reversed at tilt {}",
                    view.blend
                );
            }
        }
    }
}
