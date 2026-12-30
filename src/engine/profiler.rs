//! Bounded-history frame profiler and compact ASCII-safe debug overlay.
//! Renderer-specific counters (terminal ANSI bytes/cells vs GPU viewport) are
//! labeled explicitly so metrics are never conflated across backends.

use crate::engine::color::Color;
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::UiCanvas;

pub const PROFILER_HISTORY_CAP: usize = 120;
const SPARK_GLYPHS: &[u8; 9] = b" ._-=+*#@";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProfilerSample {
    pub frame_ms: f32,
    pub update_ms: f32,
    pub render_ms: f32,
    pub encode_ms: f32,
    pub ansi_bytes: usize,
    pub cells_changed: usize,
    pub entities: usize,
    pub particles: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfilerSummary {
    pub sample_count: usize,
    pub median_frame_ms: f32,
    pub p95_frame_ms: f32,
    pub max_frame_ms: f32,
    pub avg_update_ms: f32,
    pub avg_render_ms: f32,
    pub avg_encode_ms: f32,
    pub last_ansi_bytes: usize,
    pub last_cells_changed: usize,
    pub sparkline: String,
}

pub struct FrameProfiler {
    ring: [ProfilerSample; PROFILER_HISTORY_CAP],
    head: usize,
    len: usize,
    sort_scratch: [f32; PROFILER_HISTORY_CAP],
}

impl Default for FrameProfiler {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameProfiler {
    pub const fn new() -> Self {
        Self {
            ring: [ProfilerSample {
                frame_ms: 0.0,
                update_ms: 0.0,
                render_ms: 0.0,
                encode_ms: 0.0,
                ansi_bytes: 0,
                cells_changed: 0,
                entities: 0,
                particles: 0,
            }; PROFILER_HISTORY_CAP],
            head: 0,
            len: 0,
            sort_scratch: [0.0; PROFILER_HISTORY_CAP],
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push(&mut self, sample: ProfilerSample) {
        self.ring[self.head] = sample;
        self.head = (self.head + 1) % PROFILER_HISTORY_CAP;
        if self.len < PROFILER_HISTORY_CAP {
            self.len += 1;
        }
    }

    pub fn last(&self) -> ProfilerSample {
        if self.len == 0 {
            return ProfilerSample::default();
        }
        let idx = (self.head + PROFILER_HISTORY_CAP - 1) % PROFILER_HISTORY_CAP;
        self.ring[idx]
    }

    pub fn summarize(&mut self, spark_width: usize) -> ProfilerSummary {
        if self.len == 0 {
            return ProfilerSummary {
                sample_count: 0,
                median_frame_ms: 0.0,
                p95_frame_ms: 0.0,
                max_frame_ms: 0.0,
                avg_update_ms: 0.0,
                avg_render_ms: 0.0,
                avg_encode_ms: 0.0,
                last_ansi_bytes: 0,
                last_cells_changed: 0,
                sparkline: String::new(),
            };
        }

        let start = (self.head + PROFILER_HISTORY_CAP - self.len) % PROFILER_HISTORY_CAP;
        let mut sum_update = 0.0f32;
        let mut sum_render = 0.0f32;
        let mut sum_encode = 0.0f32;
        let mut max_frame = 0.0f32;

        for i in 0..self.len {
            let s = self.ring[(start + i) % PROFILER_HISTORY_CAP];
            self.sort_scratch[i] = s.frame_ms;
            sum_update += s.update_ms;
            sum_render += s.render_ms;
            sum_encode += s.encode_ms;
            if s.frame_ms > max_frame {
                max_frame = s.frame_ms;
            }
        }

        let slice = &mut self.sort_scratch[..self.len];
        slice.sort_by(|a, b| a.total_cmp(b));
        let median_frame_ms = percentile(slice, 0.50);
        let p95_frame_ms = percentile(slice, 0.95);
        let inv = 1.0 / self.len as f32;
        let last = self.last();

        let width = spark_width.min(self.len);
        let spark_start = self.len.saturating_sub(width);
        let scale_max = max_frame.max(16.67);
        let mut sparkline = String::with_capacity(width);
        for i in spark_start..self.len {
            let s = self.ring[(start + i) % PROFILER_HISTORY_CAP];
            let norm = (s.frame_ms / scale_max).clamp(0.0, 1.0);
            let gi = ((norm * (SPARK_GLYPHS.len() - 1) as f32).round() as usize)
                .min(SPARK_GLYPHS.len() - 1);
            sparkline.push(SPARK_GLYPHS[gi] as char);
        }

        ProfilerSummary {
            sample_count: self.len,
            median_frame_ms,
            p95_frame_ms,
            max_frame_ms: max_frame,
            avg_update_ms: sum_update * inv,
            avg_render_ms: sum_render * inv,
            avg_encode_ms: sum_encode * inv,
            last_ansi_bytes: last.ansi_bytes,
            last_cells_changed: last.cells_changed,
            sparkline,
        }
    }

    /// Renders a compact, ASCII-safe top-right profiler panel without overflowing `120x40`.
    pub fn draw_overlay(
        &mut self,
        ui: &mut UiCanvas,
        backend_label: &str,
        quality: &str,
        fps: f32,
        backend_detail: &str,
    ) {
        self.draw_overlay_details(ui, backend_label, quality, fps, &[backend_detail]);
    }

    pub fn draw_overlay_details(
        &mut self,
        ui: &mut UiCanvas,
        backend_label: &str,
        quality: &str,
        fps: f32,
        backend_details: &[&str],
    ) {
        let w: usize = 36.min(ui.cols.saturating_sub(2));
        let h = (7 + backend_details.len()).min(ui.rows.saturating_sub(2));
        if w < 24 || h < 6 {
            return;
        }
        let x = ui.cols.saturating_sub(w + 1);
        let y = 1usize;
        let summary = self.summarize(w.saturating_sub(4));
        let rect = Rect::new(x as i32, y as i32, w as i32, h as i32);
        ui.draw_panel(rect, "PROFILER [F10]", PanelStyle::single());
        let bg = Some(Color::rgb(12, 14, 20));
        let fg_hi = Color::rgb(228, 198, 128);
        let fg_ok = Color::rgb(150, 205, 175);
        let fg_dim = Color::rgb(145, 158, 180);

        let l1 = format!("{backend_label} [{quality}] {fps:.0} FPS");
        let l2 = format!(
            "F:{:.1}/{:.1}/{:.1}ms (m/p95/mx)",
            summary.median_frame_ms, summary.p95_frame_ms, summary.max_frame_ms
        );
        let l3 = format!(
            "U:{:.2} R:{:.2} E:{:.2}ms",
            summary.avg_update_ms, summary.avg_render_ms, summary.avg_encode_ms
        );

        let inner_x = x + 1;
        let max_len = w.saturating_sub(2);
        ui.print(inner_x, y + 1, &clip_ascii(&l1, max_len), fg_hi, bg);
        ui.print(inner_x, y + 2, &clip_ascii(&l2, max_len), fg_ok, bg);
        ui.print(inner_x, y + 3, &clip_ascii(&l3, max_len), fg_dim, bg);
        let details = &backend_details[..backend_details.len().min(h - 5)];
        for (i, detail) in details.iter().enumerate() {
            ui.print(inner_x, y + 4 + i, &clip_ascii(detail, max_len), fg_dim, bg);
        }
        let spark_row = 4 + details.len();
        if spark_row + 1 < h {
            ui.print(
                inner_x,
                y + spark_row,
                &clip_ascii(&summary.sparkline, max_len),
                Color::rgb(220, 145, 75),
                bg,
            );
        }
        if spark_row + 2 < h {
            let l6 = format!(
                "n={}/{PROFILER_HISTORY_CAP} (16.7ms budget)",
                summary.sample_count
            );
            ui.print(
                inner_x,
                y + spark_row + 1,
                &clip_ascii(&l6, max_len),
                Color::rgb(110, 120, 140),
                bg,
            );
        }
    }
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (((sorted.len() - 1) as f32) * p.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn clip_ascii(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_is_bounded_and_computes_percentiles() {
        let mut profiler = FrameProfiler::new();
        assert!(profiler.is_empty());

        for i in 1..=(PROFILER_HISTORY_CAP + 40) {
            profiler.push(ProfilerSample {
                frame_ms: (i % 20) as f32 + 1.0,
                update_ms: 0.5,
                render_ms: 4.0,
                encode_ms: 1.5,
                ansi_bytes: 1200 + i,
                cells_changed: 80,
                entities: 5,
                particles: 12,
            });
        }
        assert_eq!(profiler.len(), PROFILER_HISTORY_CAP);
        let summary = profiler.summarize(24);
        assert_eq!(summary.sample_count, PROFILER_HISTORY_CAP);
        assert!(summary.median_frame_ms >= 1.0 && summary.median_frame_ms <= summary.p95_frame_ms);
        assert!(summary.p95_frame_ms <= summary.max_frame_ms);
        assert_eq!(summary.max_frame_ms, 20.0);
        assert_eq!(summary.sparkline.len(), 24);
        assert_eq!(summary.last_ansi_bytes, 1200 + PROFILER_HISTORY_CAP + 40);
    }

    #[test]
    fn overlay_renders_safely_at_supported_resolutions() {
        let mut profiler = FrameProfiler::new();
        profiler.push(ProfilerSample {
            frame_ms: 12.5,
            update_ms: 0.4,
            render_ms: 6.2,
            encode_ms: 1.1,
            ansi_bytes: 4096,
            cells_changed: 210,
            entities: 4,
            particles: 9,
        });
        for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
            let mut ui = UiCanvas::new(cols, rows);
            profiler.draw_overlay(&mut ui, "terminal", "high", 60.0, "ANSI: 4096B / 210 cells");
        }
    }
}
