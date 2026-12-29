use crate::assets::palette::Palette;
use crate::engine::color::Color;
use crate::game::{classes::ClassKind, inventory::ForgeState, player::Player};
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
    let prompt = if elapsed >= 0.4 { "[Enter] Return to bonfire" } else { "Returning to bonfire" };
    ui.print_centered(row + 2, prompt, Palette::TEXT_MUTED, PLATE);
}

pub(super) fn draw_player(ui: &mut UiCanvas, player: &Player, pace_key: &str) {
    let (name, accent) = player
        .equipped_class
        .map_or(("Unbound Wanderer", Palette::TEXT_MUTED), |class| {
            (class.display_name(), class.accent_color())
        });
    ui.print_bold(2, 1, name, BRASS.lerp(accent, 0.35), PLATE);

    let pace = format!("[{pace_key}] {}", player.move_mode.label());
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

    let effective_max_hp = player.effective_max_hp();
    let max_hp = effective_max_hp as f32;
    let health = player.hp as f32 / max_hp;
    let low_health = health <= 0.3;
    let accessibility = player.accessibility();
    let extra_width = if accessibility.wide_hud { 7 } else { 0 };
    let small_width = 17 + extra_width;
    let crimson = Color::rgb(172, 45, 58).lerp(
        Color::rgb(248, 107, 87),
        if low_health { 0.62 } else { 0.22 },
    );
    let hp_label = if accessibility.colorblind_signals && low_health { "HP!" } else { "HP" };
    ui.print(2, 2, hp_label, Palette::TEXT_BRIGHT, PLATE);
    draw_meter(
        ui,
        7,
        2,
        HP_WIDTH + extra_width,
        health,
        player.health_trail() / max_hp,
        crimson,
    );
    ui.print(
        32 + extra_width,
        2,
        &format!("{:>3}/{:<3}", player.hp, effective_max_hp),
        Palette::TEXT_BRIGHT,
        PLATE,
    );

    let mut row = 3;
    if player.equipped_class == Some(ClassKind::Mage) {
        let mana = player.mana / player.max_mana.max(1.0);
        ui.print(2, row, "Mana", Palette::TEXT_BRIGHT, PLATE);
        draw_meter(ui, 7, row, small_width, mana, 0.0, Color::rgb(83, 157, 202));
        ui.print(
            26 + extra_width,
            row,
            &format!("{:>3.0}/{:<3.0}", player.mana, player.max_mana),
            Palette::TEXT_BRIGHT,
            PLATE,
        );
        row += 1;
    }

    let stamina = player.stamina / player.max_stamina.max(1.0);
    ui.print(2, row, "Stam", Palette::TEXT_BRIGHT, PLATE);
    draw_meter(ui, 7, row, small_width, stamina, 0.0, Color::rgb(112, 178, 96));
    ui.print(
        26 + extra_width,
        row,
        &format!("{:>3.0}/{:<3.0}", player.stamina, player.max_stamina),
        Palette::TEXT_BRIGHT,
        PLATE,
    );
    row += 1;

    if player.posture > 0.5 {
        let posture = player.posture / player.max_posture.max(1.0);
        ui.print(2, row, "Post", Palette::TEXT_GOLD, PLATE);
        draw_meter(ui, 7, row, small_width, posture, 0.0, Color::rgb(218, 172, 78));
        row += 1;
    }

    let mut col = 2;
    for (marker, label, timer, color) in [
        ("[P] ", "Poison", player.poison_timer, Color::rgb(167, 186, 109)),
        ("[A] ", "Acid", player.acid_timer, Color::rgb(224, 155, 96)),
    ] {
        if timer > 0.0 {
            let marker = if accessibility.colorblind_signals { marker } else { "" };
            let status = format!(" {marker}{label} {timer:.1}s ");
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
    let corruption = player.corruption();
    if corruption.level() > 0.0 {
        ui.print(
            2,
            row + 1,
            &format!(" Blight {:.1} · {} ", corruption.level(), corruption.tier().label()),
            Color::rgb(202, 162, 229),
            PLATE,
        );
    }
}

pub(super) fn draw_durability(ui: &mut UiCanvas, forge: ForgeState) {
    let durability = forge.durability();
    if durability > 25 {
        return;
    }
    let text = if durability == 0 {
        "Gear worn out · repair at forge".into()
    } else {
        format!("Gear {durability}% · repair at forge")
    };
    ui.print(
        ui.cols.saturating_sub(text_width(&text) + 2), 3, &text, Palette::TEXT_GOLD, PLATE,
    );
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
