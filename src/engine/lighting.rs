use super::color::Color;
use super::framebuffer::Framebuffer;

#[derive(Debug, Clone, Copy)]
pub struct PointLight {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub intensity: f32,
    pub color: Color,
    pub flicker_amount: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ShadowCaster {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub struct LightingEngine {
    pub ambient: Color,
}

impl Default for LightingEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LightingEngine {
    pub fn new() -> Self {
        Self {
            ambient: Color::rgb(42, 48, 64),
        }
    }

    /// Renders soft ground shadows cast away from the primary light source.
    pub fn render_shadows(
        &self,
        fb: &mut Framebuffer,
        light: &PointLight,
        casters: &[ShadowCaster],
        cam_x: i32,
        cam_y: i32,
    ) {
        let shadow_darkness = Color::rgba(5, 6, 10, 140);

        for caster in casters {
            let scr_cx = caster.x as i32 - cam_x;
            let scr_cy = caster.y as i32 - cam_y;
            let scr_lx = light.x as i32 - cam_x;
            let scr_ly = light.y as i32 - cam_y;

            let dx = (scr_cx - scr_lx) as f32;
            let dy = (scr_cy - scr_ly) as f32;
            let dist = (dx * dx + dy * dy).sqrt().max(1.0);

            let norm_dx = dx / dist;
            let norm_dy = dy / dist;

            // Shadow ellipse offset away from light
            let shadow_len = (dist * 0.15).clamp(3.0, 14.0);
            let shadow_x = scr_cx + (norm_dx * shadow_len) as i32;
            let shadow_y = scr_cy + (norm_dy * shadow_len * 0.5) as i32;

            let radius_x = (caster.width * 0.5).max(3.0) as i32;
            let radius_y = (caster.height * 0.25).max(2.0) as i32;

            // Draw soft ground shadow ellipse
            for y_off in -radius_y..=radius_y {
                let sy = shadow_y + y_off;
                if sy < 0 || sy >= fb.height as i32 {
                    continue;
                }
                let norm_y = y_off as f32 / radius_y as f32;
                let max_x =
                    ((1.0 - norm_y * norm_y).max(0.0).sqrt() * radius_x as f32).round() as i32;

                let row_start = sy as usize * fb.width;
                for x_off in -max_x..=max_x {
                    let sx = shadow_x + x_off;
                    if sx >= 0 && sx < fb.width as i32 {
                        let idx = row_start + sx as usize;
                        fb.pixels[idx] = shadow_darkness.blend_over(fb.pixels[idx]);
                    }
                }
            }
        }
    }

    /// Applies dynamic radial lighting and ambient illumination pass across the framebuffer.
    pub fn apply_lighting(
        &self,
        fb: &mut Framebuffer,
        lights: &[PointLight],
        cam_x: i32,
        cam_y: i32,
        time_secs: f32,
    ) {
        // Enforce a gentle readability floor so silhouettes and characters never melt into black.
        let amb_r = (self.ambient.r.max(76) as f32) * (1.0 / 255.0);
        let amb_g = (self.ambient.g.max(82) as f32) * (1.0 / 255.0);
        let amb_b = (self.ambient.b.max(102) as f32) * (1.0 / 255.0);

        let w = fb.width;
        let h = fb.height;
        let common_flicker = (time_secs * 37.0).sin() * 0.16;
        let visible_lights: Vec<_> = lights
            .iter()
            .filter_map(|light| {
                let x = light.x - cam_x as f32;
                let y = light.y - cam_y as f32;
                let flicker = 1.0
                    + light.flicker_amount
                        * ((time_secs * 14.0 + light.x * 0.1).sin() * 0.45
                            + (time_secs * 23.0 + light.y * 0.1).cos() * 0.28
                            + common_flicker);
                let radius = light.radius * flicker;
                (radius > 0.0
                    && x + radius >= 0.0
                    && y + radius >= 0.0
                    && x - radius < w as f32
                    && y - radius < h as f32)
                    .then_some((
                        x,
                        y,
                        radius,
                        radius * radius,
                        1.0 / radius,
                        (light.color.r as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                        (light.color.g as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                        (light.color.b as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                    ))
            })
            .collect();

        for y in 0..h {
            let scr_y = y as f32;
            let row_offset = y * w;

            for x in 0..w {
                let scr_x = x as f32;
                let idx = row_offset + x;
                let pixel = fb.pixels[idx];
                let pr = pixel.r as f32;
                let pg = pixel.g as f32;
                let pb = pixel.b as f32;

                // Cumulative light at this screen pixel with smooth quadratic falloff
                let mut gain_r = amb_r;
                let mut gain_g = amb_g;
                let mut gain_b = amb_b;

                for &(lx, ly, _eff_r, eff_r2, inv_r, lr, lg, lb) in &visible_lights {
                    let dx = scr_x - lx;
                    let dy = (scr_y - ly) * 1.4; // 2.5D vertical perspective flattening
                    let dist2 = dx * dx + dy * dy;

                    if dist2 < eff_r2 {
                        let t = 1.0 - dist2.sqrt() * inv_r;
                        let falloff = t * t * (1.3 - 0.3 * t);
                        gain_r += lr * falloff;
                        gain_g += lg * falloff;
                        gain_b += lb * falloff;
                    }
                }

                fb.pixels[idx] = Color {
                    r: (pr * gain_r).min(255.0) as u8,
                    g: (pg * gain_g).min(255.0) as u8,
                    b: (pb * gain_b).min(255.0) as u8,
                    a: pixel.a,
                };
            }
        }
    }
}
