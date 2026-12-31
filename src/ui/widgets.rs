use crate::assets::palette::Palette;
use crate::assets::sprites::Sprite;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::InputState;
use crate::ui::{Rect, UiCanvas, UiCell, text_width, truncate_ellipsis};

use super::canvas::Paint;

pub(crate) fn pause_panel(cols: usize, rows: usize, count: usize) -> Rect {
    let width = 42;
    let height = count * 2 + 4;
    Rect::from_dims(
        (cols.saturating_sub(width) / 2) as i32,
        (rows.saturating_sub(height) / 2) as i32,
        width,
        height,
    )
}

pub(crate) fn pause_button(panel: Rect, index: usize) -> Rect {
    Rect::new(panel.x + 4, panel.y + 2 + index as i32 * 2, panel.w - 8, 1)
}

pub(crate) fn pause_hover(
    input: &InputState,
    cols: usize,
    rows: usize,
    count: usize,
) -> Option<usize> {
    if !input.mouse_moved && !input.mouse_left_just_pressed {
        return None;
    }
    let panel = pause_panel(cols, rows, count);
    let (x, y) = (input.mouse_cell.0 as i32, input.mouse_cell.1 as i32);
    (0..count).find(|&index| pause_button(panel, index).contains(x, y))
}

pub(crate) fn footer(ui: &mut UiCanvas, row: usize, text: &str) {
    let text = truncate_ellipsis(text, ui.cols.saturating_sub(8));
    ui.print_centered(
        row,
        &format!("  {text}  "),
        Palette::TEXT_NORMAL,
        Some(Color::rgba(10, 12, 17, 239)),
    );
}

pub(crate) fn portrait(
    fb: &mut Framebuffer,
    ui: &mut UiCanvas,
    aperture: Rect,
    sprite: &Sprite,
    accent: Color,
) {
    ui.clear_rect(aperture);
    let height = aperture.h * 4;
    let width = aperture.w * 2;
    let scale =
        ((width - 2) as f32 / sprite.width as f32).min((height - 2) as f32 / sprite.height as f32);
    let fit_w = (sprite.width as f32 * scale).round() as i32;
    let fit_h = (sprite.height as f32 * scale).round() as i32;
    let offset_x = (width - fit_w) / 2;
    let offset_y = (height - fit_h) / 2;
    let sample = |x, y| {
        let dx = (x as f32 + 0.5) / width as f32 - 0.5;
        let dy = (y as f32 + 0.5) / height as f32 - 0.45;
        let halo = (1.0 - (dx * dx + dy * dy).sqrt() * 2.3).max(0.0);
        let mut pixel = Color::rgb(15, 17, 24).lerp(accent, halo * 0.4);
        if (offset_x..offset_x + fit_w).contains(&x) && (offset_y..offset_y + fit_h).contains(&y) {
            let tx = (x - offset_x) as usize * sprite.width / fit_w as usize;
            let ty = (y - offset_y) as usize * sprite.height / fit_h as usize;
            pixel = sprite.get_pixel(tx, ty).blend_over(pixel);
        }
        pixel
    };
    for y in (0..height).step_by(2) {
        for x in (0..width).step_by(2) {
            fb.set_overlay_quad(
                aperture.x + x / 2,
                aperture.y * 2 + y / 2,
                [
                    sample(x, y),
                    sample(x + 1, y),
                    sample(x, y + 1),
                    sample(x + 1, y + 1),
                ],
            );
        }
    }
}

pub(crate) fn button(ui: &mut UiCanvas, rect: Rect, label: &str, focused: bool, enabled: bool) {
    let ink = match (focused, enabled) {
        (true, true) => Palette::TEXT_GOLD,
        (false, true) => Palette::TEXT_BRIGHT,
        (_, false) => Palette::TEXT_MUTED,
    };
    let surface = if focused {
        Color::rgba(56, 43, 36, 244)
    } else {
        Color::rgba(21, 21, 27, 220)
    };
    let surface = ui
        .get_cell(rect.x, rect.y)
        .and_then(|cell| cell.bg)
        .map_or(surface, |backing| surface.blend_over(backing));
    ui.fill_rect(&rect, surface);
    let row = rect.y + rect.h / 2;
    let label = truncate_ellipsis(label, rect.w.saturating_sub(3) as usize);
    let marker = if focused { '▸' } else { ' ' };
    ui.set_cell(rect.x + 1, row, UiCell::new(marker, ink, Some(surface)));
    let col = rect.x + ((rect.w - text_width(&label) as i32) / 2).max(2);
    ui.print_styled(col, row, &label, ink, Some(surface), focused, !enabled);
}

pub(crate) fn offer(ui: &mut UiCanvas, rect: Rect, name: &str, detail: &str, focused: bool) {
    let surface = if focused {
        Color::rgb(46, 36, 34)
    } else {
        Color::rgb(24, 24, 31)
    };
    let ink = if focused {
        Palette::TEXT_GOLD
    } else {
        Palette::TEXT_BRIGHT
    };
    let x = (rect.x + 2) as usize;
    let width = rect.w.saturating_sub(4) as usize;
    ui.fill_rect(&rect, surface);
    ui.print_bold(
        x,
        rect.y as usize,
        &truncate_ellipsis(name, width),
        ink,
        Some(surface),
    );
    ui.print(
        x,
        rect.y as usize + 1,
        &truncate_ellipsis(detail, width),
        Palette::TEXT_MUTED,
        Some(surface),
    );
}

pub(crate) fn meter(ui: &mut UiCanvas, rect: Rect, live: f32, trail: f32, fill: Color) {
    const BLOCKS: [char; 9] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];
    for col in 0..rect.w {
        let covered = |fraction: f32| (fraction * rect.w as f32 - col as f32).clamp(0.0, 1.0);
        let visible = covered(live);
        let track = Color::rgb(48, 40, 45).lerp(Color::rgb(151, 99, 61), covered(trail));
        let shade = fill.lerp(
            Palette::TEXT_BRIGHT,
            0.18 * (1.0 - col as f32 / rect.w as f32),
        );
        let glyph = BLOCKS[(visible * 8.0).round() as usize];
        ui.set_cell(
            rect.x + col,
            rect.y,
            UiCell::new(glyph, shade, Some(track))
                .paint(Paint::Meter((visible * 255.0).round() as u8)),
        );
    }
}
