use super::*;
use atrocitus::engine::Color;
use unicode_width::UnicodeWidthChar;

const BG: Color = Color::rgb(20, 23, 33);
const RAIL: Color = Color::rgb(30, 35, 49);
const INPUT: Color = Color::rgb(13, 16, 25);
const SELECTED: Color = Color::rgb(67, 57, 49);
const HOVER: Color = Color::rgb(46, 52, 70);
const EDGE: Color = Color::rgb(57, 62, 78);
const INK: Color = Color::rgb(218, 221, 230);
const MUTED: Color = Color::rgb(157, 170, 191);
const GOLD: Color = Color::rgb(240, 195, 116);
const WARNING: Color = Color::rgb(243, 142, 130);

struct Layout<'a> {
    ui: &'a mut UiCanvas,
    hits: &'a mut Vec<Hit>,
    pointer: Option<(f32, f32)>,
}

impl Layout<'_> {
    fn line(&mut self, x: i32, y: i32, width: i32, text: &str, color: Color) {
        if x < 0 || y < 0 || width <= 0 {
            return;
        }
        let mut available = width as usize;
        let text: String = text
            .chars()
            .take_while(|character| {
                let columns = character.width().unwrap_or(0);
                if columns > available || character.is_control() {
                    return false;
                }
                available -= columns;
                true
            })
            .collect();
        let bg = self.ui.get_cell(x, y).and_then(|cell| cell.bg);
        self.ui.print(x as usize, y as usize, &text, color, bg);
    }

    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, bg: Color) {
        self.ui.fill_rect(&Rect::new(x, y, width, height), bg);
    }

    fn button(&mut self, x: i32, y: i32, width: i32, label: &str, action: Action, selected: bool) {
        let rect = Rect::new(x, y, width, 2);
        let hovered = self
            .pointer
            .is_some_and(|(px, py)| rect.contains(px as i32, (py * 0.5) as i32));
        let bg = if selected {
            SELECTED
        } else if hovered {
            HOVER
        } else {
            RAIL
        };
        self.ui.fill_rect(&rect, bg);
        self.line(
            x + 1,
            y,
            width - 2,
            label,
            if selected { GOLD } else { INK },
        );
        self.hits.push(Hit { rect, action });
    }
}

pub fn draw(
    editor: &Editor,
    stats: &PreviewStats,
    error: Option<&str>,
    ui: &mut UiCanvas,
    hits: &mut Vec<Hit>,
    pointer: Option<(f32, f32)>,
) {
    let mut layout = Layout { ui, hits, pointer };
    layout.fill(0, 0, COLS as i32, 5, BG);
    layout.fill(0, 4, COLS as i32, 1, EDGE);
    layout.fill(0, 5, 22, 41, BG);
    layout.fill(94, 5, 38, 41, BG);
    layout.fill(21, 5, 1, 41, EDGE);
    layout.fill(94, 5, 1, 41, EDGE);
    layout.fill(0, 46, COLS as i32, 2, BG);
    layout.line(2, 1, 29, "ATROCITUS  /  WORLD EDITOR", GOLD);
    if let Some(file) = editor
        .session
        .source_path
        .as_ref()
        .and_then(|path| path.file_name())
    {
        layout.line(2, 2, 29, &file.to_string_lossy(), MUTED);
    }
    let toolbar = [
        ("World", Action::World, !editor.show_assets),
        ("Assets", Action::Assets, editor.show_assets),
        ("Open", Action::Open, false),
        ("Export", Action::Export, false),
        ("Undo", Action::Undo, false),
        ("Redo", Action::Redo, false),
        ("Validate", Action::Validate, false),
        ("Stats", Action::Diagnostics, editor.diagnostics),
    ];
    for (i, (label, action, selected)) in toolbar.into_iter().enumerate() {
        layout.button(33 + i as i32 * 12, 1, 11, label, action, selected);
    }
    layout.line(
        2,
        46,
        109,
        &editor.message,
        if error.is_some() { WARNING } else { INK },
    );
    layout.line(
        113,
        46,
        17,
        if editor.dirty {
            "Unsaved edits"
        } else {
            "Area document"
        },
        if editor.dirty { GOLD } else { MUTED },
    );

    if editor.show_assets {
        asset_controls(editor, &mut layout);
    } else {
        world_controls(editor, stats, error, &mut layout);
    }
    if let Some(input) = &editor.dialog {
        text_dialog(input, &mut layout);
    }
}

fn world_controls(editor: &Editor, stats: &PreviewStats, error: Option<&str>, ui: &mut Layout<'_>) {
    ui.line(2, 6, 18, "REGIONS", GOLD);
    for (i, room) in editor.session.area.parts.iter().enumerate() {
        let label = match room.id {
            ForestPartId::Chapel => "Desecrated Chapel",
            ForestPartId::AutumnWoods => "Autumnal Woods",
            ForestPartId::DeepForest => "Gloomwood Deep",
            ForestPartId::CastleKeep => "Dread Keep",
        };
        ui.button(
            2,
            8 + i as i32 * 2,
            19,
            label,
            Action::Region(room.id),
            editor.room == room.id,
        );
    }

    ui.line(2, 18, 18, "VIEWPORT", GOLD);
    ui.button(
        2,
        20,
        19,
        if editor.perspective {
            "Perspective"
        } else {
            "Orthographic"
        },
        Action::Projection,
        editor.perspective,
    );
    ui.button(2, 22, 19, "Frame region", Action::FrameRegion, false);
    ui.button(
        2,
        24,
        19,
        "Collision overlay",
        Action::Collision,
        editor.guides.collision,
    );
    ui.button(
        2,
        26,
        19,
        "Light influence",
        Action::Lights,
        editor.guides.lights,
    );
    let view = editor.view();
    ui.line(
        2,
        30,
        19,
        &format!("Focus {:.0}, {:.0}", view.x, view.y),
        MUTED,
    );
    ui.line(2, 31, 19, &format!("Zoom {:.2}x", view.lens), MUTED);
    ui.line(
        2,
        32,
        19,
        &format!("Yaw {:.0} deg", view.yaw.to_degrees()),
        MUTED,
    );
    if let Some((x, y)) = ui
        .pointer
        .filter(|p| in_scene(*p))
        .and_then(|p| editor.ground(p))
    {
        ui.line(2, 34, 19, &format!("Pointer {x:.0}, {y:.0}"), INK);
    }
    ui.line(2, 38, 18, "Wheel  Zoom", MUTED);
    ui.line(2, 39, 18, "Middle-drag  Pan", MUTED);
    ui.line(2, 40, 18, "Q / E  Orbit", MUTED);
    ui.line(2, 41, 18, "Ctrl+Z/Y History", MUTED);

    ui.line(97, 6, 33, "AUTHORING TOOLS", GOLD);
    for (i, tool) in Tool::ALL.into_iter().enumerate() {
        ui.button(
            97 + (i % 2) as i32 * 17,
            8 + (i / 2) as i32 * 2,
            16,
            tool.label(),
            Action::Tool(tool),
            editor.tool == tool,
        );
    }

    if editor.diagnostics {
        diagnostics(stats, error, ui);
        return;
    }

    if matches!(
        editor.tool,
        Tool::Terrain | Tool::Geometry | Tool::Prop | Tool::Enemy | Tool::Gateway
    ) {
        let brush = editor.brush;
        let label = match editor.tool {
            Tool::Prop => format!("{:?}", brush.prop),
            Tool::Enemy => brush.enemy.display_name().into(),
            Tool::Gateway => {
                if brush.return_gateway {
                    "Return gateway".into()
                } else {
                    "Forward gateway".into()
                }
            }
            _ => format!("{:?}", brush.material),
        };
        ui.line(97, 24, 32, "BRUSH", GOLD);
        ui.button(97, 26, 4, "<", Action::PrevBrush, false);
        ui.fill(101, 26, 23, 2, INPUT);
        ui.line(102, 26, 22, &label, INK);
        ui.button(125, 26, 4, ">", Action::NextBrush, false);
        if matches!(editor.tool, Tool::Terrain | Tool::Geometry) {
            ui.fill(122, 26, 2, 2, brush.material.color());
        }
    }

    ui.line(97, 30, 32, "SELECTION", GOLD);
    if let Some(selection) = editor.selection {
        ui.line(97, 32, 32, selection.0.label(), INK);
        if let Some((x, y)) = selection.point(editor.part()) {
            ui.line(
                97,
                33,
                32,
                &format!("World position  {x:.1}, {y:.1}"),
                MUTED,
            );
        }
        ui.button(97, 35, 16, "Properties", Action::Edit, false);
        if selection.0 != Tool::Spawn {
            ui.button(114, 35, 16, "Delete", Action::Remove, false);
        }
    } else {
        ui.line(97, 32, 32, "Click an object with Select.", MUTED);
    }
    let instruction = match editor.tool {
        Tool::Terrain => "Drag to paint 16-pixel tiles.",
        Tool::Collision | Tool::Geometry => "Drag a rectangle on the ground.",
        Tool::Select => "Enter opens object properties.",
        Tool::Gateway => "Use Properties to set the target.",
        Tool::Fog => "Set color and density in RON.",
        Tool::Arena => "Place in Dread Keep.",
        _ => "Click on the ground to place.",
    };
    ui.line(97, 42, 33, instruction, MUTED);
}

fn diagnostics(stats: &PreviewStats, error: Option<&str>, ui: &mut Layout<'_>) {
    ui.line(97, 24, 32, "RENDER DIAGNOSTICS", GOLD);
    for (i, line) in atrocitus::ui::word_wrap(&stats.adapter, 32)
        .iter()
        .take(2)
        .enumerate()
    {
        ui.line(97, 25 + i as i32, 32, line, INK);
    }
    ui.line(
        97,
        27,
        33,
        &format!("Output {}x{}", stats.viewport[0], stats.viewport[1]),
        INK,
    );
    ui.line(
        97,
        28,
        33,
        &format!(
            "Scene {}x{} (3x logical)",
            stats.internal[0], stats.internal[1]
        ),
        INK,
    );
    ui.line(
        97,
        29,
        33,
        &format!("Draws {} + {} shadow", stats.draws, stats.shadow_draws),
        INK,
    );
    ui.line(
        97,
        30,
        33,
        &format!(
            "Instances {} / vertices {}",
            stats.instances, stats.mesh_vertices
        ),
        INK,
    );
    ui.line(
        97,
        31,
        33,
        &format!(
            "Lights {} / atlas frames {}",
            stats.lights, stats.atlas_entries
        ),
        INK,
    );
    ui.line(
        97,
        32,
        33,
        &format!(
            "Texture est. {:.1} MiB",
            stats.texture_bytes as f32 / 1048576.0
        ),
        INK,
    );
    ui.line(
        97,
        33,
        33,
        &format!(
            "Atlas resident {:.1} MiB",
            stats.atlas_bytes as f32 / 1048576.0
        ),
        INK,
    );
    ui.line(
        97,
        34,
        33,
        &format!("Submitted indices {}", stats.mesh_indices),
        MUTED,
    );
    let [atlas, ground, mesh, instance] = stats.upload_bytes;
    ui.line(
        97,
        35,
        33,
        &format!("Atlas/ground {atlas}/{ground} B"),
        MUTED,
    );
    ui.line(
        97,
        36,
        33,
        &format!("Mesh/instances {mesh}/{instance} B"),
        MUTED,
    );
    if let Some([world, shadow, bloom, composite]) = stats.pass_ms {
        ui.line(
            97,
            38,
            33,
            &format!("World {world:.2}   Shadow {shadow:.2} ms"),
            INK,
        );
        ui.line(
            97,
            39,
            33,
            &format!("Bloom {bloom:.2}   Composite {composite:.2} ms"),
            INK,
        );
    } else {
        ui.line(97, 38, 33, "GPU timestamps unavailable", MUTED);
    }
    if let Some(error) = error {
        ui.line(97, 41, 33, "GPU VALIDATION", WARNING);
        for (i, line) in atrocitus::ui::word_wrap(error, 32)
            .into_iter()
            .take(4)
            .enumerate()
        {
            ui.line(97, 42 + i as i32, 33, &line, WARNING);
        }
    } else {
        ui.line(97, 42, 33, "Shader validation active", MUTED);
    }
}

fn asset_controls(editor: &Editor, ui: &mut Layout<'_>) {
    let gallery = &editor.gallery;
    ui.line(2, 6, 18, "CLASS MANTLES", GOLD);
    for (i, name) in gallery.names.iter().enumerate() {
        ui.button(
            2,
            8 + i as i32 * 2,
            19,
            name,
            Action::Asset(i),
            gallery.asset_index() == i,
        );
    }
    ui.line(2, 21, 18, "DIRECTION", GOLD);
    for (i, dir) in gallery::DIRECTIONS.iter().enumerate() {
        ui.button(
            2,
            23 + i as i32 * 2,
            19,
            dir,
            Action::Direction(i),
            gallery.direction == i,
        );
    }
    ui.button(2, 33, 19, "Pivot", Action::Pivot, gallery.pivot);
    ui.button(2, 35, 19, "Hit / hurt bounds", Action::Boxes, gallery.boxes);
    ui.line(97, 6, 32, "ANIMATION CLIPS", GOLD);
    for (i, clip) in gallery.clips().enumerate() {
        let (_, label) = clip.name.split_once('_').unwrap_or(("", &clip.name));
        ui.button(
            97 + (i % 2) as i32 * 17,
            8 + (i / 2) as i32 * 2,
            16,
            label,
            Action::Clip(i),
            gallery.clip == i,
        );
    }
    ui.line(97, 22, 32, "TEXTURE CHANNEL", GOLD);
    for (i, mode) in [Channel::Albedo, Channel::Emissive, Channel::Normal]
        .into_iter()
        .enumerate()
    {
        ui.button(
            97 + i as i32 * 11,
            24,
            10,
            mode.label(),
            Action::Channel(mode),
            gallery.channel == mode,
        );
    }
    ui.line(97, 28, 32, "EQUIPMENT LAYERS", GOLD);
    for (i, layer) in ["Composite", "Base"].into_iter().enumerate() {
        ui.button(
            97 + i as i32 * 17,
            30,
            16,
            layer,
            Action::Layer(i),
            gallery.layer == i,
        );
    }
    if let Some(sheet) = gallery.sheet() {
        for (i, layer) in sheet.meta.equipment_layers.iter().take(4).enumerate() {
            ui.button(
                97,
                32 + i as i32 * 2,
                32,
                &layer.id,
                Action::Layer(i + 2),
                gallery.layer == i + 2,
            );
        }
    } else {
        ui.line(
            25,
            15,
            60,
            "No validated mantles found under assets/characters.",
            WARNING,
        );
    }
    if let Some(animation) = gallery.animation() {
        ui.line(
            97,
            41,
            32,
            if animation.hitbox.is_some() {
                "Coral  Authored hitbox"
            } else if gallery.attack_sample_available() {
                "Coral  Runtime attack sample"
            } else {
                "No hitbox for this clip"
            },
            MUTED,
        );
        ui.line(
            97,
            42,
            32,
            if animation.hurtbox.is_some() {
                "Teal  Authored hurtbox"
            } else {
                "Teal  Runtime body hurtbox"
            },
            MUTED,
        );
        ui.line(97, 43, 32, "Gold  Source pivot", MUTED);
        ui.fill(22, 42, 72, 4, BG);
        ui.line(
            24,
            42,
            65,
            &format!(
                "{}   Frame {}/{}   {:.0} ms per frame",
                animation.name,
                gallery.frame + 1,
                animation.frames.len(),
                animation.frame_duration * 1000.0
            ),
            GOLD,
        );
        ui.button(
            24,
            44,
            9,
            if gallery.playing { "Pause" } else { "Play" },
            Action::Playback,
            gallery.playing,
        );
        ui.button(34, 44, 4, "<", Action::Step(-1), false);
        ui.button(39, 44, 4, ">", Action::Step(1), false);
        for (i, _) in animation.frames.iter().take(11).enumerate() {
            ui.button(
                44 + i as i32 * 4,
                44,
                4,
                &(i + 1).to_string(),
                Action::Frame(i),
                i == gallery.frame,
            );
        }
        let events: Vec<_> = animation
            .events
            .iter()
            .filter(|event| event.frame == gallery.frame)
            .map(|event| event.name.as_str())
            .collect();
        if !events.is_empty() {
            ui.fill(24, 6, 68, 2, BG);
            ui.line(25, 6, 64, &events.join("  /  "), GOLD);
        }
    }
}

fn text_dialog(input: &TextInput, ui: &mut Layout<'_>) {
    ui.hits.clear();
    let (title, close) = match input.mode {
        Dialog::Open => ("OPEN AREA", "Open"),
        Dialog::Export => ("EXPORT NEW AREA FILE", "Export"),
        Dialog::Record(_) => ("OBJECT PROPERTIES  /  RON", "Apply"),
    };
    let multiline = matches!(input.mode, Dialog::Record(_));
    let (y, height, rows) = if multiline { (9, 30, 22) } else { (16, 11, 3) };
    ui.fill(25, y, 82, height, EDGE);
    ui.fill(26, y + 1, 80, height - 2, BG);
    ui.line(28, y + 1, 76, title, GOLD);
    ui.fill(28, y + 3, 76, rows + 1, INPUT);

    let mut lines = vec![String::new()];
    let mut line_width = 0;
    let mut caret_line = 0;
    for i in 0..=input.value.len() {
        if i == input.caret {
            if line_width >= 72 {
                lines.push(String::new());
                line_width = 0;
            }
            caret_line = lines.len() - 1;
            lines.last_mut().expect("text row").push('|');
            line_width += 1;
        }
        if let Some(&ch) = input.value.get(i) {
            if ch == '\n' {
                lines.push(String::new());
                line_width = 0;
                continue;
            }
            let width = ch.width().unwrap_or(0);
            if line_width + width > 72 {
                lines.push(String::new());
                line_width = 0;
            }
            lines.last_mut().expect("text row").push(ch);
            line_width += width;
        }
    }
    let first = caret_line.saturating_sub(rows as usize - 1);
    for (i, row) in lines.iter().skip(first).take(rows as usize).enumerate() {
        ui.line(
            29,
            y + 3 + i as i32,
            73,
            row,
            if input.select_all { GOLD } else { INK },
        );
    }
    let note = match input.mode {
        Dialog::Open => "Path to an area .ron file",
        Dialog::Export => "New .ron file in an existing directory",
        Dialog::Record(_) => "Ctrl+Enter applies the record",
    };
    ui.line(29, y + height - 4, 45, note, MUTED);
    ui.button(76, y + height - 4, 12, "Cancel", Action::Cancel, false);
    ui.button(89, y + height - 4, 13, close, Action::Accept, true);
}
