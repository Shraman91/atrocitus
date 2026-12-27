//! Procedural monospace bitmap glyph atlas (`16x16` grid of `8x16` cells, `R8Unorm`).
//! Covers printable ASCII (`0x20..=0x7E`) plus every box-drawing, block-element,
//! directional arrow, and status symbol used by Atrocitus's `UiCanvas` with zero
//! external font-file dependencies.

pub const GLYPH_W: usize = 8;
pub const GLYPH_H: usize = 16;
pub const ATLAS_COLS: usize = 16;
pub const ATLAS_ROWS: usize = 16;
pub const ATLAS_W: usize = ATLAS_COLS * GLYPH_W;
pub const ATLAS_H: usize = ATLAS_ROWS * GLYPH_H;

/// Compact 5x7 uppercase/lowercase/digit/punctuation glyph bitmaps (LSB = rightmost bit of 5).
const ASCII_5X7: [[u8; 7]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ' '
    [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04], // '!'
    [0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00], // '"'
    [0x0A, 0x1F, 0x0A, 0x0A, 0x1F, 0x0A, 0x00], // '#'
    [0x04, 0x0F, 0x14, 0x0E, 0x05, 0x1E, 0x04], // '$'
    [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03], // '%'
    [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D], // '&'
    [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00], // '''
    [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02], // '('
    [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08], // ')'
    [0x00, 0x04, 0x15, 0x0E, 0x15, 0x04, 0x00], // '*'
    [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00], // '+'
    [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08], // ','
    [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00], // '-'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C], // '.'
    [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10], // '/'
    [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E], // '0'
    [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E], // '1'
    [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F], // '2'
    [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E], // '3'
    [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02], // '4'
    [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E], // '5'
    [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E], // '6'
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08], // '7'
    [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E], // '8'
    [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C], // '9'
    [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00], // ':'
    [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x08], // ';'
    [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02], // '<'
    [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00], // '='
    [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08], // '>'
    [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04], // '?'
    [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0E], // '@'
    [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // 'A'
    [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E], // 'B'
    [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E], // 'C'
    [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C], // 'D'
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F], // 'E'
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10], // 'F'
    [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F], // 'G'
    [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11], // 'H'
    [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E], // 'I'
    [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C], // 'J'
    [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11], // 'K'
    [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F], // 'L'
    [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11], // 'M'
    [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11], // 'N'
    [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // 'O'
    [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10], // 'P'
    [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D], // 'Q'
    [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11], // 'R'
    [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E], // 'S'
    [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04], // 'T'
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E], // 'U'
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04], // 'V'
    [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11], // 'W'
    [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11], // 'X'
    [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04], // 'Y'
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F], // 'Z'
    [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E], // '['
    [0x10, 0x10, 0x08, 0x04, 0x02, 0x01, 0x01], // '\'
    [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E], // ']'
    [0x04, 0x0A, 0x11, 0x00, 0x00, 0x00, 0x00], // '^'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F], // '_'
    [0x08, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00], // '`'
    [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F], // 'a'
    [0x10, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x1E], // 'b'
    [0x00, 0x00, 0x0E, 0x10, 0x10, 0x11, 0x0E], // 'c'
    [0x01, 0x01, 0x0F, 0x11, 0x11, 0x11, 0x0F], // 'd'
    [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0E], // 'e'
    [0x06, 0x09, 0x08, 0x1E, 0x08, 0x08, 0x08], // 'f'
    [0x00, 0x0F, 0x11, 0x11, 0x0F, 0x01, 0x0E], // 'g'
    [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x11], // 'h'
    [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E], // 'i'
    [0x02, 0x00, 0x06, 0x02, 0x02, 0x12, 0x0C], // 'j'
    [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12], // 'k'
    [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E], // 'l'
    [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11], // 'm'
    [0x00, 0x00, 0x16, 0x19, 0x11, 0x11, 0x11], // 'n'
    [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E], // 'o'
    [0x00, 0x00, 0x1E, 0x11, 0x1E, 0x10, 0x10], // 'p'
    [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x01], // 'q'
    [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10], // 'r'
    [0x00, 0x00, 0x0F, 0x10, 0x0E, 0x01, 0x1E], // 's'
    [0x08, 0x08, 0x1E, 0x08, 0x08, 0x09, 0x06], // 't'
    [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0D], // 'u'
    [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04], // 'v'
    [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0A], // 'w'
    [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11], // 'x'
    [0x00, 0x00, 0x11, 0x11, 0x0F, 0x01, 0x0E], // 'y'
    [0x00, 0x00, 0x1F, 0x02, 0x04, 0x08, 0x1F], // 'z'
    [0x02, 0x04, 0x04, 0x08, 0x04, 0x04, 0x02], // '{'
    [0x04, 0x04, 0x04, 0x00, 0x04, 0x04, 0x04], // '|'
    [0x08, 0x04, 0x04, 0x02, 0x04, 0x04, 0x08], // '}'
    [0x00, 0x00, 0x08, 0x15, 0x02, 0x00, 0x00], // '~'
];

/// Non-ASCII glyphs emitted by Atrocitus UI panels, bars, maps, and HUD widgets.
/// Slots `128..` correspond to exact entries in this table.
pub const EXTRA_GLYPHS: &[char] = &[
    '·', '×', '—', '–', '’', '‘', '“', '”', '…', '•', '↑', '↓', '←', '→', '─', '━', '│', '┌', '┐',
    '└', '┘', '├', '┤', '┬', '┴', '┼', '═', '║', '╔', '╗', '╚', '╝', '╭', '╮', '╯', '╰', '╴', '╶',
    '╸', '╺', '▀', '▄', '█', '▉', '▊', '▋', '▌', '▍', '▎', '▏', '░', '▒', '▓', '▲', '▶', '▸', '►',
    '▼', '▾', '◀', '◄', '◆', '◇', '◈', '◢', '◣', '◤', '◥', '☾', '⚒', '⚔', '⛩', '✦', '♥', '♦', '☣',
    '⚡', '🔥',
];

pub fn lookup_glyph(ch: char) -> u32 {
    let code = ch as u32;
    if (0x20..=0x7E).contains(&code) {
        return code;
    }
    if let Some(pos) = EXTRA_GLYPHS.iter().position(|&c| c == ch) {
        return 128 + pos as u32;
    }
    b'?' as u32
}

fn set_px(atlas: &mut [u8], slot: usize, lx: usize, ly: usize, val: u8) {
    if lx >= GLYPH_W || ly >= GLYPH_H {
        return;
    }
    let ax = (slot % ATLAS_COLS) * GLYPH_W + lx;
    let ay = (slot / ATLAS_COLS) * GLYPH_H + ly;
    atlas[ay * ATLAS_W + ax] = val;
}

fn fill_rect(atlas: &mut [u8], slot: usize, x0: usize, y0: usize, w: usize, h: usize, val: u8) {
    for y in y0..(y0 + h).min(GLYPH_H) {
        for x in x0..(x0 + w).min(GLYPH_W) {
            set_px(atlas, slot, x, y, val);
        }
    }
}

fn draw_line(atlas: &mut [u8], slot: usize, x0: i32, y0: i32, x1: i32, y1: i32) {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x >= 0 && y >= 0 {
            set_px(atlas, slot, x as usize, y as usize, 255);
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn rasterize_ascii(atlas: &mut [u8], slot: usize, rows: [u8; 7]) {
    for (ry, &bits) in rows.iter().enumerate() {
        let base_y = 2 + ry * 2;
        for rx in 0..5 {
            if (bits & (1 << (4 - rx))) != 0 {
                let x = 1 + rx;
                set_px(atlas, slot, x, base_y, 255);
                set_px(atlas, slot, x, base_y + 1, 255);
            }
        }
    }
}

fn rasterize_extra(atlas: &mut [u8], slot: usize, ch: char) {
    match ch {
        '·' => fill_rect(atlas, slot, 3, 7, 2, 2, 255),
        '•' => fill_rect(atlas, slot, 2, 6, 4, 4, 255),
        '×' => {
            draw_line(atlas, slot, 1, 5, 6, 10);
            draw_line(atlas, slot, 6, 5, 1, 10);
        }
        '—' => fill_rect(atlas, slot, 0, 7, 8, 2, 255),
        '–' => fill_rect(atlas, slot, 1, 7, 6, 2, 255),
        '’' | '‘' => {
            fill_rect(atlas, slot, 3, 2, 2, 3, 255);
            set_px(atlas, slot, if ch == '’' { 2 } else { 4 }, 5, 255);
        }
        '“' | '”' => {
            fill_rect(atlas, slot, 1, 2, 2, 4, 255);
            fill_rect(atlas, slot, 5, 2, 2, 4, 255);
        }
        '…' => {
            set_px(atlas, slot, 1, 12, 255);
            set_px(atlas, slot, 3, 12, 255);
            set_px(atlas, slot, 6, 12, 255);
        }
        '↑' => {
            fill_rect(atlas, slot, 3, 3, 2, 10, 255);
            draw_line(atlas, slot, 3, 3, 1, 6);
            draw_line(atlas, slot, 4, 3, 6, 6);
        }
        '↓' => {
            fill_rect(atlas, slot, 3, 3, 2, 10, 255);
            draw_line(atlas, slot, 3, 12, 1, 9);
            draw_line(atlas, slot, 4, 12, 6, 9);
        }
        '←' => {
            fill_rect(atlas, slot, 2, 7, 5, 2, 255);
            draw_line(atlas, slot, 1, 7, 4, 4);
            draw_line(atlas, slot, 1, 8, 4, 11);
        }
        '→' => {
            fill_rect(atlas, slot, 1, 7, 5, 2, 255);
            draw_line(atlas, slot, 6, 7, 3, 4);
            draw_line(atlas, slot, 6, 8, 3, 11);
        }
        '─' => fill_rect(atlas, slot, 0, 7, 8, 2, 255),
        '━' => fill_rect(atlas, slot, 0, 6, 8, 4, 255),
        '╴' => fill_rect(atlas, slot, 0, 7, 4, 2, 255),
        '╶' => fill_rect(atlas, slot, 4, 7, 4, 2, 255),
        '╸' => fill_rect(atlas, slot, 0, 6, 4, 4, 255),
        '╺' => fill_rect(atlas, slot, 4, 6, 4, 4, 255),
        '│' => fill_rect(atlas, slot, 3, 0, 2, 16, 255),
        '┌' | '╭' => {
            fill_rect(atlas, slot, 3, 7, 5, 2, 255);
            fill_rect(atlas, slot, 3, 7, 2, 9, 255);
        }
        '┐' | '╮' => {
            fill_rect(atlas, slot, 0, 7, 5, 2, 255);
            fill_rect(atlas, slot, 3, 7, 2, 9, 255);
        }
        '└' | '╰' => {
            fill_rect(atlas, slot, 3, 7, 5, 2, 255);
            fill_rect(atlas, slot, 3, 0, 2, 9, 255);
        }
        '┘' | '╯' => {
            fill_rect(atlas, slot, 0, 7, 5, 2, 255);
            fill_rect(atlas, slot, 3, 0, 2, 9, 255);
        }
        '├' => {
            fill_rect(atlas, slot, 3, 0, 2, 16, 255);
            fill_rect(atlas, slot, 3, 7, 5, 2, 255);
        }
        '┤' => {
            fill_rect(atlas, slot, 3, 0, 2, 16, 255);
            fill_rect(atlas, slot, 0, 7, 5, 2, 255);
        }
        '┬' => {
            fill_rect(atlas, slot, 0, 7, 8, 2, 255);
            fill_rect(atlas, slot, 3, 7, 2, 9, 255);
        }
        '┴' => {
            fill_rect(atlas, slot, 0, 7, 8, 2, 255);
            fill_rect(atlas, slot, 3, 0, 2, 9, 255);
        }
        '┼' => {
            fill_rect(atlas, slot, 0, 7, 8, 2, 255);
            fill_rect(atlas, slot, 3, 0, 2, 16, 255);
        }
        '═' => {
            fill_rect(atlas, slot, 0, 5, 8, 2, 255);
            fill_rect(atlas, slot, 0, 9, 8, 2, 255);
        }
        '║' => {
            fill_rect(atlas, slot, 1, 0, 2, 16, 255);
            fill_rect(atlas, slot, 5, 0, 2, 16, 255);
        }
        '╔' => {
            fill_rect(atlas, slot, 1, 5, 7, 2, 255);
            fill_rect(atlas, slot, 5, 9, 3, 2, 255);
            fill_rect(atlas, slot, 1, 5, 2, 11, 255);
            fill_rect(atlas, slot, 5, 9, 2, 7, 255);
        }
        '╗' => {
            fill_rect(atlas, slot, 0, 5, 7, 2, 255);
            fill_rect(atlas, slot, 0, 9, 3, 2, 255);
            fill_rect(atlas, slot, 5, 5, 2, 11, 255);
            fill_rect(atlas, slot, 1, 9, 2, 7, 255);
        }
        '╚' => {
            fill_rect(atlas, slot, 1, 9, 7, 2, 255);
            fill_rect(atlas, slot, 5, 5, 3, 2, 255);
            fill_rect(atlas, slot, 1, 0, 2, 11, 255);
            fill_rect(atlas, slot, 5, 0, 2, 7, 255);
        }
        '╝' => {
            fill_rect(atlas, slot, 0, 9, 7, 2, 255);
            fill_rect(atlas, slot, 0, 5, 3, 2, 255);
            fill_rect(atlas, slot, 5, 0, 2, 11, 255);
            fill_rect(atlas, slot, 1, 0, 2, 7, 255);
        }
        '▀' => fill_rect(atlas, slot, 0, 0, 8, 8, 255),
        '▄' => fill_rect(atlas, slot, 0, 8, 8, 8, 255),
        '█' => fill_rect(atlas, slot, 0, 0, 8, 16, 255),
        '▉' => fill_rect(atlas, slot, 0, 0, 7, 16, 255),
        '▊' => fill_rect(atlas, slot, 0, 0, 6, 16, 255),
        '▋' => fill_rect(atlas, slot, 0, 0, 5, 16, 255),
        '▌' => fill_rect(atlas, slot, 0, 0, 4, 16, 255),
        '▍' => fill_rect(atlas, slot, 0, 0, 3, 16, 255),
        '▎' => fill_rect(atlas, slot, 0, 0, 2, 16, 255),
        '▏' => fill_rect(atlas, slot, 0, 0, 1, 16, 255),
        '░' | '▒' | '▓' => {
            let density = match ch {
                '░' => 4,
                '▒' => 2,
                _ => 1,
            };
            for y in 0..GLYPH_H {
                for x in 0..GLYPH_W {
                    if ch == '▓' {
                        if (x + y) % 4 != 0 {
                            set_px(atlas, slot, x, y, 255);
                        }
                    } else if (x + (y & 1) * 2) % density == 0 && (y % 2 == 0 || ch == '▒') {
                        set_px(atlas, slot, x, y, 255);
                    }
                }
            }
        }
        '▲' => {
            for r in 0..7 {
                fill_rect(atlas, slot, 3 - r / 2, 4 + r, 2 + r / 2 * 2, 1, 255);
            }
        }
        '▼' | '▾' => {
            for r in 0..7 {
                let w = 8 - r;
                fill_rect(atlas, slot, r / 2, 5 + r, w.max(1), 1, 255);
            }
        }
        '▶' | '▸' | '►' => {
            for c in 0..6 {
                let h = 10 - c * 2;
                fill_rect(atlas, slot, 1 + c, 3 + c, 1, h.max(2), 255);
            }
        }
        '◀' | '◄' => {
            for c in 0..6 {
                let h = 10 - c * 2;
                fill_rect(atlas, slot, 6 - c, 3 + c, 1, h.max(2), 255);
            }
        }
        '◆' | '♦' => {
            for r in 0..4 {
                fill_rect(atlas, slot, 3 - r, 4 + r, 2 + r * 2, 1, 255);
                fill_rect(atlas, slot, 3 - r, 11 - r, 2 + r * 2, 1, 255);
            }
        }
        '◇' => {
            draw_line(atlas, slot, 3, 3, 0, 7);
            draw_line(atlas, slot, 4, 3, 7, 7);
            draw_line(atlas, slot, 0, 8, 3, 12);
            draw_line(atlas, slot, 7, 8, 4, 12);
        }
        '◈' => {
            rasterize_extra(atlas, slot, '◇');
            fill_rect(atlas, slot, 3, 7, 2, 2, 255);
        }
        '✦' => {
            fill_rect(atlas, slot, 3, 2, 2, 12, 255);
            fill_rect(atlas, slot, 1, 7, 6, 2, 255);
            fill_rect(atlas, slot, 2, 5, 4, 6, 255);
        }
        '◢' => {
            for y in 0..8 {
                fill_rect(atlas, slot, 7 - y, 4 + y, y + 1, 1, 255);
            }
        }
        '◣' => {
            for y in 0..8 {
                fill_rect(atlas, slot, 0, 4 + y, y + 1, 1, 255);
            }
        }
        '◤' => {
            for y in 0..8 {
                fill_rect(atlas, slot, 0, 4 + y, 8 - y, 1, 255);
            }
        }
        '◥' => {
            for y in 0..8 {
                fill_rect(atlas, slot, y, 4 + y, 8 - y, 1, 255);
            }
        }
        '☾' => {
            draw_line(atlas, slot, 5, 3, 2, 6);
            draw_line(atlas, slot, 2, 6, 2, 10);
            draw_line(atlas, slot, 2, 10, 5, 13);
            draw_line(atlas, slot, 4, 5, 4, 11);
        }
        '⚒' | '⚔' => {
            draw_line(atlas, slot, 1, 3, 6, 12);
            draw_line(atlas, slot, 6, 3, 1, 12);
            fill_rect(atlas, slot, 2, 6, 4, 2, 255);
        }
        '⛩' => {
            fill_rect(atlas, slot, 0, 3, 8, 2, 255);
            fill_rect(atlas, slot, 1, 6, 6, 1, 255);
            fill_rect(atlas, slot, 1, 5, 1, 9, 255);
            fill_rect(atlas, slot, 6, 5, 1, 9, 255);
        }
        '♥' => {
            fill_rect(atlas, slot, 1, 4, 2, 3, 255);
            fill_rect(atlas, slot, 5, 4, 2, 3, 255);
            fill_rect(atlas, slot, 1, 6, 6, 3, 255);
            fill_rect(atlas, slot, 2, 9, 4, 2, 255);
            fill_rect(atlas, slot, 3, 11, 2, 2, 255);
        }
        '☣' => {
            draw_line(atlas, slot, 3, 3, 1, 8);
            draw_line(atlas, slot, 4, 3, 6, 8);
            fill_rect(atlas, slot, 2, 9, 4, 3, 255);
        }
        '⚡' => {
            draw_line(atlas, slot, 5, 2, 2, 8);
            fill_rect(atlas, slot, 2, 7, 4, 2, 255);
            draw_line(atlas, slot, 5, 8, 2, 13);
        }
        '🔥' => {
            fill_rect(atlas, slot, 3, 3, 2, 4, 255);
            fill_rect(atlas, slot, 2, 6, 4, 4, 255);
            fill_rect(atlas, slot, 1, 9, 6, 3, 255);
            fill_rect(atlas, slot, 2, 12, 4, 1, 255);
            set_px(atlas, slot, 3, 10, 0);
            set_px(atlas, slot, 4, 10, 0);
        }
        _ => rasterize_ascii(atlas, slot, ASCII_5X7[(b'?' - 0x20) as usize]),
    }
}

/// Builds the complete `128x256` `R8Unorm` glyph coverage atlas.
pub fn build_glyph_atlas() -> Vec<u8> {
    let mut atlas = vec![0u8; ATLAS_W * ATLAS_H];
    for (i, &rows) in ASCII_5X7.iter().enumerate() {
        rasterize_ascii(&mut atlas, 0x20 + i, rows);
    }
    for (idx, &ch) in EXTRA_GLYPHS.iter().enumerate() {
        rasterize_extra(&mut atlas, 128 + idx, ch);
    }
    atlas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_atlas_covers_printable_ascii_and_all_ui_symbols() {
        let atlas = build_glyph_atlas();
        assert_eq!(atlas.len(), ATLAS_W * ATLAS_H);
        assert!(128 + EXTRA_GLYPHS.len() <= ATLAS_COLS * ATLAS_ROWS);

        let slot_has_ink = |slot: usize| {
            let ox = (slot % ATLAS_COLS) * GLYPH_W;
            let oy = (slot / ATLAS_COLS) * GLYPH_H;
            (0..GLYPH_H).any(|y| (0..GLYPH_W).any(|x| atlas[(oy + y) * ATLAS_W + ox + x] > 0))
        };

        for ch in '!'..='~' {
            let slot = lookup_glyph(ch) as usize;
            assert!(slot_has_ink(slot), "missing ASCII glyph '{ch}'");
        }
        for &ch in EXTRA_GLYPHS {
            let slot = lookup_glyph(ch) as usize;
            assert!(slot >= 128, "extra glyph '{ch}' fell back to ASCII");
            assert!(slot_has_ink(slot), "empty bitmap for extra glyph '{ch}'");
        }
    }
}
