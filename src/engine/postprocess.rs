use super::color::Color;
use super::framebuffer::Framebuffer;

/// Reusable scratch buffers and LUTs for zero-allocation post-processing passes.
#[derive(Debug, Default)]
pub struct PostProcessScratch {
    vignette_key: (usize, usize, u32),
    vignette_lut: Vec<f32>,
    bloom_radius: usize,
    bloom_weights: Vec<f32>,
    bloom_horiz: Vec<[f32; 3]>,
    bloom_blurred: Vec<[f32; 3]>,
    fog_wave1: Vec<f32>,
    fog_cos_x: Vec<f32>,
    fog_sin_x: Vec<f32>,
}

impl PostProcessScratch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure_vignette_lut(&mut self, width: usize, height: usize, strength: f32) -> &[f32] {
        let key = (width, height, strength.to_bits());
        if self.vignette_key != key || self.vignette_lut.len() != width * height {
            self.vignette_key = key;
            self.vignette_lut.clear();
            self.vignette_lut.reserve(width * height);
            let cx = width as f32 * 0.5;
            let cy = height as f32 * 0.5;
            let max_dist = (cx * cx + cy * cy).sqrt().max(1.0);
            for y in 0..height {
                let dy = y as f32 - cy;
                let dy2 = dy * dy;
                for x in 0..width {
                    let dx = x as f32 - cx;
                    let norm = ((dx * dx + dy2).sqrt() / max_dist).clamp(0.0, 1.0);
                    let factor = 1.0 - (norm.powf(2.2) * strength).clamp(0.0, 0.85);
                    self.vignette_lut.push(factor);
                }
            }
        }
        &self.vignette_lut
    }

    fn ensure_bloom_kernel(&mut self, radius: usize) {
        if self.bloom_radius == radius && self.bloom_weights.len() == radius * 2 + 1 {
            return;
        }
        self.bloom_radius = radius;
        self.bloom_weights.clear();
        let r_i = radius as i32;
        let sigma = (radius as f32 * 0.55).max(0.8);
        let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
        let mut w_sum = 0.0f32;
        for d in -r_i..=r_i {
            let wt = (-(d * d) as f32 * inv_2s2).exp();
            self.bloom_weights.push(wt);
            w_sum += wt;
        }
        for wt in &mut self.bloom_weights {
            *wt /= w_sum;
        }
    }

    pub fn bloom_buffer_bytes(&self) -> usize {
        (self.bloom_horiz.capacity() + self.bloom_blurred.capacity())
            * std::mem::size_of::<[f32; 3]>()
    }
}

pub struct PostProcessor;

impl PostProcessor {
    /// Applies subtle circular vignette using a cached per-resolution LUT.
    pub fn apply_vignette_cached(
        fb: &mut Framebuffer,
        strength: f32,
        scratch: &mut PostProcessScratch,
    ) {
        if strength <= 0.0 || fb.width == 0 || fb.height == 0 {
            return;
        }
        let lut = scratch.ensure_vignette_lut(fb.width, fb.height, strength);
        for (p, &factor) in fb.pixels.iter_mut().zip(lut.iter()) {
            p.r = (p.r as f32 * factor) as u8;
            p.g = (p.g as f32 * factor) as u8;
            p.b = (p.b as f32 * factor) as u8;
        }
    }

    /// Applies subtle circular vignette to darken edges and focus center view.
    pub fn apply_vignette(fb: &mut Framebuffer, strength: f32) {
        let mut scratch = PostProcessScratch::new();
        Self::apply_vignette_cached(fb, strength, &mut scratch);
    }

    /// Renders drifting ground fog bands using reused trig tables and angle-addition
    /// (`cos(x+y) = cos(x)cos(y) - sin(x)sin(y)`) so the pixel loop runs zero trig calls.
    pub fn apply_drifting_fog_cached(
        fb: &mut Framebuffer,
        time_secs: f32,
        scratch: &mut PostProcessScratch,
    ) {
        let fog_color = Color::rgb(38, 52, 74);
        let w = fb.width;
        let h = fb.height;
        if w == 0 || h == 0 {
            return;
        }
        let start_y = h / 3;
        let inv_span = 1.0 / (h as f32 * 0.67).max(1.0);

        scratch.fog_wave1.clear();
        scratch.fog_cos_x.clear();
        scratch.fog_sin_x.clear();
        for x in 0..w {
            let xf = x as f32;
            scratch.fog_wave1.push((xf * 0.08 + time_secs * 0.65).sin());
            let (sx, cx) = (xf * 0.03 - time_secs * 0.35).sin_cos();
            scratch.fog_cos_x.push(cx);
            scratch.fog_sin_x.push(sx);
        }

        for y in start_y..h {
            let row_offset = y * w;
            let raw_y = ((y as f32 - start_y as f32) * inv_span).clamp(0.0, 1.0);
            let y_factor = raw_y * raw_y * (3.0 - 2.0 * raw_y);
            let (sin_y, cos_y) = (y as f32 * 0.1).sin_cos();
            let scale_alpha = y_factor * 38.0;

            for x in 0..w {
                let wave2 = scratch.fog_cos_x[x] * cos_y - scratch.fog_sin_x[x] * sin_y;
                let density = ((scratch.fog_wave1[x] + wave2) * 0.5 + 0.5).powi(2);

                let fog_alpha = (density * scale_alpha).clamp(0.0, 42.0) as u8;
                if fog_alpha > 0 {
                    let idx = row_offset + x;
                    let fog = Color::rgba(fog_color.r, fog_color.g, fog_color.b, fog_alpha);
                    fb.pixels[idx] = fog.blend_over(fb.pixels[idx]);
                }
            }
        }
    }

    /// Renders drifting ground fog bands with smooth sine displacement.
    pub fn apply_drifting_fog(fb: &mut Framebuffer, time_secs: f32) {
        let mut scratch = PostProcessScratch::new();
        Self::apply_drifting_fog_cached(fb, time_secs, &mut scratch);
    }

    /// Adds a subtle static 4x4 ordered anti-banding dither instead of harsh flickering noise.
    /// This keeps color gradients smooth without causing every terminal cell to churn each frame.
    pub fn apply_film_grain(fb: &mut Framebuffer, _frame_seed: u64) {
        const BAYER4: [i32; 16] = [
            -2, 1, -1, 2,
             2, -1, 1, -2,
            -1, 2, -2, 1,
             1, -2, 2, -1,
        ];
        let w = fb.width;
        for y in 0..fb.height {
            let row_offset = y * w;
            let by = (y & 3) * 4;
            for x in 0..w {
                let dither = BAYER4[by + (x & 3)];
                let p = &mut fb.pixels[row_offset + x];
                p.r = (p.r as i32 + dither).clamp(0, 255) as u8;
                p.g = (p.g as i32 + dither).clamp(0, 255) as u8;
                p.b = (p.b as i32 + dither).clamp(0, 255) as u8;
            }
        }
    }

    /// Zero-allocation variant of [`Self::apply_emissive_bloom`] reusing `scratch`.
    pub fn apply_emissive_bloom_cached(
        fb: &mut Framebuffer,
        threshold: u8,
        strength: f32,
        radius: usize,
        scratch: &mut PostProcessScratch,
    ) {
        let w = fb.width;
        let h = fb.height;
        if w == 0 || h == 0 || radius == 0 || strength <= 0.0 {
            return;
        }
        let thr = f32::from(threshold);
        let inv_span = 1.0 / (255.0 - thr).max(1.0);
        let r_i = radius as i32;

        scratch.ensure_bloom_kernel(radius);
        let len = w * h;
        if scratch.bloom_horiz.len() != len {
            scratch.bloom_horiz.resize(len, [0.0; 3]);
        }
        scratch.bloom_horiz.fill([0.0; 3]);
        if scratch.bloom_blurred.len() != len {
            scratch.bloom_blurred.resize(len, [0.0; 3]);
        }
        scratch.bloom_blurred.fill([0.0; 3]);

        // Sparse scatter passes: most pixels in a dark-fantasy scene sit below threshold.
        let weights = &scratch.bloom_weights;
        let horiz = &mut scratch.bloom_horiz;
        let mut any_emissive = false;
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let p = fb.pixels[row + x];
                let peak = p.r.max(p.g).max(p.b);
                if peak <= threshold {
                    continue;
                }
                any_emissive = true;
                let excess = (f32::from(peak) - thr) * inv_span;
                let sr = f32::from(p.r) * excess;
                let sg = f32::from(p.g) * excess;
                let sb = f32::from(p.b) * excess;
                let x0 = (x as i32 - r_i).max(0) as usize;
                let x1 = (x as i32 + r_i).min(w as i32 - 1) as usize;
                for nx in x0..=x1 {
                    let wt = weights[(nx as i32 - x as i32 + r_i) as usize];
                    let dst = &mut horiz[row + nx];
                    dst[0] += sr * wt;
                    dst[1] += sg * wt;
                    dst[2] += sb * wt;
                }
            }
        }
        if !any_emissive {
            return;
        }

        let blurred = &mut scratch.bloom_blurred;
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let src = horiz[row + x];
                if src[0] + src[1] + src[2] < 0.25 {
                    continue;
                }
                let y0 = (y as i32 - r_i).max(0) as usize;
                let y1 = (y as i32 + r_i).min(h as i32 - 1) as usize;
                for ny in y0..=y1 {
                    let wt = weights[(ny as i32 - y as i32 + r_i) as usize];
                    let dst = &mut blurred[ny * w + x];
                    dst[0] += src[0] * wt;
                    dst[1] += src[1] * wt;
                    dst[2] += src[2] * wt;
                }
            }
        }

        for (pixel, glow) in fb.pixels.iter_mut().zip(blurred.iter()) {
            if glow[0] + glow[1] + glow[2] < 0.25 {
                continue;
            }
            pixel.r = (f32::from(pixel.r) + glow[0] * strength).min(255.0).round() as u8;
            pixel.g = (f32::from(pixel.g) + glow[1] * strength).min(255.0).round() as u8;
            pixel.b = (f32::from(pixel.b) + glow[2] * strength).min(255.0).round() as u8;
        }
    }

    /// Small-radius thresholded separable bloom that adds a tight halo strictly around
    /// bright/emissive pixels (bonfires, weak-point sacs, mushrooms, loot orbs, spells)
    /// while leaving dark scene interiors crisp and low-churn.
    pub fn apply_emissive_bloom(fb: &mut Framebuffer, threshold: u8, strength: f32, radius: usize) {
        let mut scratch = PostProcessScratch::new();
        Self::apply_emissive_bloom_cached(fb, threshold, strength, radius, &mut scratch);
    }

    /// Applies a full-screen fade overlay with a given color and alpha (0.0 to 1.0).
    pub fn apply_fade(fb: &mut Framebuffer, color: Color, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fade_col = Color::rgba(color.r, color.g, color.b, a);

        fb.map_colors(|pixel| fade_col.blend_over(pixel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emissive_bloom_halos_bright_pixels_without_lifting_dark_background() {
        let mut fb = Framebuffer::new(24, 24);
        fb.clear(Color::rgb(20, 24, 34));
        fb.set_pixel(12, 12, Color::rgb(255, 190, 80));
        PostProcessor::apply_emissive_bloom(&mut fb, 180, 0.8, 2);
        let neighbor = fb.get_pixel(13, 12).unwrap();
        let far = fb.get_pixel(2, 2).unwrap();
        assert!(neighbor.r > 25 && neighbor.g > 24, "expected tight warm bloom halo, got {neighbor:?}");
        assert_eq!(far, Color::rgb(20, 24, 34), "dark scene pixels must remain untouched");
    }

    #[test]
    fn post_process_scratch_matches_reference_and_reuses_buffers() {
        let mut fb_a = Framebuffer::new(48, 36);
        fb_a.clear(Color::rgb(42, 48, 66));
        fb_a.set_pixel(24, 18, Color::rgb(255, 200, 96));
        let mut fb_b = fb_a.clone();
        let mut scratch = PostProcessScratch::new();

        PostProcessor::apply_emissive_bloom_cached(&mut fb_a, 185, 0.44, 3, &mut scratch);
        let cap_after_first = scratch.bloom_buffer_bytes();
        PostProcessor::apply_drifting_fog_cached(&mut fb_a, 1.25, &mut scratch);
        PostProcessor::apply_vignette_cached(&mut fb_a, 0.38, &mut scratch);

        // Second pass must reuse allocations cleanly with exact parity.
        PostProcessor::apply_emissive_bloom_cached(&mut fb_b, 185, 0.44, 3, &mut scratch);
        assert_eq!(scratch.bloom_buffer_bytes(), cap_after_first);
        PostProcessor::apply_drifting_fog_cached(&mut fb_b, 1.25, &mut scratch);
        PostProcessor::apply_vignette_cached(&mut fb_b, 0.38, &mut scratch);

        for (a, b) in fb_a.pixels.iter().zip(fb_b.pixels.iter()) {
            assert!(
                a.r.abs_diff(b.r) <= 1 && a.g.abs_diff(b.g) <= 1 && a.b.abs_diff(b.b) <= 1,
                "scratch pass drifted: {a:?} vs {b:?}"
            );
        }
    }
}
