use super::color::Color;

fn midpoint(a: Color, b: Color) -> Color {
    let avg = |a: u8, b: u8| u16::from(a).midpoint(u16::from(b) + 1) as u8;
    Color::rgba(avg(a.r, b.r), avg(a.g, b.g), avg(a.b, b.b), avg(a.a, b.a))
}

/// 2D grid of logical RGB pixels.
/// The logical pixel resolution is (term_width x term_height * 2).
#[derive(Debug, Clone)]
pub struct Framebuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
    detail: Option<Box<Framebuffer>>,
    detail_ready: bool,
    pub(crate) emissive_marks: Vec<(usize, Color)>,
}

impl Framebuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![Color::BLACK; width * height],
            detail: None,
            detail_ready: false,
            emissive_marks: Vec::new(),
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        self.detail_ready = false;
        self.emissive_marks.clear();
        self.width = width;
        self.height = height;
        self.pixels.resize(width * height, Color::BLACK);
    }

    #[inline]
    pub fn clear(&mut self, color: Color) {
        self.detail_ready = false;
        self.emissive_marks.clear();
        self.pixels.fill(color);
    }

    /// Two samples per logical pixel on each axis. The scene still uses logical coordinates.
    pub fn begin_detail(&mut self) -> &mut Self {
        self.detail_ready = false;
        let (w, h) = (self.width * 2, self.height * 2);
        let detail = self.detail.get_or_insert_with(|| Box::new(Self::new(w, h)));
        if (detail.width, detail.height) != (w, h) {
            detail.resize(w, h);
        }
        detail
    }

    /// Upscales the logical framebuffer into the 2x2 quadrant detail buffer using
    /// edge-directed Scale2x/EPX bevels on silhouettes while keeping sprite interiors,
    /// eyes, and flat regions crisp. Also remaps emissive `glows` indices into detail space.
    pub fn upscale_edge_directed_to_detail(
        &mut self,
        glows: &[(usize, Color)],
    ) -> (&mut Self, Vec<(usize, Color)>) {
        let mut src_scratch = Vec::new();
        let mut is_glow_scratch = Vec::new();
        let mut detail_glows = Vec::new();
        let detail = self.upscale_edge_directed_to_detail_with_scratch(
            glows,
            &mut src_scratch,
            &mut is_glow_scratch,
            &mut detail_glows,
        );
        (detail, detail_glows)
    }

    /// Zero-allocation variant of [`Self::upscale_edge_directed_to_detail`] reusing caller scratch buffers.
    pub fn upscale_edge_directed_to_detail_with_scratch(
        &mut self,
        glows: &[(usize, Color)],
        src_scratch: &mut Vec<Color>,
        is_glow_scratch: &mut Vec<bool>,
        detail_glows: &mut Vec<(usize, Color)>,
    ) -> &mut Self {
        let w = self.width;
        let h = self.height;
        let len = w * h;
        let dw = w * 2;

        detail_glows.clear();
        if detail_glows.capacity() < glows.len() * 4 {
            detail_glows.reserve(glows.len() * 4 - detail_glows.capacity());
        }
        is_glow_scratch.clear();
        is_glow_scratch.resize(len, false);
        for &(idx, col) in glows {
            if idx < self.pixels.len() && self.pixels[idx] == col {
                is_glow_scratch[idx] = true;
            }
        }

        let near = |a: Color, b: Color| {
            a.r.abs_diff(b.r) as u16 + a.g.abs_diff(b.g) as u16 + a.b.abs_diff(b.b) as u16 <= 22
        };

        src_scratch.clear();
        src_scratch.extend_from_slice(&self.pixels);
        self.detail_ready = false;
        let detail = self
            .detail
            .get_or_insert_with(|| Box::new(Self::new(dw, h * 2)));
        if (detail.width, detail.height) != (dw, h * 2) {
            detail.resize(dw, h * 2);
        }

        for y in 0..h {
            let y_up = y.saturating_sub(1);
            let y_dn = (y + 1).min(h - 1);
            for x in 0..w {
                let x_lt = x.saturating_sub(1);
                let x_rt = (x + 1).min(w - 1);
                let idx = y * w + x;
                let p = src_scratch[idx];
                let u = src_scratch[y_up * w + x];
                let d = src_scratch[y_dn * w + x];
                let l = src_scratch[y * w + x_lt];
                let r = src_scratch[y * w + x_rt];

                let (mut e0, mut e1, mut e2, mut e3) = (p, p, p, p);
                if !is_glow_scratch[idx] && !near(u, d) && !near(l, r) {
                    if near(l, u) && !near(l, p) {
                        e0 = l.lerp(u, 0.5);
                    }
                    if near(u, r) && !near(r, p) {
                        e1 = u.lerp(r, 0.5);
                    }
                    if near(l, d) && !near(l, p) {
                        e2 = l.lerp(d, 0.5);
                    }
                    if near(d, r) && !near(r, p) {
                        e3 = d.lerp(r, 0.5);
                    }
                }

                let top = (y * 2) * dw + x * 2;
                let bot = top + dw;
                detail.pixels[top] = e0;
                detail.pixels[top + 1] = e1;
                detail.pixels[bot] = e2;
                detail.pixels[bot + 1] = e3;

                if is_glow_scratch[idx] {
                    detail_glows.push((top, p));
                    detail_glows.push((top + 1, p));
                    detail_glows.push((bot, p));
                    detail_glows.push((bot + 1, p));
                }
            }
        }
        detail
    }

    pub fn resolve_detail(&mut self) {
        let Some(detail) = self.detail.as_deref() else {
            return;
        };
        for (y, row) in self.pixels.chunks_exact_mut(self.width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let [left, right] = detail.sample_pair(x, y);
                *pixel = midpoint(left, right);
            }
        }
        self.detail_ready = true;
    }

    pub fn detail(&self) -> Option<&Self> {
        self.detail.as_deref().filter(|_| self.detail_ready)
    }

    /// Crossfades world buffers, preserving logical overlays over any detail samples.
    pub fn blend_world(&mut self, other: &Self, amount: f32) {
        debug_assert_eq!((self.width, self.height), (other.width, other.height));
        let (Some(detail), Some(other_detail)) = (
            self.detail.as_deref_mut().filter(|_| self.detail_ready),
            other.detail(),
        ) else {
            self.detail_ready = false;
            for (from, &to) in self.pixels.iter_mut().zip(&other.pixels) {
                *from = from.lerp(to, amount);
            }
            return;
        };
        for (y, row) in self.pixels.chunks_exact(self.width).enumerate() {
            for (x, &logical) in row.iter().enumerate() {
                let [left, right] = detail.sample_pair(x, y);
                let override_detail = midpoint(left, right) != logical;
                let start = y * 2 * detail.width + x * 2;
                for index in [start, start + 1, start + detail.width, start + detail.width + 1] {
                    let from = if override_detail { logical } else { detail.pixels[index] };
                    detail.pixels[index] = from.lerp(other_detail.pixels[index], amount);
                }
            }
        }
        self.resolve_detail();
    }

    pub fn map_colors(&mut self, map: impl Fn(Color) -> Color) {
        if let Some(detail) = self.detail.as_deref_mut().filter(|_| self.detail_ready) {
            for (y, row) in self.pixels.chunks_exact_mut(self.width).enumerate() {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let [left, right] = detail.sample_pair(x, y);
                    if midpoint(left, right) != *pixel {
                        let i = 2 * (y * detail.width + x);
                        detail.pixels[i..i + 2].fill(*pixel);
                        let i = i + detail.width;
                        detail.pixels[i..i + 2].fill(*pixel);
                    }
                }
            }
            for pixel in &mut detail.pixels {
                *pixel = map(*pixel);
            }
            self.resolve_detail();
        } else {
            for pixel in &mut self.pixels {
                *pixel = map(*pixel);
            }
        }
    }

    fn sample_pair(&self, x: usize, y: usize) -> [Color; 2] {
        let i = 2 * (y * self.width + x);
        [
            midpoint(self.pixels[i], self.pixels[i + self.width]),
            midpoint(self.pixels[i + 1], self.pixels[i + 1 + self.width]),
        ]
    }

    pub fn quadrants(&self, x: usize, row: usize) -> Option<[Color; 4]> {
        let detail = self.detail()?;
        let y = row * 2;
        let mut top = detail.sample_pair(x, y);
        let mut bottom = detail.sample_pair(x, y + 1);
        // Logical overlays (e.g. the cursor) replace just the samples they touch.
        let top_pixel = self.pixels[y * self.width + x];
        let bottom_pixel = self.pixels[(y + 1) * self.width + x];
        if midpoint(top[0], top[1]) != top_pixel {
            top = [top_pixel; 2];
        }
        if midpoint(bottom[0], bottom[1]) != bottom_pixel {
            bottom = [bottom_pixel; 2];
        }
        Some([top[0], top[1], bottom[0], bottom[1]])
    }

    /// Returns the native 2×4 subcell samples (row-major) for Braille rendering when detail is active.
    pub fn braille_samples(&self, x: usize, row: usize) -> Option<[Color; 8]> {
        let detail = self.detail()?;
        let y_log = row * 2;
        let top_log = self.pixels[y_log * self.width + x];
        let bot_log = self.pixels[(y_log + 1) * self.width + x];
        let top_pair = detail.sample_pair(x, y_log);
        let bot_pair = detail.sample_pair(x, y_log + 1);
        let top_override = midpoint(top_pair[0], top_pair[1]) != top_log;
        let bot_override = midpoint(bot_pair[0], bot_pair[1]) != bot_log;

        let dx = x * 2;
        let dy = row * 4;
        let dw = detail.width;
        let mut out = [Color::BLACK; 8];
        for r in 0..4 {
            let over = if r < 2 {
                top_override.then_some(top_log)
            } else {
                bot_override.then_some(bot_log)
            };
            let base = (dy + r) * dw + dx;
            out[r * 2] = over.unwrap_or(detail.pixels[base]);
            out[r * 2 + 1] = over.unwrap_or(detail.pixels[base + 1]);
        }
        Some(out)
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && (x as usize) < self.width && y >= 0 && (y as usize) < self.height
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<Color> {
        if self.in_bounds(x, y) {
            Some(self.pixels[y as usize * self.width + x as usize])
        } else {
            None
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if self.in_bounds(x, y) {
            let idx = y as usize * self.width + x as usize;
            self.pixels[idx] = color;
        }
    }

    pub(crate) fn set_overlay_quad(&mut self, x: i32, y: i32, samples: [Color; 4]) {
        let [tl, tr, bl, br] = samples;
        self.set_pixel(x, y, midpoint(midpoint(tl, bl), midpoint(tr, br)));
        if let Some(detail) = self.detail.as_deref_mut().filter(|_| self.detail_ready) {
            detail.set_pixel(x * 2, y * 2, tl);
            detail.set_pixel(x * 2 + 1, y * 2, tr);
            detail.set_pixel(x * 2, y * 2 + 1, bl);
            detail.set_pixel(x * 2 + 1, y * 2 + 1, br);
        }
    }

    #[inline]
    pub fn set_pixel_blend(&mut self, x: i32, y: i32, color: Color) {
        if self.in_bounds(x, y) {
            let idx = y as usize * self.width + x as usize;
            self.pixels[idx] = color.blend_over(self.pixels[idx]);
        }
    }

    #[inline]
    pub fn set_pixel_add(&mut self, x: i32, y: i32, color: Color) {
        if self.in_bounds(x, y) {
            let idx = y as usize * self.width + x as usize;
            self.pixels[idx] = color.blend_add(self.pixels[idx]);
        }
    }

    #[inline]
    pub fn set_pixel_multiply(&mut self, x: i32, y: i32, color: Color) {
        if self.in_bounds(x, y) {
            let idx = y as usize * self.width + x as usize;
            self.pixels[idx] = self.pixels[idx].blend_multiply(color);
        }
    }

    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color, filled: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        if filled {
            let x_start = x.max(0);
            let x_end = (x + w).min(self.width as i32);
            let y_start = y.max(0);
            let y_end = (y + h).min(self.height as i32);

            for cy in y_start..y_end {
                let row_start = cy as usize * self.width;
                for cx in x_start..x_end {
                    let idx = row_start + cx as usize;
                    self.pixels[idx] = if color.a == 255 {
                        color
                    } else {
                        color.blend_over(self.pixels[idx])
                    };
                }
            }
        } else {
            self.draw_line(x, y, x + w - 1, y, color);
            self.draw_line(x, y + h - 1, x + w - 1, y + h - 1, color);
            self.draw_line(x, y, x, y + h - 1, color);
            self.draw_line(x + w - 1, y, x + w - 1, y + h - 1, color);
        }
    }

    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Color) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel_blend(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_circle(&mut self, cx: i32, cy: i32, r: i32, color: Color, filled: bool) {
        if r <= 0 {
            self.set_pixel_blend(cx, cy, color);
            return;
        }

        if filled {
            let y_min = (cy - r).max(0);
            let y_max = (cy + r).min(self.height as i32 - 1);
            let r2 = r * r;

            for y in y_min..=y_max {
                let dy = y - cy;
                let dx_max = ((r2 - dy * dy) as f32).sqrt().round() as i32;
                let x_min = (cx - dx_max).max(0);
                let x_max = (cx + dx_max).min(self.width as i32 - 1);

                let row_start = y as usize * self.width;
                for x in x_min..=x_max {
                    let idx = row_start + x as usize;
                    self.pixels[idx] = color.blend_over(self.pixels[idx]);
                }
            }
        } else {
            let mut x = r;
            let mut y = 0;
            let mut err = 0;

            while x >= y {
                self.set_pixel_blend(cx + x, cy + y, color);
                self.set_pixel_blend(cx + y, cy + x, color);
                self.set_pixel_blend(cx - y, cy + x, color);
                self.set_pixel_blend(cx - x, cy + y, color);
                self.set_pixel_blend(cx - x, cy - y, color);
                self.set_pixel_blend(cx - y, cy - x, color);
                self.set_pixel_blend(cx + y, cy - x, color);
                self.set_pixel_blend(cx + x, cy - y, color);

                if err <= 0 {
                    y += 1;
                    err += 2 * y + 1;
                }
                if err > 0 {
                    x -= 1;
                    err -= 2 * x + 1;
                }
            }
        }
    }

    pub fn draw_gradient_v(&mut self, x: i32, y: i32, w: i32, h: i32, top: Color, bottom: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x_start = x.max(0);
        let x_end = (x + w).min(self.width as i32);
        let y_start = y.max(0);
        let y_end = (y + h).min(self.height as i32);

        for cy in y_start..y_end {
            let t = (cy - y) as f32 / h.max(1) as f32;
            let c = top.lerp(bottom, t);
            let row_start = cy as usize * self.width;
            for cx in x_start..x_end {
                let idx = row_start + cx as usize;
                self.pixels[idx] = c.blend_over(self.pixels[idx]);
            }
        }
    }

    /// Draws a filled ellipse for contact shadows
    pub fn draw_ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, color: Color) {
        if rx <= 0 || ry <= 0 {
            return;
        }
        let y_min = (cy - ry).max(0);
        let y_max = (cy + ry).min(self.height as i32 - 1);
        let rx2 = (rx * rx) as f32;
        let ry2 = (ry * ry) as f32;

        for y in y_min..=y_max {
            let dy = (y - cy) as f32;
            let norm_y = (dy * dy) / ry2;
            if norm_y > 1.0 {
                continue;
            }
            let dx_max = ((1.0 - norm_y) * rx2).sqrt().round() as i32;
            let x_min = (cx - dx_max).max(0);
            let x_max = (cx + dx_max).min(self.width as i32 - 1);
            let row_start = y as usize * self.width;
            for x in x_min..=x_max {
                let idx = row_start + x as usize;
                self.pixels[idx] = color.blend_over(self.pixels[idx]);
            }
        }
    }
}
