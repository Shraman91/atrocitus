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

/// Narkowicz 2015 rational ACES filmic tone-mapping curve.
/// Keeps dark and mid tones vivid while rolling bright overlapping torch cores
/// smoothly into warm highlights instead of clipping flat.
#[inline]
pub fn tone_map_channel(hdr: f32) -> u8 {
    let x = (hdr * (1.08 / 255.0)).max(0.0);
    let num = x * (2.51 * x + 0.03);
    let den = x * (2.43 * x + 0.59) + 0.14;
    ((num / den).clamp(0.0, 1.0) * 255.0).round() as u8
}

const TONE_LUT_LEN: usize = 4096;
const TONE_LUT_SCALE: f32 = 4.0; // covers hdr 0.0..=1023.75 in 0.25 steps

fn tone_map_lut() -> &'static [u8; TONE_LUT_LEN] {
    static LUT: std::sync::OnceLock<[u8; TONE_LUT_LEN]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| {
        let mut table = [0u8; TONE_LUT_LEN];
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = tone_map_channel(i as f32 / TONE_LUT_SCALE);
        }
        table
    })
}

#[inline]
fn tone_map_fast(lut: &[u8; TONE_LUT_LEN], hdr: f32) -> u8 {
    if hdr <= 0.0 {
        return 0;
    }
    let idx = (hdr * TONE_LUT_SCALE) as usize;
    if idx < TONE_LUT_LEN {
        lut[idx]
    } else {
        tone_map_channel(hdr)
    }
}

/// Finds the strongest nearby light for a 1 px silhouette rim highlight facing that source.
/// Returns `(color, strength, normalized_dir_to_light)`.
pub fn nearest_light_rim(lights: &[PointLight], x: f32, y: f32) -> Option<(Color, f32, (f32, f32))> {
    let mut best: Option<(Color, f32, (f32, f32))> = None;
    for light in lights {
        let dx = light.x - x;
        let dy = light.y - y;
        let dist = dx.hypot(dy);
        if dist < 2.0 || dist >= light.radius * 1.15 {
            continue;
        }
        let t = (1.0 - dist / (light.radius * 1.15)).clamp(0.0, 1.0);
        let weight = t * t * light.intensity;
        let strength = (weight * 0.55).clamp(0.0, 0.52);
        if strength > best.map_or(0.04, |(_, s, _)| s) {
            best = Some((light.color, strength, (dx / dist, dy / dist)));
        }
    }
    best
}

#[derive(Debug, Clone, Copy)]
struct RowLight {
    lx: f32,
    dy2: f32,
    eff_r2: f32,
    inv_r: f32,
    lr: f32,
    lg: f32,
    lb: f32,
    x0: usize,
    x1: usize,
}

/// Reusable scratch storage for `LightingEngine::apply_lighting_cached`.
#[derive(Debug, Default)]
pub struct LightingScratch {
    visible_lights: Vec<(f32, f32, f32, f32, f32, f32, f32)>,
    row_lights: Vec<RowLight>,
    row_gain: Vec<[f32; 3]>,
}

impl LightingEngine {
    pub fn new() -> Self {
        Self {
            ambient: Color::rgb(42, 48, 64),
        }
    }

    /// Renders soft directional shadows with smooth radial falloff and subtle moon skew.
    pub fn render_shadows(
        &self,
        fb: &mut Framebuffer,
        light: &PointLight,
        casters: &[ShadowCaster],
        cam_x: i32,
        cam_y: i32,
    ) {
        // Subtle moon/sky vector blends with the primary fire light so shadows feel grounded.
        let (moon_dx, moon_dy) = (-0.30f32, 0.22f32);

        for caster in casters {
            let scr_cx = caster.x - cam_x as f32;
            let scr_cy = caster.y - cam_y as f32;
            let scr_lx = light.x - cam_x as f32;
            let scr_ly = light.y - cam_y as f32;

            let dx = scr_cx - scr_lx;
            let dy = scr_cy - scr_ly;
            let dist = dx.hypot(dy).max(1.0);
            let light_weight = (1.0 - dist / (light.radius * 1.8).max(1.0)).clamp(0.2, 1.0);

            let dir_x = (dx / dist) * light_weight + moon_dx * (1.0 - light_weight * 0.5);
            let dir_y = (dy / dist) * light_weight + moon_dy * (1.0 - light_weight * 0.5);
            let dir_len = dir_x.hypot(dir_y).max(0.001);
            let norm_dx = dir_x / dir_len;
            let norm_dy = dir_y / dir_len;

            // Shadow ellipse offset away from light with smooth directional skew
            let shadow_len = (dist * 0.14).clamp(2.5, 13.0);
            let shadow_x = scr_cx + norm_dx * shadow_len;
            let shadow_y = scr_cy + norm_dy * shadow_len * 0.45;

            let radius_x = (caster.width * 0.58).max(3.5);
            let radius_y = (caster.height * 0.28).max(2.5);
            let skew_per_row = norm_dx * 0.26;
            let core_alpha = 148.0 * (0.72 + light_weight * 0.28);

            let y_min = ((shadow_y - radius_y).floor() as i32).max(0);
            let y_max = ((shadow_y + radius_y).ceil() as i32).min(fb.height as i32 - 1);
            let skew_pad = (skew_per_row.abs() * radius_y).ceil();
            let x_min_all = ((shadow_x - radius_x - skew_pad).floor() as i32).max(0);
            let x_max_all = ((shadow_x + radius_x + skew_pad).ceil() as i32).min(fb.width as i32 - 1);

            for sy in y_min..=y_max {
                let dy_f = sy as f32 - shadow_y;
                let ny = dy_f / radius_y;
                let ny2 = ny * ny;
                if ny2 >= 1.0 {
                    continue;
                }
                let row_skew = skew_per_row * (-dy_f);
                let row_start = sy as usize * fb.width;

                for sx in x_min_all..=x_max_all {
                    let nx = (sx as f32 - shadow_x - row_skew) / radius_x;
                    let r2 = nx * nx + ny2;
                    if r2 >= 1.0 {
                        continue;
                    }
                    let falloff = (1.0 - r2).powf(1.45);
                    let a = (core_alpha * falloff).round() as u8;
                    if a > 0 {
                        let idx = row_start + sx as usize;
                        fb.pixels[idx] = Color::rgba(5, 6, 11, a).blend_over(fb.pixels[idx]);
                    }
                }
            }
        }
    }

    /// Applies dynamic radial lighting and ambient illumination pass across the framebuffer,
    /// reusing `scratch` buffers and culling lights per scanline.
    pub fn apply_lighting_cached(
        &self,
        fb: &mut Framebuffer,
        lights: &[PointLight],
        cam_x: i32,
        cam_y: i32,
        time_secs: f32,
        scratch: &mut LightingScratch,
    ) {
        // Enforce a gentle readability floor so silhouettes and characters never melt into black.
        let amb_r = (self.ambient.r.max(76) as f32) * (1.0 / 255.0);
        let amb_g = (self.ambient.g.max(82) as f32) * (1.0 / 255.0);
        let amb_b = (self.ambient.b.max(102) as f32) * (1.0 / 255.0);

        let w = fb.width;
        let h = fb.height;
        let common_flicker = (time_secs * 37.0).sin() * 0.16;
        scratch.visible_lights.clear();
        for light in lights {
            let x = light.x - cam_x as f32;
            let y = light.y - cam_y as f32;
            let flicker = 1.0
                + light.flicker_amount
                    * ((time_secs * 14.0 + light.x * 0.1).sin() * 0.45
                        + (time_secs * 23.0 + light.y * 0.1).cos() * 0.28
                        + common_flicker);
            let radius = light.radius * flicker;
            if radius > 0.0
                && x + radius >= 0.0
                && y + radius >= 0.0
                && x - radius < w as f32
                && y - radius < h as f32
            {
                scratch.visible_lights.push((
                    x,
                    y,
                    radius * radius,
                    1.0 / radius,
                    (light.color.r as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                    (light.color.g as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                    (light.color.b as f32 * (1.0 / 255.0)) * light.intensity * 1.45,
                ));
            }
        }

        let lut = tone_map_lut();
        if scratch.row_gain.len() != w {
            scratch.row_gain.resize(w, [amb_r, amb_g, amb_b]);
        }

        for y in 0..h {
            let scr_y = y as f32;
            let row_offset = y * w;
            // Cull lights whose vertical ellipsoid slice does not reach this scanline
            // and precompute exact horizontal chord bounds [x0, x1].
            scratch.row_lights.clear();
            for &(lx, ly, eff_r2, inv_r, lr, lg, lb) in &scratch.visible_lights {
                let dy = (scr_y - ly) * 1.4; // 2.5D vertical perspective flattening
                let dy2 = dy * dy;
                if dy2 < eff_r2 {
                    let half_span = (eff_r2 - dy2).sqrt();
                    let x0 = ((lx - half_span).floor().max(0.0) as usize).min(w);
                    let x1 = ((lx + half_span).ceil().max(0.0) as usize).min(w);
                    if x0 < x1 {
                        scratch.row_lights.push(RowLight {
                            lx,
                            dy2,
                            eff_r2,
                            inv_r,
                            lr,
                            lg,
                            lb,
                            x0,
                            x1,
                        });
                    }
                }
            }

            if scratch.row_lights.is_empty() {
                let row = &mut fb.pixels[row_offset..row_offset + w];
                for pixel in row.iter_mut() {
                    *pixel = Color {
                        r: tone_map_fast(lut, pixel.r as f32 * amb_r),
                        g: tone_map_fast(lut, pixel.g as f32 * amb_g),
                        b: tone_map_fast(lut, pixel.b as f32 * amb_b),
                        a: pixel.a,
                    };
                }
                continue;
            }

            let gains = &mut scratch.row_gain[..w];
            gains.fill([amb_r, amb_g, amb_b]);
            for light in &scratch.row_lights {
                for (x, gain) in gains[light.x0..light.x1].iter_mut().enumerate() {
                    let dx = (light.x0 + x) as f32 - light.lx;
                    let dist2 = dx * dx + light.dy2;
                    if dist2 < light.eff_r2 {
                        let t = 1.0 - dist2.sqrt() * light.inv_r;
                        let falloff = t * t * (1.3 - 0.3 * t);
                        gain[0] += light.lr * falloff;
                        gain[1] += light.lg * falloff;
                        gain[2] += light.lb * falloff;
                    }
                }
            }

            let row = &mut fb.pixels[row_offset..row_offset + w];
            for (pixel, gain) in row.iter_mut().zip(gains.iter()) {
                *pixel = Color {
                    r: tone_map_fast(lut, pixel.r as f32 * gain[0]),
                    g: tone_map_fast(lut, pixel.g as f32 * gain[1]),
                    b: tone_map_fast(lut, pixel.b as f32 * gain[2]),
                    a: pixel.a,
                };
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
        let mut scratch = LightingScratch::default();
        self.apply_lighting_cached(fb, lights, cam_x, cam_y, time_secs, &mut scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aces_tone_mapping_rolls_off_highlights_without_clipping() {
        let dark = tone_map_channel(24.0);
        let mid = tone_map_channel(128.0);
        let hot = tone_map_channel(255.0);
        let over = tone_map_channel(600.0);
        assert!(dark > 10 && mid > dark && hot > mid && over >= hot);
        // Overlapping bright orange light preserves warmth instead of flat white clipping.
        let r = tone_map_channel(255.0 * 2.0);
        let g = tone_map_channel(140.0 * 2.0);
        let b = tone_map_channel(40.0 * 2.0);
        assert!(r > g && g > b && r < 252);
    }

    #[test]
    fn soft_shadow_fades_smoothly_from_core_to_edge() {
        let mut fb = Framebuffer::new(60, 40);
        fb.clear(Color::rgb(120, 120, 120));
        let engine = LightingEngine::new();
        let light = PointLight {
            x: 10.0,
            y: 20.0,
            radius: 80.0,
            intensity: 1.0,
            color: Color::WHITE,
            flicker_amount: 0.0,
        };
        let caster = ShadowCaster {
            x: 30.0,
            y: 20.0,
            width: 14.0,
            height: 16.0,
        };
        engine.render_shadows(&mut fb, &light, &[caster], 0, 0);
        let center_luma = fb.get_pixel(33, 20).unwrap().r;
        let edge_luma = fb.get_pixel(40, 20).unwrap().r;
        assert!(center_luma < 90, "expected dark shadow core, got {center_luma}");
        assert!(edge_luma > center_luma, "expected feathered edge brighter than core");
    }
}
