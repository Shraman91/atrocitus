use atrocitus::game::enemy::EnemyKind;
use atrocitus::game::inventory::{GroundItemConfig, ItemRarity};
use atrocitus::game::world::authoring::{
    AreaRect, PaintedTile, RoomCamera, RoomFog, RoomGeometry, RoomMaterial, TILE_SIZE,
};
use atrocitus::game::world::{
    BonfireConfig, EnemySpawnConfig, FogWallConfig, ForestPartConfig, ForestPartId, PropConfig,
    PropType, TorchConfig,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Terrain,
    Collision,
    Prop,
    Geometry,
    Enemy,
    Light,
    Loot,
    Checkpoint,
    Gateway,
    Arena,
    Camera,
    Spawn,
    Fog,
}

impl Tool {
    pub const ALL: [Self; 14] = [
        Self::Select,
        Self::Terrain,
        Self::Collision,
        Self::Prop,
        Self::Geometry,
        Self::Enemy,
        Self::Light,
        Self::Loot,
        Self::Checkpoint,
        Self::Gateway,
        Self::Arena,
        Self::Camera,
        Self::Spawn,
        Self::Fog,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Terrain => "Terrain",
            Self::Collision => "Collision",
            Self::Prop => "Prop",
            Self::Geometry => "Geometry",
            Self::Enemy => "Enemy spawn",
            Self::Light => "Point light",
            Self::Loot => "Loot",
            Self::Checkpoint => "Checkpoint",
            Self::Gateway => "Gateway",
            Self::Arena => "Boss arena",
            Self::Camera => "Camera",
            Self::Spawn => "Player spawn",
            Self::Fog => "Fog",
        }
    }
}

pub const PROPS: [PropType; 29] = [
    PropType::ChapelAltar,
    PropType::ChapelPew,
    PropType::GraveStone,
    PropType::RottingCorpse,
    PropType::ChapelArch,
    PropType::AutumnTree,
    PropType::FallenLog,
    PropType::BrokenCart,
    PropType::WoodenFence,
    PropType::GnarledTree,
    PropType::GlowingMushrooms,
    PropType::RootBriar,
    PropType::RottenStump,
    PropType::CastlePillar,
    PropType::GargoyleStatue,
    PropType::CastleBrazier,
    PropType::CastleBanner,
    PropType::FogWallGate,
    PropType::WallTorch,
    PropType::BonePile,
    PropType::ColosseumArch,
    PropType::BrokenColumn,
    PropType::GateOfTrials,
    PropType::WeaponRack,
    PropType::TrainingDummy,
    PropType::SpectatorStand,
    PropType::TatteredBanner,
    PropType::HeadlessGladiator,
    PropType::HangingCage,
];

pub const ENEMIES: [EnemyKind; 4] = [
    EnemyKind::Skeleton,
    EnemyKind::Sludge,
    EnemyKind::Fly,
    EnemyKind::Worm,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection(pub Tool, pub usize);

#[derive(Clone, Serialize, Deserialize)]
pub enum Record {
    Terrain(PaintedTile),
    Collision(AreaRect),
    Prop(PropConfig),
    Geometry(RoomGeometry),
    Enemy(EnemySpawnConfig),
    Light(TorchConfig),
    Loot(GroundItemConfig),
    Checkpoint(BonfireConfig),
    Gateway(FogWallConfig),
    Arena { center: (f32, f32), radius: f32 },
    Camera(RoomCamera),
    Spawn((f32, f32)),
    Fog(RoomFog),
}

impl Selection {
    pub fn read(self, part: &ForestPartConfig) -> Option<Record> {
        let Self(kind, i) = self;
        use Tool::*;
        match kind {
            Select => None,
            Terrain => part.details.tiles.get(i).copied().map(Record::Terrain),
            Collision => part
                .details
                .collision
                .get(i)
                .copied()
                .map(Record::Collision),
            Prop => part.props.get(i).cloned().map(Record::Prop),
            Geometry => part.details.geometry.get(i).copied().map(Record::Geometry),
            Enemy => part.enemy_spawns.get(i).cloned().map(Record::Enemy),
            Light => part.torches.get(i).cloned().map(Record::Light),
            Loot => part.ground_items.get(i).cloned().map(Record::Loot),
            Checkpoint => part.bonfire.clone().map(Record::Checkpoint),
            Gateway => (if i == 0 {
                &part.fog_wall
            } else {
                &part.return_fog_wall
            })
            .clone()
            .map(Record::Gateway),
            Arena => part.stage_center.map(|center| Record::Arena {
                center,
                radius: part.stage_radius.unwrap_or(92.0),
            }),
            Camera => part.details.camera.map(Record::Camera),
            Spawn => Some(Record::Spawn(part.player_spawn)),
            Fog => part.details.fog.map(Record::Fog),
        }
    }

    pub fn write(self, part: &mut ForestPartConfig, record: Record) -> Result<(), String> {
        let Self(kind, i) = self;
        match (kind, record) {
            (Tool::Terrain, Record::Terrain(value)) => update(&mut part.details.tiles, i, value)?,
            (Tool::Collision, Record::Collision(value)) => {
                update(&mut part.details.collision, i, value)?
            }
            (Tool::Prop, Record::Prop(value)) => update(&mut part.props, i, value)?,
            (Tool::Geometry, Record::Geometry(value)) => {
                update(&mut part.details.geometry, i, value)?
            }
            (Tool::Enemy, Record::Enemy(value)) => update(&mut part.enemy_spawns, i, value)?,
            (Tool::Light, Record::Light(value)) => update(&mut part.torches, i, value)?,
            (Tool::Loot, Record::Loot(value)) => update(&mut part.ground_items, i, value)?,
            (Tool::Checkpoint, Record::Checkpoint(value)) => part.bonfire = Some(value),
            (Tool::Gateway, Record::Gateway(value)) => {
                if i == 0 {
                    part.fog_wall = Some(value);
                } else {
                    part.return_fog_wall = Some(value);
                }
            }
            (Tool::Arena, Record::Arena { center, radius }) => {
                if part.id != ForestPartId::CastleKeep {
                    return Err("The Greatwood arena belongs to Dread Keep".into());
                }
                part.stage_center = Some(center);
                part.stage_radius = Some(radius);
            }
            (Tool::Camera, Record::Camera(value)) => part.details.camera = Some(value),
            (Tool::Spawn, Record::Spawn(value)) => part.player_spawn = value,
            (Tool::Fog, Record::Fog(value)) => part.details.fog = Some(value),
            _ => return Err("The record type must match the selected object".into()),
        }
        Ok(())
    }

    pub fn remove(self, part: &mut ForestPartConfig) -> Result<(), String> {
        let Self(kind, i) = self;
        match kind {
            Tool::Select | Tool::Spawn => return Err("Choose a removable object".into()),
            Tool::Terrain => remove(&mut part.details.tiles, i)?,
            Tool::Collision => remove(&mut part.details.collision, i)?,
            Tool::Geometry => remove(&mut part.details.geometry, i)?,
            Tool::Prop => remove(&mut part.props, i)?,
            Tool::Enemy => remove(&mut part.enemy_spawns, i)?,
            Tool::Light => remove(&mut part.torches, i)?,
            Tool::Loot => remove(&mut part.ground_items, i)?,
            Tool::Checkpoint => part.bonfire = None,
            Tool::Gateway => {
                if i == 0 {
                    part.fog_wall = None;
                } else {
                    part.return_fog_wall = None;
                }
            }
            Tool::Arena => {
                part.stage_center = None;
                part.stage_radius = None;
            }
            Tool::Camera => part.details.camera = None,
            Tool::Fog => part.details.fog = None,
        }
        Ok(())
    }

    pub fn point(self, part: &ForestPartConfig) -> Option<(f32, f32)> {
        let rect_center = |rect: AreaRect| (rect.x + rect.width * 0.5, rect.y + rect.depth * 0.5);
        Some(match self.read(part)? {
            Record::Terrain(v) => (
                (v.column * TILE_SIZE + TILE_SIZE / 2) as f32,
                (v.row * TILE_SIZE + TILE_SIZE / 2) as f32,
            ),
            Record::Collision(v) => rect_center(v),
            Record::Geometry(v) => rect_center(v.footprint),
            Record::Prop(v) => (v.x as f32 + 8.0, v.y as f32 + 18.0),
            Record::Enemy(v) => (v.x, v.y),
            Record::Light(v) => (v.x, v.y),
            Record::Loot(v) => (v.x, v.y),
            Record::Checkpoint(v) => (v.x, v.y),
            Record::Gateway(v) => (v.x, v.y),
            Record::Arena { center, .. } | Record::Spawn(center) => center,
            Record::Camera(v) => v.focus,
            Record::Fog(_) => return None,
        })
    }
}

fn update<T>(values: &mut Vec<T>, index: usize, value: T) -> Result<(), String> {
    if let Some(current) = values.get_mut(index) {
        *current = value;
    } else if index == values.len() {
        values.push(value);
    } else {
        return Err("Object no longer exists".into());
    }
    Ok(())
}

fn remove<T>(values: &mut Vec<T>, index: usize) -> Result<(), String> {
    if index >= values.len() {
        return Err("Object no longer exists".into());
    }
    values.remove(index);
    Ok(())
}

pub fn objects(part: &ForestPartConfig) -> impl Iterator<Item = Selection> + '_ {
    [
        (Tool::Terrain, part.details.tiles.len()),
        (Tool::Collision, part.details.collision.len()),
        (Tool::Prop, part.props.len()),
        (Tool::Geometry, part.details.geometry.len()),
        (Tool::Enemy, part.enemy_spawns.len()),
        (Tool::Light, part.torches.len()),
        (Tool::Loot, part.ground_items.len()),
        (Tool::Checkpoint, usize::from(part.bonfire.is_some())),
        (Tool::Gateway, 2),
        (Tool::Arena, usize::from(part.stage_center.is_some())),
        (Tool::Camera, usize::from(part.details.camera.is_some())),
        (Tool::Spawn, 1),
    ]
    .into_iter()
    .flat_map(|(tool, n)| (0..n).map(move |i| Selection(tool, i)))
}

#[derive(Clone, Copy)]
pub struct Brush {
    pub material: RoomMaterial,
    pub prop: PropType,
    pub enemy: EnemyKind,
    pub return_gateway: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            material: RoomMaterial::Limestone,
            prop: PROPS[0],
            enemy: ENEMIES[0],
            return_gateway: false,
        }
    }
}

pub fn paint(
    part: &mut ForestPartConfig,
    cells: &[(usize, usize)],
    brush: Brush,
) -> Option<Selection> {
    let mut selected = None;
    for &(column, row) in cells {
        let tile = PaintedTile {
            column,
            row,
            material: brush.material,
        };
        let tiles = &mut part.details.tiles;
        let index = tiles
            .iter()
            .position(|t| (t.column, t.row) == (column, row));
        let index = match index {
            Some(index) => {
                tiles[index] = tile;
                index
            }
            None => {
                tiles.push(tile);
                tiles.len() - 1
            }
        };
        selected = Some(Selection(Tool::Terrain, index));
    }
    selected
}

pub fn rectangle(part: &ForestPartConfig, start: (f32, f32), end: (f32, f32)) -> AreaRect {
    let x = start.0.min(end.0);
    let y = start.1.min(end.1);
    AreaRect {
        x,
        y,
        width: (start.0 - end.0).abs().max(8.0).min(part.width as f32 - x),
        depth: (start.1 - end.1).abs().max(8.0).min(part.height as f32 - y),
    }
}

pub fn place(
    part: &mut ForestPartConfig,
    tool: Tool,
    position: (f32, f32),
    footprint: AreaRect,
    brush: Brush,
    target: Option<(ForestPartId, (f32, f32))>,
    camera: RoomCamera,
) -> Result<Selection, String> {
    let (x, y) = position;
    use Tool::*;
    let (index, record) = match tool {
        Select | Terrain => return Err("Choose a placement tool".into()),
        Collision => (part.details.collision.len(), Record::Collision(footprint)),
        Geometry => (
            part.details.geometry.len(),
            Record::Geometry(RoomGeometry {
                footprint,
                height: 24.0,
                material: brush.material,
            }),
        ),
        Prop => (
            part.props.len(),
            Record::Prop(PropConfig {
                x: x.round() as i32 - 8,
                y: y.round() as i32 - 18,
                prop_type: brush.prop,
            }),
        ),
        Enemy => (
            part.enemy_spawns.len(),
            Record::Enemy(EnemySpawnConfig {
                kind: brush.enemy,
                x,
                y,
            }),
        ),
        Light => (
            part.torches.len(),
            Record::Light(TorchConfig {
                x,
                y,
                radius: 55.0,
                intensity: 0.85,
                color: (238, 176, 112),
                flicker: 0.05,
            }),
        ),
        Loot => (
            part.ground_items.len(),
            Record::Loot(GroundItemConfig {
                x,
                y,
                count: 1,
                name: "New loot".into(),
                category: "Material".into(),
                rarity: ItemRarity::Common,
                description: String::new(),
            }),
        ),
        Checkpoint => (
            0,
            Record::Checkpoint(BonfireConfig {
                x,
                y,
                name: "Bonfire".into(),
            }),
        ),
        Gateway => {
            let index = usize::from(brush.return_gateway);
            let gate = if let Some(Record::Gateway(mut gate)) = Selection(Gateway, index).read(part)
            {
                (gate.x, gate.y) = position;
                gate
            } else {
                let (target_part, target_spawn) =
                    target.ok_or("Add a second room before placing a gateway")?;
                FogWallConfig {
                    x,
                    y,
                    width: 26.0,
                    target_part,
                    target_spawn,
                    prompt: "Traverse".into(),
                }
            };
            (index, Record::Gateway(gate))
        }
        Arena => (
            0,
            Record::Arena {
                center: position,
                radius: part.stage_radius.unwrap_or(92.0),
            },
        ),
        Camera => (
            0,
            Record::Camera(RoomCamera {
                focus: position,
                ..camera
            }),
        ),
        Spawn => (0, Record::Spawn(position)),
        Fog => (
            0,
            Record::Fog(part.details.fog.unwrap_or(RoomFog {
                color: (91, 116, 143),
                density: 0.42,
            })),
        ),
    };
    let selection = Selection(tool, index);
    selection.write(part, record)?;
    Ok(selection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditorSession;
    use atrocitus::game::world::{Collider, ForestAreaConfig, World};
    use std::path::Path;

    #[test]
    fn authored_tiles_geometry_and_collision_round_trip_with_one_undo() {
        let room = ForestPartId::Chapel;
        let mut editor = EditorSession::from_area(ForestAreaConfig::fallback_default(), None);
        let original = World::build_forest_part(editor.area.get_part(room).unwrap());
        let position = (320.0, 324.0);
        let brush = Brush {
            material: RoomMaterial::Bronze,
            ..Brush::default()
        };
        let camera = RoomCamera {
            focus: position,
            yaw: 0.5,
            zoom: 0.8,
        };
        let footprint = AreaRect {
            x: position.0,
            y: position.1,
            width: 20.0,
            depth: 15.0,
        };
        editor
            .edit_part(room, |part| {
                paint(part, &[(20, 20), (21, 20), (20, 20)], brush);
                for tool in [
                    Tool::Geometry,
                    Tool::Collision,
                    Tool::Light,
                    Tool::Enemy,
                    Tool::Loot,
                    Tool::Camera,
                    Tool::Fog,
                ] {
                    place(part, tool, position, footprint, brush, None, camera)?;
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(editor.undo_len(), 1);
        let part = editor.area.get_part(room).unwrap();
        assert_eq!(part.details.tiles.len(), 2);
        assert_eq!(part.details.geometry[0].material, RoomMaterial::Bronze);
        let edited = World::build_forest_part(part);
        let pixel = 324 * original.width + 323;
        assert_ne!(edited.ground_pixels[pixel], original.ground_pixels[pixel]);
        assert!(edited.check_collision(&Collider::new(324.0, 330.0, 1.0, 1.0)));
        let out =
            std::env::temp_dir().join(format!("atrocitus-authoring-{}.ron", std::process::id()));
        let _ = std::fs::remove_file(&out);
        editor.export_new(&out).unwrap();
        assert!(editor.export_new(&out).is_err());
        let reloaded = EditorSession::open(&out).unwrap();
        reloaded.validate().unwrap();
        let restored = reloaded.area.get_part(room).unwrap();
        assert_eq!(restored.details.geometry.len(), 1);
        assert_eq!(restored.details.camera.unwrap().focus, position);
        assert_eq!(restored.ground_items.last().unwrap().name, "New loot");
        assert!(editor.undo() && editor.area.get_part(room).unwrap().details.is_empty());
        assert!(editor.redo() && !editor.area.get_part(room).unwrap().details.is_empty());
        assert!(editor.export_new(Path::new("save.ron")).is_err());
        assert!(
            editor
                .export_to(Path::new("forest-checkpoint.ron"), true)
                .is_err()
        );
        assert!(editor.export_new(Path::new("settings.ron")).is_err());
        let _ = std::fs::remove_file(out);
    }

    #[test]
    fn invalid_edits_keep_the_document_and_history() {
        let room = ForestPartId::Chapel;
        let mut editor = EditorSession::from_area(ForestAreaConfig::fallback_default(), None);
        let before = ron::to_string(&editor.area).unwrap();
        let result = editor.edit_part(room, |part| {
            part.details.tiles.push(PaintedTile {
                column: usize::MAX,
                row: 3,
                material: RoomMaterial::Cloth,
            });
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(editor.undo_len(), 0);
        assert_eq!(before, ron::to_string(&editor.area).unwrap());
    }
}
