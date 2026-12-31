use super::{Scene, SceneTransition};
use crate::assets::palette::Palette;
use crate::assets::sprites::SpriteBank;
use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::game::corruption::CorruptionState;
use crate::game::map::MapGrid;
use crate::game::world::{ForestLandmark, World};
use crate::game::world_graph::{WorldGraph, WorldState, can_traverse};
use crate::ui::canvas::PanelStyle;
use crate::ui::layout::Rect;
use crate::ui::{UiCanvas, truncate_ellipsis, widgets::meter};

pub struct MapScene {
    pub area_title: String,
    map_grid: MapGrid,
    player_pos: (f32, f32),
    player_angle: f32,
    bonfire_pos: (f32, f32),
    gate_pos: (f32, f32),
    npc_positions: Vec<(&'static str, (f32, f32), Color)>,
    world_size: (f32, f32),
    terrain: Vec<Color>,
    landmarks: Vec<ForestLandmark>,
    zoom: u8,
    center: [f32; 2],
    chart: Option<WorldChart>,
    chart_open: bool,
}

pub(crate) struct WorldChart {
    graph: WorldGraph,
    state: WorldState,
    corruption: CorruptionState,
    region: &'static str,
    hidden_seen: Option<&'static str>,
    greatwood_seen: bool,
}

impl WorldChart {
    pub(crate) fn new(
        graph: &WorldGraph,
        state: &WorldState,
        corruption: CorruptionState,
        region: &'static str,
    ) -> Self {
        Self {
            graph: graph.clone(),
            state: state.clone(),
            corruption,
            region,
            hidden_seen: None,
            greatwood_seen: false,
        }
    }

    pub(crate) fn with_encounter(mut self, greatwood_seen: bool) -> Self {
        self.greatwood_seen = greatwood_seen;
        self
    }

    pub(crate) fn with_hidden_route(mut self, seen: bool) -> Self {
        self.hidden_seen = seen.then_some("moonroot_cut");
        self
    }

    fn discovered(&self, id: &str) -> bool {
        self.region == id
            || self
                .state
                .discovered_regions
                .iter()
                .any(|region| region == id)
    }

    fn render(&self, ui: &mut UiCanvas, panel: Rect) {
        let style = PanelStyle::double();
        let bg = style.bg_color;
        ui.draw_panel(panel, "World routes", style);
        let left = panel.x as usize + 4;
        let top = panel.y as usize + 3;
        let split = panel.w as usize / 2;
        let right = left + split;
        let width = panel.right() as usize - right - 4;
        ui.print_bold(left, top, "SURVEYED REGIONS", Palette::TEXT_GOLD, bg);
        ui.print_bold(right, top, "LINKS AND SHORTCUTS", Palette::TEXT_GOLD, bg);
        for (i, node) in self
            .graph
            .regions
            .iter()
            .filter(|node| node.is_playable && self.discovered(&node.id))
            .take((panel.h as usize - 11) / 3)
            .enumerate()
        {
            let y = top + 2 + i * 3;
            let here = node.id == self.region;
            let mark = if here { "◆" } else { "◇" };
            let color = if here {
                Palette::TEXT_GOLD
            } else {
                Palette::TEXT_BRIGHT
            };
            ui.print_bold(
                left,
                y,
                &truncate_ellipsis(&format!("{mark}  {}", node.name), split - 4),
                color,
                bg,
            );
            ui.print(
                left + 3,
                y + 1,
                &truncate_ellipsis(&node.summary, split - 7),
                Palette::TEXT_MUTED,
                bg,
            );
        }
        let mut line = top + 2;
        for edge in self.graph.gateways.iter().filter(|edge| {
            self.discovered(&edge.from)
                && self.discovered(&edge.to)
                && edge.is_visible(&self.corruption)
                && (!edge.hidden_until_corrupted || self.hidden_seen == Some(edge.id.as_str()))
        }) {
            let Some(from) = self
                .graph
                .region(&edge.from)
                .filter(|node| node.is_playable)
            else {
                continue;
            };
            let Some(to) = self.graph.region(&edge.to).filter(|node| node.is_playable) else {
                continue;
            };
            let reverse = self
                .graph
                .gateway(&edge.to, &edge.from)
                .is_some_and(|back| {
                    !edge.shortcut
                        && !back.shortcut
                        && !back.hidden_until_corrupted
                        && can_traverse(back, &self.state, &self.corruption).is_ok()
                        && can_traverse(edge, &self.state, &self.corruption).is_ok()
                });
            if reverse && edge.from > edge.to {
                continue;
            }
            if line >= panel.bottom() as usize - 7 {
                break;
            }
            let source = from.name.strip_prefix("The ").unwrap_or(&from.name);
            let target = to.name.strip_prefix("The ").unwrap_or(&to.name);
            let marker = if reverse { "←→" } else { "→" };
            let status = if can_traverse(edge, &self.state, &self.corruption).is_err() {
                " · sealed"
            } else if edge.shortcut {
                " · shortcut"
            } else {
                ""
            };
            let label = format!("{source} {marker} {target}{status}");
            ui.print(
                right,
                line,
                &truncate_ellipsis(&label, width),
                Palette::TEXT_BRIGHT,
                bg,
            );
            line += 2;
        }
        if line == top + 2 {
            ui.print(
                right,
                line,
                "Explore another region to chart a route.",
                Palette::TEXT_MUTED,
                bg,
            );
        }
        let slain = self.state.has_flag(crate::game::narrative::GREATWOOD_SLAIN);
        if slain || self.greatwood_seen {
            let status = if slain { "defeated" } else { "encountered" };
            ui.print(
                right,
                panel.bottom() as usize - 5,
                &format!("Blighted Greatwood · {status}"),
                Palette::BONFIRE_ORANGE,
                bg,
            );
        }
        ui.print_centered(
            panel.bottom() as usize - 2,
            "◆ Current region     [Tab] Area map     [Esc] Close",
            Palette::TEXT_GOLD,
            bg,
        );
    }
}

impl MapScene {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        area_title: String,
        map_grid: MapGrid,
        player_pos: (f32, f32),
        player_angle: f32,
        bonfire_pos: (f32, f32),
        gate_pos: (f32, f32),
        npc_positions: Vec<(&'static str, (f32, f32), Color)>,
        world_size: (f32, f32),
    ) -> Self {
        Self {
            area_title,
            map_grid,
            player_pos,
            player_angle,
            bonfire_pos,
            gate_pos,
            npc_positions,
            world_size,
            terrain: Vec::new(),
            landmarks: Vec::new(),
            zoom: 1,
            center: [0.5, 0.5],
            chart: None,
            chart_open: false,
        }
    }

    pub fn with_forest_terrain(mut self, world: &World, landmarks: Vec<ForestLandmark>) -> Self {
        self.terrain.clone_from(&world.ground_pixels);
        self.landmarks = landmarks;
        self
    }

    pub(crate) fn with_world_chart(mut self, chart: WorldChart) -> Self {
        self.chart = Some(chart);
        self
    }

    fn view_span(&self) -> f32 {
        1.0 / f32::from(self.zoom)
    }

    fn view_origin(&self) -> [f32; 2] {
        let half = self.view_span() * 0.5;
        self.center.map(|component| component - half)
    }
}

impl Scene for MapScene {
    fn update(&mut self, _dt: f32, input: &InputState, _bank: &SpriteBank) -> SceneTransition {
        if input.just_pressed(VirtualKey::Escape)
            || input.action_pressed(crate::game::settings::Action::Map)
        {
            return SceneTransition::Pop;
        }
        if self.chart.is_some() && input.just_pressed(VirtualKey::Tab) {
            self.chart_open = !self.chart_open;
        }
        if self.chart_open {
            return SceneTransition::None;
        }
        let scroll = input.mouse_scroll_delta.signum();
        let zoom = (i32::from(self.zoom) + scroll).clamp(1, 4) as u8;
        if zoom != self.zoom && self.zoom == 1 {
            self.center = [
                self.player_pos.0 / self.world_size.0.max(1.0),
                self.player_pos.1 / self.world_size.1.max(1.0),
            ];
        }
        self.zoom = zoom;
        let dx = i32::from(input.just_pressed(VirtualKey::Right))
            - i32::from(input.just_pressed(VirtualKey::Left));
        let dy = i32::from(input.just_pressed(VirtualKey::Down))
            - i32::from(input.just_pressed(VirtualKey::Up));
        let half = self.view_span() * 0.5;
        for (center, direction) in self.center.iter_mut().zip([dx, dy]) {
            *center = (*center + direction as f32 * half * 0.45).clamp(half, 1.0 - half);
        }
        SceneTransition::None
    }

    fn render(&self, fb: &mut Framebuffer, ui: &mut UiCanvas, _bank: &SpriteBank) {
        ui.clear();
        crate::engine::postprocess::PostProcessor::apply_fade(fb, Color::BLACK, 0.62);
        // Grand expanded layout taking almost full screen width and height
        let pw = ui.cols.saturating_sub(6).min(180);
        let ph = ui.rows.saturating_sub(4).min(56);
        let px = (ui.cols.saturating_sub(pw)) / 2;
        let py = (ui.rows.saturating_sub(ph)) / 2;

        let panel_rect = Rect::new(px as i32, py as i32, pw as i32, ph as i32);
        if self.chart_open
            && let Some(chart) = &self.chart
        {
            chart.render(ui, panel_rect);
            return;
        }
        ui.draw_panel(panel_rect, &self.area_title, PanelStyle::double());

        let bg = Some(Color::rgb(14, 16, 22));

        // Map layout: Left = Large Exploration Grid, Right = Legend & Intel Panel
        let legend_w = 28;
        let map_w = pw.saturating_sub(legend_w + 4).max(30);
        let map_h = ph.saturating_sub(4).max(16);
        let map_ox = px + 2;
        let map_oy = py + 2;

        let is_colosseum = self.area_title.contains("COLOSSEUM");

        let span = self.view_span();
        let [left, top] = self.view_origin();
        // Sample only the surveyed terrain inside the current view.
        for r in 0..map_h {
            for c in 0..map_w {
                let u = left + (c as f32 + 0.5) / map_w as f32 * span;
                let v = top + (r as f32 + 0.5) / map_h as f32 * span;
                let grid_c = (u * self.map_grid.width as f32) as usize;
                let grid_r = (v * self.map_grid.height as f32) as usize;

                let explored = self.map_grid.is_explored(grid_c, grid_r);

                let (ch, fg, cell_bg) = if explored && !self.terrain.is_empty() {
                    let i = grid_r * self.map_grid.width + grid_c;
                    let color = self.terrain.get(i).copied().unwrap_or(Palette::STONE_DARK);
                    let ink = Color::rgb(48, 58, 72).lerp(color, 0.66);
                    ('·', ink.scale(1.43), Some(ink.scale(0.68)))
                } else {
                    let (ch, fg) = if is_colosseum {
                        let norm_x = (u - 0.5) / 0.44;
                        let norm_y = (v - 0.5) / 0.44;
                        let dist_sq = norm_x * norm_x + norm_y * norm_y;
                        let on_wall = (dist_sq - 1.0).abs() < 0.12;
                        let in_arena = dist_sq <= 1.0;

                        if on_wall {
                            ('█', Palette::STONE_DARK)
                        } else if !in_arena {
                            (' ', Color::BLACK)
                        } else if explored {
                            ('·', Color::rgb(55, 65, 80))
                        } else {
                            ('░', Color::rgb(22, 25, 34))
                        }
                    } else {
                        // Rectangular world boundary
                        let on_border_x = !(0.006..=0.994).contains(&u);
                        let on_border_y = !(0.016..=0.984).contains(&v);
                        if on_border_x || on_border_y {
                            ('█', Palette::STONE_COOL_DARK)
                        } else if explored {
                            ('·', Color::rgb(60, 72, 88))
                        } else {
                            (' ', Color::rgb(14, 16, 22))
                        }
                    };
                    (ch, fg, bg)
                };

                ui.print(
                    map_ox + c,
                    map_oy + r,
                    ch.encode_utf8(&mut [0; 4]),
                    fg,
                    cell_bg,
                );
            }
        }

        // Draw Entity Markers on Map
        let to_map_coord = |(wx, wy): (f32, f32)| -> Option<(usize, usize)> {
            let u = (wx / self.world_size.0.max(1.0) - left) / span;
            let v = (wy / self.world_size.1.max(1.0) - top) / span;
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                return None;
            }
            Some((
                map_ox + (u * map_w as f32) as usize,
                map_oy + (v * map_h as f32) as usize,
            ))
        };
        let surveyed = |(x, y): (f32, f32)| {
            self.map_grid.is_explored(
                ((x / self.world_size.0.max(1.0)) * self.map_grid.width as f32) as usize,
                ((y / self.world_size.1.max(1.0)) * self.map_grid.height as f32) as usize,
            )
        };

        // Gate / Fog Wall marker
        if (self.gate_pos.0 > 0.0 || self.gate_pos.1 > 0.0)
            && (is_colosseum || surveyed(self.gate_pos))
            && let Some((gx, gy)) = to_map_coord(self.gate_pos)
        {
            let gate_symbol = if is_colosseum { "⛩" } else { "↑" };
            ui.print_bold(gx, gy, gate_symbol, Palette::GOLD_TRIM, bg);
        }

        // Bonfire marker
        if (self.bonfire_pos.0 > 0.0 || self.bonfire_pos.1 > 0.0)
            && let Some((bx, by)) = to_map_coord(self.bonfire_pos)
        {
            ui.print_bold(bx, by, "🔥", Palette::BONFIRE_YELLOW, bg);
        }

        // NPCs
        for &(abbr, pos, col) in &self.npc_positions {
            if !is_colosseum && !surveyed(pos) {
                continue;
            }
            if let Some((nx, ny)) = to_map_coord(pos) {
                ui.print_bold(nx, ny, abbr, col, bg);
            }
        }

        let discovered: Vec<_> = self
            .landmarks
            .iter()
            .filter(|landmark| surveyed(landmark.position))
            .collect();
        for (i, landmark) in discovered.iter().enumerate() {
            if let Some((x, y)) = to_map_coord(landmark.position) {
                ui.print_bold(x, y, &(i + 1).to_string(), Palette::MAGE_CYAN, bg);
            }
        }

        // Player marker with directional arrow
        let arrow = match (self.player_angle.to_degrees() + 360.0) % 360.0 {
            d if (337.5..=360.0).contains(&d) || (0.0..22.5).contains(&d) => "▶",
            d if (22.5..67.5).contains(&d) => "◢",
            d if (67.5..112.5).contains(&d) => "▼",
            d if (112.5..157.5).contains(&d) => "◣",
            d if (157.5..202.5).contains(&d) => "◀",
            d if (202.5..247.5).contains(&d) => "◤",
            d if (247.5..292.5).contains(&d) => "▲",
            _ => "◥",
        };
        if let Some((px_coord, py_coord)) = to_map_coord(self.player_pos) {
            ui.print_bold(px_coord, py_coord, arrow, Color::rgb(255, 235, 120), bg);
        }

        // Divider
        let legend_x = map_ox + map_w + 2;
        for r in (py + 1)..(py + ph - 1) {
            ui.print(legend_x - 1, r, "│", Color::rgb(45, 50, 65), bg);
        }

        // Exploration Percentage
        let explored_cells = self.map_grid.explored.iter().filter(|&&e| e).count();
        let total_cells = self.map_grid.explored.len().max(1);
        let explore_pct = (explored_cells * 100) / total_cells;

        // Right side: Map Legend & Telemetry
        ui.print_bold(legend_x + 1, py + 2, "EXPLORATION", Palette::TEXT_GOLD, bg);

        // Progress bar
        ui.print(
            legend_x + 1,
            py + 4,
            &format!("{explore_pct}% surveyed · {}×", self.zoom),
            Palette::TEXT_MUTED,
            bg,
        );
        meter(
            ui,
            Rect::from_dims(legend_x as i32 + 1, py as i32 + 5, 19, 1),
            explore_pct as f32 / 100.0,
            0.0,
            Palette::MAGE_CYAN,
        );

        ui.print(legend_x + 1, py + 7, "MARKERS", Palette::TEXT_BRIGHT, bg);
        ui.print(
            legend_x + 1,
            py + 9,
            "▶ / ▲ Player Pos",
            Color::rgb(255, 235, 120),
            bg,
        );
        ui.print(
            legend_x + 1,
            py + 11,
            "🔥    Ashen Bonfire",
            Palette::BONFIRE_YELLOW,
            bg,
        );
        if is_colosseum {
            ui.print(
                legend_x + 1,
                py + 13,
                "⛩    Gate of Trials",
                Palette::GOLD_TRIM,
                bg,
            );
            ui.print(
                legend_x + 1,
                py + 15,
                "F    Firekeeper",
                Palette::BONFIRE_ORANGE,
                bg,
            );
            ui.print(
                legend_x + 1,
                py + 17,
                "B    Blacksmith",
                Palette::BONFIRE_RED,
                bg,
            );
            ui.print(
                legend_x + 1,
                py + 19,
                "A    Adventurer",
                Palette::MAGE_CYAN,
                bg,
            );
            ui.print(
                legend_x + 1,
                py + 21,
                "W    Shady Witch",
                Color::rgb(190, 80, 245),
                bg,
            );
        } else {
            ui.print(
                legend_x + 1,
                py + 13,
                "↑ ↓  Fog Passages",
                Palette::GOLD_TRIM,
                bg,
            );
            ui.print(
                legend_x + 1,
                py + 15,
                "·    Surveyed Terrain",
                Color::rgb(115, 130, 148),
                bg,
            );
            if !discovered.is_empty() {
                ui.print_bold(legend_x + 1, py + 18, "LANDMARKS", Palette::TEXT_BRIGHT, bg);
            }
            for (i, landmark) in discovered.iter().take(ph.saturating_sub(26)).enumerate() {
                let label = format!("{}  {}", i + 1, landmark.name);
                ui.print(
                    legend_x + 1,
                    py + 20 + i,
                    &truncate_ellipsis(&label, legend_w - 5),
                    Palette::MAGE_CYAN,
                    bg,
                );
            }
        }

        ui.print(
            legend_x + 1,
            py + ph.saturating_sub(6),
            &format!("World: {:.0}x{:.0}", self.world_size.0, self.world_size.1),
            Palette::TEXT_MUTED,
            bg,
        );
        ui.print(
            legend_x + 1,
            py + ph.saturating_sub(4),
            &format!(
                "Coord: ({:.0}, {:.0})",
                self.player_pos.0, self.player_pos.1
            ),
            Palette::TEXT_GOLD,
            bg,
        );

        ui.print_centered(
            py + ph - 1,
            if self.chart.is_some() {
                "[Wheel] Zoom   [Arrows] Pan   [Tab] World routes   [Esc] Close"
            } else {
                "[Wheel] Zoom   [Arrows] Pan   [Esc] Close"
            },
            Palette::TEXT_MUTED,
            bg,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_chart_hides_unvisited_regions_and_undiscovered_shortcuts() {
        let graph = WorldGraph::default();
        let mut state = WorldState::default();
        state.discover("desecrated_chapel");
        state.unlock("vesper_compact");
        let mut corruption = CorruptionState::default();
        corruption.gain(60.0);
        let read = |chart: WorldChart| {
            let mut ui = UiCanvas::new(120, 40);
            chart.render(&mut ui, Rect::new(3, 2, 114, 36));
            ui.cells
                .chunks_exact(ui.cols)
                .map(|row| {
                    row.iter()
                        .map(|cell| cell.map_or(' ', |c| c.ch))
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let chart = || WorldChart::new(&graph, &state, corruption, "gloomwood_deep");
        let before = read(chart());
        assert!(!before.contains("Dread Keep"));
        assert!(!before.contains(" · shortcut"));
        let after = read(chart().with_hidden_route(true));
        assert!(after.contains("Gloomwood Deep → Desecrated Chapel · shortcut"));
    }
}
