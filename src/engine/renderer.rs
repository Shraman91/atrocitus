use super::color::Color;
use super::framebuffer::Framebuffer;
use crate::ui::UiCanvas;
use crate::ui::canvas::Paint;
use std::io::{self, BufWriter, Write, stdout};
use unicode_width::UnicodeWidthChar;

/// Subcell glyph strategy used for framebuffer cells (never affects `UiCanvas` text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubcellMode {
    #[default]
    Auto,
    HalfBlock,
    Quadrant,
    Braille,
}

impl SubcellMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::HalfBlock => "half",
            Self::Quadrant => "quadrant",
            Self::Braille => "braille",
        }
    }
}

/// Terminal encoding options controlling subcell mode, synchronized output, and RGB quantization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererOptions {
    pub subcell_mode: SubcellMode,
    pub sync_output: bool,
    pub color_step: u8,
}

impl Default for RendererOptions {
    fn default() -> Self {
        Self {
            subcell_mode: SubcellMode::Auto,
            sync_output: true,
            color_step: 1,
        }
    }
}

#[inline]
fn quantize_color(c: Color, step: u8) -> Color {
    if step <= 1 {
        return c;
    }
    let s = u16::from(step);
    let q = |v: u8| ((u16::from(v) + s / 2) / s * s).min(255) as u8;
    Color::rgba(q(c.r), q(c.g), q(c.b), c.a)
}

#[inline]
fn push_u8(buf: &mut Vec<u8>, v: u8) {
    if v >= 100 {
        let d0 = v / 100;
        let rem = v - d0 * 100;
        buf.push(b'0' + d0);
        buf.push(b'0' + rem / 10);
        buf.push(b'0' + rem % 10);
    } else if v >= 10 {
        buf.push(b'0' + v / 10);
        buf.push(b'0' + v % 10);
    } else {
        buf.push(b'0' + v);
    }
}

#[inline]
fn push_usize(buf: &mut Vec<u8>, mut v: usize) {
    let mut digits = [0u8; 20];
    let mut len = 0usize;
    loop {
        digits[len] = b'0' + (v % 10) as u8;
        len += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while len > 0 {
        len -= 1;
        buf.push(digits[len]);
    }
}

#[inline]
fn push_char_utf8(buf: &mut Vec<u8>, ch: char) {
    let mut tmp = [0u8; 4];
    buf.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
}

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
    fn from_braille(samples: [Color; 8]) -> Self {
        // Unicode Braille U+2800 bit map for row-major 2x4 samples.
        const BITS: [u32; 8] = [0x01, 0x08, 0x02, 0x10, 0x04, 0x20, 0x40, 0x80];
        let mut values = samples.map(|c| {
            u32::from(c.r) * 77 + u32::from(c.g) * 150 + u32::from(c.b) * 29
        });
        let low = values.iter().copied().min().unwrap_or_default();
        let high = values.iter().copied().max().unwrap_or_default();
        if high - low < 8 * 256 {
            // Hue boundaries can have almost the same brightness. Split on the
            // dominant RGB axis when the luminance split would lose that edge.
            let channels = [
                samples.map(|color| u32::from(color.r)),
                samples.map(|color| u32::from(color.g)),
                samples.map(|color| u32::from(color.b)),
            ];
            let span = |axis: &[u32; 8]| {
                axis.iter().max().unwrap_or(&0) - axis.iter().min().unwrap_or(&0)
            };
            if let Some(axis) = channels.into_iter().max_by_key(span)
                && span(&axis) >= 24
            {
                values = axis;
            }
        }
        let threshold = values.iter().sum::<u32>() / 8;

        let mut mask = 0u32;
        let mut fg_sum = [0u32; 3];
        let mut fg_count = 0u32;
        let mut bg_sum = [0u32; 3];
        let mut bg_count = 0u32;

        for i in 0..8 {
            let c = samples[i];
            if values[i] > threshold {
                mask |= BITS[i];
                fg_sum[0] += u32::from(c.r);
                fg_sum[1] += u32::from(c.g);
                fg_sum[2] += u32::from(c.b);
                fg_count += 1;
            } else {
                bg_sum[0] += u32::from(c.r);
                bg_sum[1] += u32::from(c.g);
                bg_sum[2] += u32::from(c.b);
                bg_count += 1;
            }
        }

        let mean = |sum: [u32; 3], n: u32| -> Color {
            if n == 0 {
                return Color::BLACK;
            }
            let r = ((sum[0] + n / 2) / n) as u8;
            let g = ((sum[1] + n / 2) / n) as u8;
            let b = ((sum[2] + n / 2) / n) as u8;
            Color::rgb(r, g, b)
        };

        if fg_count == 0 {
            return Self {
                ch: ' ',
                fg: Color::BLACK,
                bg: mean(bg_sum, bg_count),
                ..Self::default()
            };
        }
        if bg_count == 0 {
            return Self {
                ch: '█',
                fg: mean(fg_sum, fg_count),
                bg: Color::BLACK,
                ..Self::default()
            };
        }
        Self {
            ch: char::from_u32(0x2800 + mask).unwrap_or(' '),
            fg: mean(fg_sum, fg_count),
            bg: mean(bg_sum, bg_count),
            ..Self::default()
        }
    }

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

/// Differential terminal renderer using half-block ('▀'), 2x2 quadrant, or 2x4 Braille
/// glyphs for graphics and real monospace terminal characters for the UI layer.
pub struct DiffRenderer {
    pub cols: usize,
    pub rows: usize,
    prev_cells: Vec<Cell>,
    curr_cells: Vec<Cell>,
    ansi_buf: Vec<u8>,
    options: RendererOptions,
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
            ansi_buf: Vec::with_capacity(count * 24),
            options: RendererOptions::default(),
            writer: BufWriter::with_capacity(128 * 1024, stdout()),
            force_full_redraw: true,
        }
    }

    pub fn set_options(&mut self, options: RendererOptions) {
        if self.options != options {
            self.options = options;
            self.force_full_redraw = true;
        }
    }

    pub fn options(&self) -> RendererOptions {
        self.options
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
        if self.ansi_buf.capacity() < count * 24 {
            self.ansi_buf.reserve(count * 24 - self.ansi_buf.capacity());
        }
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
            &mut self.ansi_buf,
            &mut self.force_full_redraw,
            self.options,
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
            &mut self.ansi_buf,
            &mut self.force_full_redraw,
            self.options,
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

#[allow(clippy::too_many_arguments)]
fn encode_diff_frame(
    max_cols: usize,
    max_rows: usize,
    prev_cells: &mut Vec<Cell>,
    curr_cells: &mut Vec<Cell>,
    ansi_buf: &mut Vec<u8>,
    force_full_redraw: &mut bool,
    options: RendererOptions,
    fb: &Framebuffer,
    ui: &UiCanvas,
    out: &mut impl Write,
) -> io::Result<EncodeSummary> {
    let mut cells_changed = 0usize;
    let cols = max_cols.min(fb.width).min(ui.cols);
    let rows = max_rows.min(fb.height / 2).min(ui.rows);
    let step = options.color_step.max(1);

    // Convert Framebuffer (graphics) + UiCanvas (real text) into terminal cells.
    for row in 0..rows {
        let top_y = row * 2;
        let bot_y = top_y + 1;
        let cell_row_offset = row * max_cols;
        let top_fb_offset = top_y * fb.width;
        let bot_fb_offset = bot_y * fb.width;
        let mut continuation = false;

        for col in 0..cols {
            let cell_idx = cell_row_offset + col;

            if let Some(ui_cell) = ui.get_cell(col as i32, row as i32) {
                let bg = match ui_cell.bg {
                    Some(custom_bg) if custom_bg.a == 255 => custom_bg,
                    Some(custom_bg) => custom_bg.blend_over(
                        fb.pixels[top_fb_offset + col].lerp(fb.pixels[bot_fb_offset + col], 0.5),
                    ),
                    None => {
                        let top_px = fb.pixels[top_fb_offset + col];
                        let bot_px = fb.pixels[bot_fb_offset + col];
                        top_px.lerp(bot_px, 0.5)
                    }
                };

                let ch = if continuation {
                    continuation = false;
                    '\0'
                } else if !ui_cell.ch.is_ascii() && ui_cell.ch.width() == Some(2) {
                    continuation = col + 1 < cols
                        && ui
                            .get_cell(col as i32 + 1, row as i32)
                            .is_some_and(|tail| tail.paint == Paint::Continuation);
                    if continuation { ui_cell.ch } else { '◇' }
                } else {
                    ui_cell.ch
                };
                curr_cells[cell_idx] = Cell {
                    ch,
                    fg: ui_cell.fg,
                    bg,
                    bold: ui_cell.bold,
                    dim: ui_cell.dim,
                };
            } else {
                let mut cell = match options.subcell_mode {
                    SubcellMode::HalfBlock => Cell {
                        ch: '▀',
                        fg: fb.pixels[top_fb_offset + col],
                        bg: fb.pixels[bot_fb_offset + col],
                        bold: false,
                        dim: false,
                    },
                    SubcellMode::Braille => {
                        if let Some(samples) = fb.braille_samples(col, row) {
                            Cell::from_braille(samples)
                        } else {
                            let top = fb.pixels[top_fb_offset + col];
                            let bot = fb.pixels[bot_fb_offset + col];
                            Cell::from_braille([top, top, top, top, bot, bot, bot, bot])
                        }
                    }
                    SubcellMode::Auto | SubcellMode::Quadrant => {
                        if let Some(samples) = fb.quadrants(col, row) {
                            Cell::from_quadrants(samples)
                        } else {
                            Cell {
                                ch: '▀',
                                fg: fb.pixels[top_fb_offset + col],
                                bg: fb.pixels[bot_fb_offset + col],
                                bold: false,
                                dim: false,
                            }
                        }
                    }
                };
                if step > 1 {
                    cell.fg = quantize_color(cell.fg, step);
                    cell.bg = quantize_color(cell.bg, step);
                }
                curr_cells[cell_idx] = cell;
            }
        }
    }

    ansi_buf.clear();
    let mut last_fg = Color::TRANSPARENT;
    let mut last_bg = Color::TRANSPARENT;
    let mut last_bold = false;
    let mut last_dim = false;
    let mut cursor_row = usize::MAX;
    let mut cursor_col = usize::MAX;
    let mut any_changed = false;

    for row in 0..rows {
        let row_offset = row * max_cols;
        // Fast dirty-row span check skips unchanged rows cleanly without emitting escapes.
        let mut first_dirty = None;
        let mut last_dirty = 0usize;
        if *force_full_redraw {
            if cols > 0 {
                first_dirty = Some(0);
                last_dirty = cols - 1;
            }
        } else {
            for col in 0..cols {
                let idx = row_offset + col;
                if curr_cells[idx] != prev_cells[idx] {
                    if first_dirty.is_none() {
                        first_dirty = Some(col);
                    }
                    last_dirty = col;
                }
            }
        }
        let Some(start_col) = first_dirty else {
            continue;
        };

        for col in start_col..=last_dirty {
            let idx = row_offset + col;
            let cell = curr_cells[idx];
            if cell.ch == '\0' {
                continue;
            }
            if !*force_full_redraw && cell == prev_cells[idx] {
                continue;
            }

            cells_changed += 1;
            if !any_changed {
                if options.sync_output {
                    // DEC Synchronized Output prevents mid-frame tearing/flicker.
                    ansi_buf.extend_from_slice(b"\x1b[?2026h");
                }
                any_changed = true;
            }
            // Update cursor only when not adjacent to the last printed cell.
            if cursor_row != row || cursor_col != col {
                ansi_buf.extend_from_slice(b"\x1b[");
                push_usize(ansi_buf, row + 1);
                ansi_buf.push(b';');
                push_usize(ansi_buf, col + 1);
                ansi_buf.push(b'H');
                cursor_row = row;
                cursor_col = col;
            }

            if cell.bold != last_bold || cell.dim != last_dim {
                if !cell.bold && !cell.dim {
                    ansi_buf.extend_from_slice(b"\x1b[22m");
                } else if cell.bold {
                    ansi_buf.extend_from_slice(b"\x1b[1m");
                } else {
                    ansi_buf.extend_from_slice(b"\x1b[2m");
                }
                last_bold = cell.bold;
                last_dim = cell.dim;
            }

            // Skip invisible foreground on ' ' and invisible background on '█' without
            // mutating last_fg/last_bg so subsequent cells never inherit stale colors.
            let emit_fg = cell.ch != ' ';
            let emit_bg = cell.ch != '█';

            if emit_fg && cell.fg != last_fg {
                ansi_buf.extend_from_slice(b"\x1b[38;2;");
                push_u8(ansi_buf, cell.fg.r);
                ansi_buf.push(b';');
                push_u8(ansi_buf, cell.fg.g);
                ansi_buf.push(b';');
                push_u8(ansi_buf, cell.fg.b);
                ansi_buf.push(b'm');
                last_fg = cell.fg;
            }

            if emit_bg && cell.bg != last_bg {
                ansi_buf.extend_from_slice(b"\x1b[48;2;");
                push_u8(ansi_buf, cell.bg.r);
                ansi_buf.push(b';');
                push_u8(ansi_buf, cell.bg.g);
                ansi_buf.push(b';');
                push_u8(ansi_buf, cell.bg.b);
                ansi_buf.push(b'm');
                last_bg = cell.bg;
            }

            push_char_utf8(ansi_buf, cell.ch);
            cursor_col += if col + 1 < cols && curr_cells[idx + 1].ch == '\0' {
                2
            } else {
                1
            };
        }
    }

    let mut bytes = 0usize;
    if any_changed {
        // Reset text styling and end synchronized frame batch.
        if options.sync_output {
            ansi_buf.extend_from_slice(b"\x1b[0m\x1b[?2026l");
        } else {
            ansi_buf.extend_from_slice(b"\x1b[0m");
        }
        bytes = ansi_buf.len();
        out.write_all(ansi_buf)?;
        out.flush()?;
    }

    // Swap buffers for next frame diff.
    std::mem::swap(prev_cells, curr_cells);
    *force_full_redraw = false;

    Ok(EncodeSummary {
        bytes,
        cells_changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braille_separates_equal_brightness_colors_with_one_palette_pair() {
        let red = Color::rgb(96, 0, 0);
        let blue = Color::rgb(0, 0, 255);
        let cell = Cell::from_braille([red, blue, red, blue, red, blue, red, blue]);
        assert_eq!(cell.ch, '\u{28b8}');
        assert_eq!((cell.fg, cell.bg), (blue, red));

        let flat = Cell::from_braille([red; 8]);
        assert_eq!((flat.ch, flat.bg), (' ', red));
    }

    #[test]
    fn terminal_wide_glyph_reserves_columns_and_clears_its_tail_on_replacement() {
        let fb = Framebuffer::new(6, 2);
        let mut ui = UiCanvas::new(6, 1);
        let mut renderer = DiffRenderer::new(6, 1);
        let mut bytes = Vec::new();
        ui.print(1, 0, "火!", Color::WHITE, Some(Color::BLACK));
        renderer.encode_to(&fb, &ui, &mut bytes).unwrap();
        let printed = String::from_utf8(bytes.clone()).unwrap();
        assert!(printed.contains("火!"));
        ui.clear();
        ui.print(1, 0, "ab!", Color::WHITE, Some(Color::BLACK));
        bytes.clear();
        renderer.encode_to(&fb, &ui, &mut bytes).unwrap();
        assert!(String::from_utf8(bytes).unwrap().contains("ab"));
    }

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

    #[test]
    fn braille_cell_encodes_2x4_dot_patterns_and_solid_shortcuts() {
        let dark = Color::rgb(16, 20, 30);
        let light = Color::rgb(230, 210, 170);
        let cell = Cell::from_braille([light, dark, dark, light, dark, dark, light, dark]);
        assert_eq!(cell.ch, char::from_u32(0x2800 | 0x01 | 0x10 | 0x40).unwrap());
        assert_eq!(cell.fg, light);
        assert_eq!(cell.bg, dark);
        assert_eq!(Cell::from_braille([dark; 8]).ch, ' ');
    }

    #[test]
    fn skipped_invisible_channels_do_not_bleed_color_state_and_sync_is_toggleable() {
        let mut r = DiffRenderer::new(4, 1);
        r.set_options(RendererOptions {
            subcell_mode: SubcellMode::HalfBlock,
            sync_output: false,
            color_step: 1,
        });
        let mut fb = Framebuffer::new(4, 2);
        fb.clear(Color::rgb(20, 30, 40));
        let mut ui = UiCanvas::new(4, 1);
        use crate::ui::canvas::UiCell;
        ui.set_cell(0, 0, UiCell::new('█', Color::rgb(200, 100, 50), Some(Color::rgb(1, 2, 3))));
        ui.set_cell(1, 0, UiCell::new(' ', Color::rgb(99, 88, 77), Some(Color::rgb(10, 20, 30))));
        ui.set_cell(2, 0, UiCell::new('A', Color::rgb(200, 100, 50), Some(Color::rgb(1, 2, 3))));
        let mut out = Vec::new();
        let summary = r.encode_to(&fb, &ui, &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(!s.contains("\x1b[?2026h"));
        // '█' omits bg (1,2,3); ' ' omits fg (99,88,77); 'A' MUST emit bg (1,2,3) explicitly!
        assert!(!s.contains("38;2;99;88;77m"));
        assert!(s.contains("48;2;1;2;3mA"));
        assert_eq!(summary.cells_changed, 4);
    }
}
