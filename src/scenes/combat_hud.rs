use crate::assets::palette::Palette;
use crate::engine::color::Color;
use crate::game::{classes::ClassKind, inventory::ForgeState, player::Player};
use crate::ui::{
    Rect, UiCanvas, UiCell, canvas::PanelStyle, text_width, truncate_ellipsis, widgets::meter,
    word_wrap,
};

pub(super) const PLATE: Option<Color> = Some(Color::rgba(17, 16, 19, 235));
const BRASS: Color = Color::rgb(163, 140, 104);
const HP_WIDTH: usize = 23;

pub(super) fn draw_death_notice(ui: &mut UiCanvas, elapsed: f32) {
    let row = ui.rows / 2;
    let fade = (elapsed / 0.45).clamp(0.0, 1.0);
    let ink = Color::rgb(62, 26, 30).lerp(Color::rgb(221, 76, 72), fade);
    let mut style = PanelStyle::single();
    style.bg_color = Some(Color::rgba(21, 13, 17, 239));
    style.title_color = ink;
    style.border_color = Color::rgb(91, 47, 42);
    let x = (ui.cols.saturating_sub(40)) / 2;
    ui.draw_panel(
        Rect::from_dims(x as i32, row as i32 - 2, 40, 6),
        "You died",
        style,
    );
    let prompt = if elapsed >= 0.4 {
        "[Enter] Return to bonfire"
    } else {
        "Returning to bonfire"
    };
    ui.print_centered(row + 1, prompt, Palette::TEXT_BRIGHT, style.bg_color);
}

pub(super) fn draw_victory(ui: &mut UiCanvas, title: &str, epilogue: &str) {
    let width = ui.cols.saturating_sub(10).min(70);
    let x = (ui.cols - width) / 2;
    let y = ui.rows / 2 + 3;
    let lines = word_wrap(epilogue, width.saturating_sub(8));
    let style = PanelStyle::double();
    ui.draw_panel(
        Rect::from_dims(x as i32, y as i32, width, 5 + lines.len()),
        title,
        style,
    );
    for (i, line) in lines.iter().enumerate() {
        ui.print_centered(y + 2 + i, line, Palette::TEXT_BRIGHT, style.bg_color);
    }
    ui.print_centered(
        y + 3 + lines.len(),
        "[Enter] Continue",
        Palette::TEXT_GOLD,
        style.bg_color,
    );
}

pub(super) fn draw_region(ui: &mut UiCanvas, region: &str) {
    let label = truncate_ellipsis(region, 29);
    let x = ui.cols.saturating_sub(text_width(&label) + 2);
    ui.print(x, 4, &label, BRASS, PLATE);
}

pub(super) fn draw_player(ui: &mut UiCanvas, player: &Player, pace_key: &str) {
    let (name, accent) = player
        .equipped_class
        .map_or(("Unbound Wanderer", Palette::TEXT_MUTED), |class| {
            (class.display_name(), class.accent_color())
        });
    let crest = match player.equipped_class {
        Some(ClassKind::Knight) => '◆',
        Some(ClassKind::Assassin) => '◈',
        Some(ClassKind::Mage) => '✦',
        Some(ClassKind::Hunter) => '⚡',
        Some(ClassKind::Alchemist) => '☾',
        _ => '◇',
    };
    ui.print_bold(
        2,
        1,
        &format!("{crest}  {name}"),
        BRASS.lerp(accent, 0.35),
        PLATE,
    );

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
    let hp_label = if accessibility.colorblind_signals && low_health {
        "HP!"
    } else {
        "HP"
    };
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
    draw_meter(
        ui,
        7,
        row,
        small_width,
        stamina,
        0.0,
        Color::rgb(112, 178, 96),
    );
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
        draw_meter(
            ui,
            7,
            row,
            small_width,
            posture,
            0.0,
            Color::rgb(218, 172, 78),
        );
        row += 1;
    }

    let mut col = 2;
    for (marker, label, timer, color) in [
        (
            "[P] ",
            "Poison",
            player.poison_timer,
            Color::rgb(167, 186, 109),
        ),
        ("[A] ", "Acid", player.acid_timer, Color::rgb(224, 155, 96)),
    ] {
        if timer > 0.0 {
            let marker = if accessibility.colorblind_signals {
                marker
            } else {
                ""
            };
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
            &format!(
                " Blight {:.1} · {} ",
                corruption.level(),
                corruption.tier().label()
            ),
            Color::rgb(202, 162, 229),
            PLATE,
        );
    }
}

pub(super) fn draw_loadout(
    ui: &mut UiCanvas,
    player: &Player,
    inventory: &crate::game::inventory::Inventory,
) {
    let (weapon, action) = match player.equipped_class {
        Some(ClassKind::Knight) => ("Longsword", "Guard counter"),
        Some(ClassKind::Assassin) => ("Obsidian stiletto", "Shadowstep"),
        Some(ClassKind::Mage) => ("Astrologer staff", "Nova"),
        Some(ClassKind::Hunter) => ("Pistol sword", "Flintlock"),
        Some(ClassKind::Alchemist) => ("Reagent vials", "Arcane Eye"),
        Some(ClassKind::Wanderer) | None => return,
    };
    let row = ui.rows.saturating_sub(8);
    let ability = if player.secondary_cooldown > 0.0 {
        format!("  {action}  {:.1}s  ", player.secondary_cooldown)
    } else {
        format!("  {action}  ")
    };
    ui.print_bold(
        2,
        row,
        &format!("  {weapon}  "),
        Palette::TEXT_BRIGHT,
        PLATE,
    );
    ui.print(2, row + 1, &ability, BRASS, PLATE);
    if let Some(item) = inventory
        .slots
        .iter()
        .flatten()
        .find(|item| item.category.eq_ignore_ascii_case("consumable"))
    {
        let text = crate::ui::truncate_ellipsis(&format!("  {} ×{}  ", item.name, item.count), 30);
        ui.print(2, row + 2, &text, item.rarity.color(), PLATE);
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
        ui.cols.saturating_sub(text_width(&text) + 2),
        3,
        &text,
        Palette::TEXT_GOLD,
        PLATE,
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
    ui.set_cell(x as i32 - 1, row as i32, UiCell::new('╶', BRASS, PLATE));
    meter(
        ui,
        Rect::from_dims(x as i32, row as i32, width, 1),
        live,
        trail,
        fill,
    );
    ui.set_cell(
        (x + width) as i32,
        row as i32,
        UiCell::new('╴', BRASS, PLATE),
    );
}
