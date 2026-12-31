//! Player-oriented 360-degree pinhole camera and keep rampart raycaster.
//! Preserves exact orthonormal inverses between `View::project` and `View::ground`
//! across all yaw angles, transition blends, and supported terminal resolutions.

pub(super) use crate::game::camera::encounter::View;

#[derive(Clone, Copy)]
pub(super) struct WallHit {
    pub foot_sy: f32,
    pub top_sy: f32,
    pub scale: f32,
    pub wall_u: f32,
}

impl View {
    pub(super) fn raycast_keep_wall(
        &self,
        sx_rel: f32,
        world_w: f32,
        world_h: f32,
    ) -> Option<WallHit> {
        if self.blend < 0.02 {
            return None;
        }
        let eye_dist = 100. / self.blend;
        let (s, c) = self.yaw.sin_cos();
        let fwd = (s, -c);
        let right = (c, s);
        let slope = (sx_rel / self.zoom()) * (self.blend / 100.);
        let eye = (self.x - fwd.0 * eye_dist, self.y - fwd.1 * eye_dist);
        let dir = (fwd.0 + slope * right.0, fwd.1 + slope * right.1);
        let (min_x, max_x) = (14., world_w - 14.);
        let (min_y, max_y) = (17., world_h - 17.);

        let mut best_t = f32::INFINITY;
        let mut best_u = 0.;
        let min_t = (eye_dist - 24.).max(2.);

        // North & South walls (skip backfaces so looking inward past a near wall stays clear)
        if dir.1.abs() > 1e-5 {
            for (wy, outward_sign) in [(min_y, -1.0_f32), (max_y, 1.0_f32)] {
                if dir.1 * outward_sign <= 0. {
                    continue;
                }
                let t = (wy - eye.1) / dir.1;
                if t > min_t && t < best_t {
                    let wx = eye.0 + t * dir.0;
                    if (min_x..=max_x).contains(&wx) {
                        best_t = t;
                        best_u = wx;
                    }
                }
            }
        }
        // West & East walls
        if dir.0.abs() > 1e-5 {
            for (wx, outward_sign) in [(min_x, -1.0_f32), (max_x, 1.0_f32)] {
                if dir.0 * outward_sign <= 0. {
                    continue;
                }
                let t = (wx - eye.0) / dir.0;
                if t > min_t && t < best_t {
                    let wy = eye.1 + t * dir.1;
                    if (min_y..=max_y).contains(&wy) {
                        best_t = t;
                        best_u = wy;
                    }
                }
            }
        }

        if !best_t.is_finite() {
            return None;
        }
        let ry_wall = eye_dist - best_t;
        let scale = self.scale_ry(ry_wall);
        let foot_sy = self.baseline() + ry_wall * scale * self.vertical();
        let raised = self.blend * 64.;
        let top_sy = foot_sy - raised * scale;
        Some(WallHit {
            foot_sy,
            top_sy,
            scale,
            wall_u: best_u,
        })
    }
}
