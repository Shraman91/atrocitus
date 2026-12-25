use super::color::Color;
use super::framebuffer::Framebuffer;

pub struct PostProcessor;

impl PostProcessor {
    /// Applies subtle circular vignette to darken edges and focus center view.
    pub fn apply_vignette(fb: &mut Framebuffer, strength: f32) {
        let w = fb.width as f32;
        let h = fb.height as f32;
        let cx = w * 0.5;
        let cy = h * 0.5;
        let max_dist = (cx * cx + cy * cy).sqrt();

        for y in 0..fb.height {
            let row_offset = y * fb.width;
            let dy = y as f32 - cy;

            for x in 0..fb.width {
                let dx = x as f32 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let norm = (dist / max_dist).clamp(0.0, 1.0);
                let factor = 1.0 - (norm.powf(2.2) * strength).clamp(0.0, 0.85);

                let idx = row_offset + x;
                let p = fb.pixels[idx];
                fb.pixels[idx] = Color {
                    r: (p.r as f32 * factor) as u8,
                    g: (p.g as f32 * factor) as u8,
                    b: (p.b as f32 * factor) as u8,
                    a: p.a,
                };
            }
        }
    }

    /// Renders drifting ground fog bands with smooth sine displacement.
    pub fn apply_drifting_fog(fb: &mut Framebuffer, time_secs: f32) {
        let fog_color = Color::rgb(38, 52, 74);
        let w = fb.width;
        let h = fb.height;
        let start_y = h / 3;
        let inv_span = 1.0 / (h as f32 * 0.67).max(1.0);

        // Precompute horizontal wave term once per column instead of per pixel.
        let wave1: Vec<f32> = (0..w)
            .map(|x| ((x as f32 * 0.08) + time_secs * 0.65).sin())
            .collect();
        let x_phase: Vec<f32> = (0..w)
            .map(|x| (x as f32 * 0.03) - time_secs * 0.35)
            .collect();

        for y in start_y..h {
            let row_offset = y * w;
            let raw_y = ((y as f32 - start_y as f32) * inv_span).clamp(0.0, 1.0);
            let y_factor = raw_y * raw_y * (3.0 - 2.0 * raw_y);
            let y_phase = y as f32 * 0.1;

            for x in 0..w {
                let wave2 = (x_phase[x] + y_phase).cos();
                let density = ((wave1[x] + wave2) * 0.5 + 0.5).powi(2);

                let fog_alpha = (density * y_factor * 38.0).clamp(0.0, 42.0) as u8;
                if fog_alpha > 0 {
                    let idx = row_offset + x;
                    let fog = Color::rgba(fog_color.r, fog_color.g, fog_color.b, fog_alpha);
                    fb.pixels[idx] = fog.blend_over(fb.pixels[idx]);
                }
            }
        }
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

    /// Small-radius thresholded separable bloom that adds a tight halo strictly around
    /// bright/emissive pixels (bonfires, weak-point sacs, mushrooms, loot orbs, spells)
    /// while leaving dark scene interiors crisp and low-churn.
    pub fn apply_emissive_bloom(fb: &mut Framebuffer, threshold: u8, strength: f32, radius: usize) {
        let w = fb.width;
        let h = fb.height;
        if w == 0 || h == 0 || radius == 0 || strength <= 0.0 {
            return;
        }
        let thr = f32::from(threshold);
        let inv_span = 1.0 / (255.0 - thr).max(1.0);
        let r_i = radius as i32;

        // Precompute normalized Gaussian weights for the small kernel.
        let sigma = (radius as f32 * 0.55).max(0.8);
        let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
        let mut weights = Vec::with_capacity(radius * 2 + 1);
        let mut w_sum = 0.0f32;
        for d in -r_i..=r_i {
            let wt = (-(d * d) as f32 * inv_2s2).exp();
            weights.push(wt);
            w_sum += wt;
        }
        for wt in &mut weights {
            *wt /= w_sum;
        }

        // Sparse scatter passes: most pixels in a dark-fantasy scene sit below threshold.
        let len = w * h;
        let mut horiz = vec![[0.0f32; 3]; len];
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let p = fb.pixels[row + x];
                let peak = p.r.max(p.g).max(p.b);
                if peak <= threshold {
                    continue;
                }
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

        let mut blurred = vec![[0.0f32; 3]; len];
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

        for (pixel, glow) in fb.pixels.iter_mut().zip(blurred) {
            if glow[0] + glow[1] + glow[2] < 0.25 {
                continue;
            }
            pixel.r = (f32::from(pixel.r) + glow[0] * strength).min(255.0).round() as u8;
            pixel.g = (f32::from(pixel.g) + glow[1] * strength).min(255.0).round() as u8;
            pixel.b = (f32::from(pixel.b) + glow[2] * strength).min(255.0).round() as u8;
        }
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
}
