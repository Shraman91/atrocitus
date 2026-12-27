//! Aspect-preserving and integer-scaled viewport math shared between the GPU
//! shader quad and `winit` physical-to-logical mouse coordinate picking.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
    /// Origin in physical window pixels.
    pub x: f32,
    pub y: f32,
    /// Size in physical window pixels.
    pub width: f32,
    pub height: f32,
    /// Uniform scale factor applied to the base logical grid (`cols x rows*2`).
    pub scale: f32,
}

impl ViewportRect {
    /// Computes a centered letterboxed viewport matching the logical pixel aspect ratio.
    /// When `integer_scale` is enabled, uses whole-pixel multiples whenever the window fits.
    pub fn fit(
        win_w: u32,
        win_h: u32,
        logical_w: f32,
        logical_h: f32,
        integer_scale: bool,
    ) -> Self {
        let ww = win_w.max(1) as f32;
        let wh = win_h.max(1) as f32;
        let lw = logical_w.max(1.0);
        let lh = logical_h.max(1.0);

        let raw_scale = (ww / lw).min(wh / lh);
        let scale = if integer_scale && raw_scale >= 1.0 {
            raw_scale.floor()
        } else {
            raw_scale.max(0.01)
        };
        let width = (lw * scale).round();
        let height = (lh * scale).round();
        let x = ((ww - width) * 0.5).floor();
        let y = ((wh - height) * 0.5).floor();

        Self {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    /// Normalized `[x0, y0, w, h]` rectangle in `0..=1` window coordinates for WGSL uniforms.
    pub fn normalized(&self, win_w: u32, win_h: u32) -> [f32; 4] {
        let ww = win_w.max(1) as f32;
        let wh = win_h.max(1) as f32;
        [self.x / ww, self.y / wh, self.width / ww, self.height / wh]
    }

    /// Inverse-maps a physical window pixel position into clamped logical framebuffer coordinates.
    pub fn screen_to_logical(&self, px: f32, py: f32, logical_w: f32, logical_h: f32) -> (f32, f32) {
        let u = ((px - self.x) / self.width.max(1.0)).clamp(0.0, 1.0);
        let v = ((py - self.y) / self.height.max(1.0)).clamp(0.0, 1.0);
        (u * logical_w.max(1.0), v * logical_h.max(1.0))
    }

    /// Forward-maps a logical framebuffer coordinate into physical window pixels (for tests/HUD).
    #[allow(dead_code)]
    pub fn logical_to_screen(&self, lx: f32, ly: f32, logical_w: f32, logical_h: f32) -> (f32, f32) {
        let u = lx / logical_w.max(1.0);
        let v = ly / logical_h.max(1.0);
        (self.x + u * self.width, self.y + v * self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_fit_and_mouse_picking_invert_across_aspect_ratios_and_integer_scale() {
        for (win_w, win_h) in [(1280, 720), (1920, 1080), (2560, 1080), (960, 800)] {
            for integer in [false, true] {
                let (lw, lh) = (120.0, 80.0);
                let vp = ViewportRect::fit(win_w, win_h, lw, lh, integer);
                assert!(vp.width > 0.0 && vp.height > 0.0);
                assert!(vp.x >= -0.5 && vp.y >= -0.5);
                if integer && (win_w as f32 / lw).min(win_h as f32 / lh) >= 1.0 {
                    assert_eq!(vp.scale.fract(), 0.0);
                }
                for (lx, ly) in [(0.0, 0.0), (60.0, 40.0), (119.0, 79.0), (37.5, 51.25)] {
                    let (sx, sy) = vp.logical_to_screen(lx, ly, lw, lh);
                    let (rx, ry) = vp.screen_to_logical(sx, sy, lw, lh);
                    assert!(
                        (rx - lx).hypot(ry - ly) < 0.05,
                        "mismatch at {win_w}x{win_h} integer={integer}: ({lx},{ly}) -> ({rx},{ry})"
                    );
                }
            }
        }
    }
}
