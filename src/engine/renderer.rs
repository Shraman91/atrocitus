use super::color::Color;
use super::framebuffer::Framebuffer;
use crate::ui::UiCanvas;
use std::io::{self, BufWriter, Write, stdout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    ch: char,
    fg: Color,
    bg: Color,
    bold: bool,
    dim: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::BLACK,
            bg: Color::BLACK,
            bold: false,
            dim: false,
        }
    }
}

impl Cell {
    fn from_quadrants(samples: [Color; 4]) -> Self {
        const GLYPHS: [char; 16] = [
            ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
        ];

        let rgb = samples.map(|c| [i32::from(c.r), i32::from(c.g), i32::from(c.b)]);
        let total = std::array::from_fn::<_, 3, _>(|i| rgb.iter().map(|c| c[i]).sum::<i32>());
        // There are seven unique two-color partitions of four samples. Maximize the
        // separation of their means, which minimizes the squared reconstruction error.
        let mut best = (0, 0, 0, [0; 3]);
        for (mask, count, sum) in [
            (1, 1, rgb[0]),
            (2, 1, rgb[1]),
            (4, 1, rgb[2]),
            (8, 1, rgb[3]),
            (3, 2, std::array::from_fn(|i| rgb[0][i] + rgb[1][i])),
            (5, 2, std::array::from_fn(|i| rgb[0][i] + rgb[2][i])),
            (9, 2, std::array::from_fn(|i| rgb[0][i] + rgb[3][i])),
        ] {
            let score = (0..3)
                .map(|i| (4 * sum[i] - count * total[i]).pow(2))
                .sum::<i32>()
                * (12 / (count * (4 - count)));
            if score > best.0 {
                best = (score, mask, count, sum);
            }
        }
        let (_, mask, count, sum) = best;
        let mean = |[r, g, b]: [i32; 3], n: i32| {
            let round = |v| ((v + n / 2) / n) as u8;
            Color::rgb(round(r), round(g), round(b))
        };
        Self {
            ch: GLYPHS[mask],
            fg: if count > 0 {
                mean(sum, count)
            } else {
                Color::BLACK
            },
            bg: mean(std::array::from_fn(|i| total[i] - sum[i]), 4 - count),
            ..Self::default()
        }
    }
}

/// Differential terminal renderer using half-block characters ('▀') for graphics
/// and real monospace terminal characters for the UI layer.
pub struct DiffRenderer {
    pub cols: usize,
    pub rows: usize,
    prev_cells: Vec<Cell>,
    curr_cells: Vec<Cell>,
    writer: BufWriter<io::Stdout>,
    force_full_redraw: bool,
}

impl DiffRenderer {
    pub fn new(cols: usize, rows: usize) -> Self {
        let count = cols * rows;
        Self {
            cols,
            rows,
            prev_cells: vec![Cell::default(); count],
            curr_cells: vec![Cell::default(); count],
            writer: BufWriter::with_capacity(128 * 1024, stdout()),
            force_full_redraw: true,
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        if self.cols == cols && self.rows == rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let count = cols * rows;
        self.prev_cells = vec![Cell::default(); count];
        self.curr_cells = vec![Cell::default(); count];
        self.force_full_redraw = true;
    }

    pub fn force_redraw(&mut self) {
        self.force_full_redraw = true;
    }

    /// Renders the logical pixel framebuffer + UI layer to the terminal screen.
    pub fn render(&mut self, fb: &Framebuffer, ui: &UiCanvas) -> io::Result<()> {
        let _ = self.render_with_stats(fb, ui)?;
        Ok(())
    }

    /// Renders to stdout and returns exact bytes written and changed cell count.
    pub fn render_with_stats(
        &mut self,
        fb: &Framebuffer,
        ui: &UiCanvas,
    ) -> io::Result<EncodeSummary> {
        encode_diff_frame(
            self.cols,
            self.rows,
            &mut self.prev_cells,
            &mut self.curr_cells,
            &mut self.force_full_redraw,
            fb,
            ui,
            &mut self.writer,
        )
    }

    /// Encodes differential ANSI frame updates into `out` and flushes if any cell changed.
    /// Used by headless backends and baseline benchmarks without writing to stdout.
    pub fn encode_to(
        &mut self,
        fb: &Framebuffer,
        ui: &UiCanvas,
        out: &mut impl Write,
    ) -> io::Result<EncodeSummary> {
        encode_diff_frame(
            self.cols,
            self.rows,
            &mut self.prev_cells,
            &mut self.curr_cells,
            &mut self.force_full_redraw,
            fb,
            ui,
            out,
        )
    }

    /// Helper to render the live "Please enlarge your terminal" message when window is too small.
    pub fn render_resize_warning(
        &mut self,
        cur_w: u16,
        cur_h: u16,
        min_w: u16,
        min_h: u16,
    ) -> io::Result<()> {
        write!(self.writer, "\x1b[2J\x1b[H\x1b[0m")?;
        let center_y = (cur_h / 2).max(1);
        let msg1 = "=== ATROCITUS ===";
        let msg2 = "PLEASE ENLARGE YOUR TERMINAL WINDOW";
        let msg3 = format!(
            "Current: {}x{}  |  Required: {}x{}",
            cur_w, cur_h, min_w, min_h
        );
        let msg4 = "Resize the window to continue...";

        let write_centered =
            |w: &mut BufWriter<io::Stdout>, row: u16, text: &str| -> io::Result<()> {
                let col = (cur_w as usize).saturating_sub(text.len()) / 2 + 1;
                write!(w, "\x1b[{};{}H{}", row, col, text)
            };

        write_centered(&mut self.writer, center_y.saturating_sub(2), msg1)?;
        write_centered(&mut self.writer, center_y.saturating_sub(1), msg2)?;
        write_centered(&mut self.writer, center_y + 1, &msg3)?;
        write_centered(&mut self.writer, center_y + 2, msg4)?;

        self.writer.flush()?;
        self.force_full_redraw = true;
        Ok(())
    }
}

/// Byte count and modified cell tally emitted for a single encoded frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EncodeSummary {
    pub bytes: usize,
    pub cells_changed: usize,
}

struct CountingWriter<W> {
    inner: W,
    bytes: usize,
}

impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.bytes += written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[allow(clippy::too_many_arguments)]
fn encode_diff_frame(
    max_cols: usize,
    max_rows: usize,
    prev_cells: &mut Vec<Cell>,
    curr_cells: &mut Vec<Cell>,
    force_full_redraw: &mut bool,
    fb: &Framebuffer,
    ui: &UiCanvas,
    out: &mut impl Write,
) -> io::Result<EncodeSummary> {
    let mut cw = CountingWriter {
        inner: out,
        bytes: 0,
    };
    let mut cells_changed = 0usize;
    let cols = max_cols.min(fb.width).min(ui.cols);
    let rows = max_rows.min(fb.height / 2).min(ui.rows);

    // Convert Framebuffer (graphics) + UiCanvas (real text) into terminal cells
    for row in 0..rows {
        let top_y = row * 2;
        let bot_y = top_y + 1;
        let cell_row_offset = row * max_cols;
        let top_fb_offset = top_y * fb.width;
        let bot_fb_offset = bot_y * fb.width;

        for col in 0..cols {
            let cell_idx = cell_row_offset + col;

            if let Some(ui_cell) = ui.get_cell(col as i32, row as i32) {
                let bg = match ui_cell.bg {
                    Some(custom_bg) => custom_bg,
                    None => {
                        let top_px = fb.pixels[top_fb_offset + col];
                        let bot_px = fb.pixels[bot_fb_offset + col];
                        top_px.lerp(bot_px, 0.5)
                    }
                };

                curr_cells[cell_idx] = Cell {
                    ch: ui_cell.ch,
                    fg: ui_cell.fg,
                    bg,
                    bold: ui_cell.bold,
                    dim: ui_cell.dim,
                };
            } else if let Some(samples) = fb.quadrants(col, row) {
                curr_cells[cell_idx] = Cell::from_quadrants(samples);
            } else {
                let fg = fb.pixels[top_fb_offset + col];
                let bg = fb.pixels[bot_fb_offset + col];
                curr_cells[cell_idx] = Cell {
                    ch: '▀',
                    fg,
                    bg,
                    bold: false,
                    dim: false,
                };
            }
        }
    }

    let mut last_fg = Color::TRANSPARENT;
    let mut last_bg = Color::TRANSPARENT;
    let mut last_bold = false;
    let mut last_dim = false;
    let mut cursor_row = usize::MAX;
    let mut cursor_col = usize::MAX;
    let mut any_changed = false;

    for row in 0..rows {
        let row_offset = row * max_cols;
        for col in 0..cols {
            let idx = row_offset + col;
            let cell = curr_cells[idx];
            let changed = *force_full_redraw || cell != prev_cells[idx];

            if changed {
                cells_changed += 1;
                if !any_changed {
                    // DEC Synchronized Output prevents mid-frame tearing/flicker.
                    write!(cw, "\x1b[?2026h")?;
                    any_changed = true;
                }
                // Update cursor if not adjacent to last printed cell
                if cursor_row != row || cursor_col != col {
                    write!(cw, "\x1b[{};{}H", row + 1, col + 1)?;
                    cursor_row = row;
                    cursor_col = col;
                }

                if cell.bold != last_bold || cell.dim != last_dim {
                    if !cell.bold && !cell.dim {
                        write!(cw, "\x1b[22m")?;
                    } else if cell.bold {
                        write!(cw, "\x1b[1m")?;
                    } else if cell.dim {
                        write!(cw, "\x1b[2m")?;
                    }
                    last_bold = cell.bold;
                    last_dim = cell.dim;
                }

                if cell.fg != last_fg {
                    write!(cw, "\x1b[38;2;{};{};{}m", cell.fg.r, cell.fg.g, cell.fg.b)?;
                    last_fg = cell.fg;
                }

                if cell.bg != last_bg {
                    write!(cw, "\x1b[48;2;{};{};{}m", cell.bg.r, cell.bg.g, cell.bg.b)?;
                    last_bg = cell.bg;
                }

                write!(cw, "{}", cell.ch)?;
                cursor_col += 1;
            }
        }
    }

    if any_changed {
        // Reset text styling and end synchronized frame batch
        write!(cw, "\x1b[0m\x1b[?2026l")?;
        cw.flush()?;
    }

    // Swap buffers for next frame diff
    std::mem::swap(prev_cells, curr_cells);
    *force_full_redraw = false;

    Ok(EncodeSummary {
        bytes: cw.bytes,
        cells_changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadrant_cell_preserves_vertical_and_diagonal_edges() {
        let light = Color::rgb(220, 172, 104);
        let dark = Color::rgb(22, 30, 48);
        for (samples, ch) in [
            ([light, dark, light, dark], '▌'),
            ([light, dark, dark, light], '▚'),
            ([light, light, dark, dark], '▀'),
        ] {
            let cell = Cell::from_quadrants(samples);
            assert_eq!((cell.ch, cell.fg, cell.bg), (ch, light, dark));
        }
    }
}
