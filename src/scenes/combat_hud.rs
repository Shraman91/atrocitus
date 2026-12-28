use crate::assets::palette::Palette;
use crate::engine::color::Color;
use crate::game::{classes::ClassKind, player::Player};
use crate::ui::{text_width, UiCanvas, UiCell};

pub(super) const PLATE: Option<Color> = Some(Color::rgb(17, 16, 19));
const BRASS: Color = Color::rgb(163, 140, 104);
const TRACK: Color = Color::rgb(48, 40, 45);
const HP_WIDTH: usize = 23;

pub(super) fn draw_death_notice(ui: &mut UiCanvas, elapsed: f32) {
    let row = ui.rows / 2;
    let fade = (elapsed / 0.45).clamp(0.0, 1.0);
    let ink = Color::rgb(62, 26, 30).lerp(Color::rgb(221, 76, 72), fade);
    let bg = Some(Color::rgb(21, 13, 17));
    ui.print_centered(
        row.saturating_sub(1),
        "───────────────",
        Color::rgb(91, 47, 42),
        bg,
    );
    ui.print_centered(row, "  Y O U  D I E D  ", ink, bg);
    ui.print_centered(row + 2, "Returning to bonfire", Palette::TEXT_MUTED, PLATE);
}

pub(super) fn draw_player(ui: &mut UiCanvas, player: &Player) {
    let (name, accent) = player
        .equipped_class
        .map_or(("Unbound Wanderer", Palette::TEXT_MUTED), |class| {
            (class.display_name(), class.accent_color())
        });
    ui.print_bold(2, 1, name, BRASS.lerp(accent, 0.35), PLATE);

    let pace = format!("[R] {}", player.move_mode.label());
    ui.print(
        ui.cols.saturating_sub(text_width(&pace) + 2),
        2,
        &pace,
        BRASS,
        PLATE,
    );
    let souls = format!("◆  {} Souls", player.souls);
    ui.print_bold(
        ui.cols.saturating_sub(text_width(&souls) + 2),
        1,
        &souls,
        Palette::TEXT_GOLD,
        PLATE,
    );

    let max_hp = player.max_hp.max(1) as f32;
    let health = player.hp as f32 / max_hp;
    let low_health = health <= 0.3;
    let crimson = Color::rgb(172, 45, 58).lerp(
        Color::rgb(248, 107, 87),
        if low_health { 0.62 } else { 0.22 },
    );
    ui.print(2, 2, "HP", Palette::TEXT_BRIGHT, PLATE);
    draw_meter(
        ui,
        7,
        2,
        HP_WIDTH,
        health,
        player.health_trail() / max_hp,
        crimson,
    );
    ui.print(
        32,
        2,
        &format!("{:>3}/{:<3}", player.hp, player.max_hp),
        Palette::TEXT_BRIGHT,
        PLATE,
    );

    let mut row = 3;
    if player.equipped_class == Some(ClassKind::Mage) {
        let mana = player.mana / player.max_mana.max(1.0);
        ui.print(2, row, "Mana", Palette::TEXT_BRIGHT, PLATE);
        draw_meter(ui, 7, row, 17, mana, 0.0, Color::rgb(83, 157, 202));
        ui.print(
            26,
            row,
            &format!("{:>3.0}/{:<3.0}", player.mana, player.max_mana),
            Palette::TEXT_BRIGHT,
            PLATE,
        );
        row += 1;
    }

    let stamina = player.stamina / player.max_stamina.max(1.0);
    ui.print(2, row, "Stam", Palette::TEXT_BRIGHT, PLATE);
    draw_meter(ui, 7, row, 17, stamina, 0.0, Color::rgb(112, 178, 96));
    ui.print(
        26,
        row,
        &format!("{:>3.0}/{:<3.0}", player.stamina, player.max_stamina),
        Palette::TEXT_BRIGHT,
        PLATE,
    );
    row += 1;

    if player.posture > 0.5 {
        let posture = player.posture / player.max_posture.max(1.0);
        ui.print(2, row, "Post", Palette::TEXT_GOLD, PLATE);
        draw_meter(ui, 7, row, 17, posture, 0.0, Color::rgb(218, 172, 78));
        row += 1;
    }

    let mut col = 2;
    for (label, timer, color) in [
        ("Poison", player.poison_timer, Color::rgb(167, 186, 109)),
        ("Acid", player.acid_timer, Color::rgb(224, 155, 96)),
    ] {
        if timer > 0.0 {
            let status = format!(" {label} {timer:.1}s ");
            ui.print(col, row, &status, color, PLATE);
            col += text_width(&status) + 1;
        }
    }
    if player.guard_break_timer > 0.0 && !player.is_dead {
        ui.print(col, row, " Guard Broken ", Color::rgb(240, 104, 84), PLATE);
    } else if player.deflect_feedback_timer > 0.0 && !player.is_dead {
        ui.print(col, row, " Deflected ", Palette::TEXT_GOLD, PLATE);
    } else if player.guard_counter_timer > 0.0 && !player.is_dead {
        ui.print(col, row, " Counter ", Palette::TEXT_GOLD, PLATE);
    } else if player.block_feedback_timer > 0.0 && !player.is_dead {
        ui.print(col, row, " Guarded ", Palette::TEXT_GOLD, PLATE);
    } else if player.recovering_attack() && !player.is_dead {
        ui.print(col, row, " Recovering ", Palette::TEXT_MUTED, PLATE);
    }
}

pub(super) fn draw_meter(
    ui: &mut UiCanvas,
    x: usize,
    row: usize,
    width: usize,
    live: f32,
    trail: f32,
    fill: Color,
) {
    const BLOCKS: [char; 9] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];
    ui.set_cell(x as i32 - 1, row as i32, UiCell::new('╶', BRASS, PLATE));
    for col in 0..width {
        let covered = |fraction: f32| (fraction * width as f32 - col as f32).clamp(0.0, 1.0);
        let visible = covered(live);
        let recent = covered(trail);
        let back = TRACK.lerp(Color::rgb(151, 99, 61), recent);
        let shade = fill.lerp(
            Palette::TEXT_BRIGHT,
            0.18 * (1.0 - col as f32 / width as f32),
        );
        let glyph = BLOCKS[(visible * 8.0).round() as usize];
        ui.set_cell(
            (x + col) as i32,
            row as i32,
            UiCell::new(glyph, shade, Some(back)),
        );
    }
    ui.set_cell(
        (x + width) as i32,
        row as i32,
        UiCell::new('╴', BRASS, PLATE),
    );
}
