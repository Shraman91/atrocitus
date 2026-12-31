//! Regional models attached to the existing scenery and terrain. All dimensions
//! here are presentation measurements. World collision and the nav grid own routes.
use crate::engine::Color;
use crate::engine::world_mesh::{Material, WorldMesh};
use crate::game::world::{ForestPartId, PropType, World, scenery::GLOOMWOOD_POOLS};

const SANDSTONE: Color = Color::rgb(211, 183, 153);
const MOONSTONE: Color = Color::rgb(168, 174, 198);
const TIMBER: Color = Color::rgb(184, 164, 144);

pub(super) fn forest_mesh(part: ForestPartId, world: &World) -> WorldMesh {
    let mut mesh = WorldMesh::chunked_floor(world.width, world.height);
    for prop in &world.props {
        let (x, z) = (prop.x as f32, prop.base_y as f32);
        match prop.sprite_index {
            PropType::FallenLog => mesh.piece(true, |m| {
                let centers = octagon(3.7, 3.7);
                for (i, a) in centers.iter().enumerate() {
                    let b = centers[(i + 1) % centers.len()];
                    let end = |d: [f32; 2], x: f32| [x, 3.8 + d[1], z + d[0]];
                    m.surface(
                        [
                            end(*a, x + 24.),
                            end(*a, x + 2.),
                            end(b, x + 2.),
                            end(b, x + 24.),
                        ],
                        Material::BlackOak,
                        TIMBER,
                    );
                    m.surface(
                        [
                            [x + 24., 3.8, z],
                            end(*a, x + 24.),
                            end(b, x + 24.),
                            end(b, x + 24.),
                        ],
                        Material::BlackOak,
                        SANDSTONE,
                    );
                }
                m.prism(
                    [x + 8., 6.1, z - 2.],
                    [x + 18., 7.7, z + 1.3],
                    Material::Moss,
                    MOONSTONE,
                );
            }),
            PropType::WoodenFence => mesh.piece(true, |m| {
                for (post, height) in [(2., 11.), (10., 8.5), (20., 12.5)] {
                    m.prism(
                        [x + post - 0.8, 0., z - 1.],
                        [x + post + 0.8, height, z + 1.],
                        Material::BlackOak,
                        TIMBER,
                    );
                }
                m.prism(
                    [x + 2., 3.5, z - 1.4],
                    [x + 20., 5.1, z - 0.4],
                    Material::BlackOak,
                    TIMBER,
                );
                m.prism(
                    [x + 10., 6.7, z - 1.4],
                    [x + 20., 8.4, z - 0.4],
                    Material::BlackOak,
                    TIMBER,
                );
            }),
            PropType::RottenStump => mesh.piece(true, |m| {
                m.prism(
                    [x + 3., 0., z - 3.],
                    [x + 15., 5., z + 3.],
                    Material::BlackOak,
                    MOONSTONE,
                );
                m.prism(
                    [x + 5., 5., z - 2.4],
                    [x + 13., 10., z + 2.3],
                    Material::BlackOak,
                    TIMBER,
                );
                m.prism(
                    [x + 7., 10., z - 1.8],
                    [x + 12., 10.6, z + 1.8],
                    Material::Moss,
                    MOONSTONE,
                );
                m.prism(
                    [x + 13., 3.0, z + 1.6],
                    [x + 15., 4.5, z + 3.2],
                    Material::Arcane,
                    Color::rgb(87, 170, 154),
                );
            }),
            _ => {}
        }
    }
    if part == ForestPartId::DeepForest {
        for (u, v, radius) in GLOOMWOOD_POOLS {
            let center = [world.width as f32 * u, world.height as f32 * v];
            wet_patch(&mut mesh, center, [radius * 0.90, radius * 0.52]);
        }
    }
    mesh
}

pub(super) fn forest_prop_is_mesh(prop: PropType) -> bool {
    matches!(
        prop,
        PropType::WoodenFence | PropType::FallenLog | PropType::RottenStump
    )
}

pub(super) fn colosseum_prop_is_mesh(prop: PropType) -> bool {
    matches!(
        prop,
        PropType::ColosseumArch | PropType::SpectatorStand | PropType::GateOfTrials
    )
}

pub(super) fn colosseum_mesh(world: &World) -> WorldMesh {
    let mut mesh = WorldMesh::chunked_floor(world.width, world.height);
    let [cx, cz] = [world.width as f32 * 0.5, world.height as f32 * 0.5];
    let [rx, rz] = [world.width as f32 * 0.44, world.height as f32 * 0.38];
    // The taller cavea sits past the existing closed northern rim. Its gap
    // frames the existing interactive gate. The southern view stays open.
    for i in 13..27 {
        let a = (i as f32) * std::f32::consts::TAU / 28.0;
        let b = (i as f32 + 0.97) * std::f32::consts::TAU / 28.0;
        if i == 20 || i == 21 {
            continue;
        }
        let rim = |phi: f32, scale: f32, h: f32| {
            [cx + rx * scale * phi.cos(), h, cz + rz * scale * phi.sin()]
        };
        mesh.piece(false, |m| {
            for tier in 0..3 {
                let r = 1.015 + tier as f32 * 0.048;
                let h = (tier + 1) as f32 * 3.0;
                m.surface(
                    [rim(a, r, 0.), rim(b, r, 0.), rim(b, r, h), rim(a, r, h)],
                    Material::Limestone,
                    SANDSTONE.scale(0.88),
                );
                m.surface(
                    [
                        rim(a, r, h),
                        rim(b, r, h),
                        rim(b, r + 0.048, h),
                        rim(a, r + 0.048, h),
                    ],
                    Material::Limestone,
                    SANDSTONE,
                );
            }
        });
    }
    for prop in &world.props {
        let (x, z) = (prop.x as f32, prop.base_y as f32);
        match prop.sprite_index {
            PropType::ColosseumArch | PropType::GateOfTrials => mesh.piece(true, |m| {
                round_arch(m, x + 16., z, prop.sprite_index == PropType::GateOfTrials);
            }),
            PropType::SpectatorStand => mesh.piece(true, |m| {
                for i in 0..3 {
                    let f = i as f32;
                    m.prism(
                        [x + 2., 0., z - 8.],
                        [x + 26., 2.8 + f * 2.8, z - f * 2.6],
                        Material::Limestone,
                        SANDSTONE.scale(0.92 + f * 0.03),
                    );
                }
            }),
            _ => {}
        }
    }
    mesh
}

fn round_arch(mesh: &mut WorldMesh, x: f32, z: f32, gate: bool) {
    let spring = if gate { 23.0 } else { 20.0 };
    for dx in [-11.0, 11.0] {
        mesh.prism(
            [x + dx - 3.5, 0., z - 3.8],
            [x + dx + 3.5, 2.5, z + 3.8],
            Material::Limestone,
            SANDSTONE,
        );
        mesh.prism(
            [x + dx - 2.6, 2.5, z - 3.0],
            [x + dx + 2.6, spring, z + 3.0],
            Material::Limestone,
            SANDSTONE,
        );
        mesh.prism(
            [x + dx - 3.0, spring - 2.5, z - 3.3],
            [x + dx + 3.0, spring, z + 3.5],
            Material::Bronze,
            SANDSTONE,
        );
    }
    for i in 0..9 {
        let a = i as f32 * std::f32::consts::PI / 9.0 + 0.015;
        let b = (i + 1) as f32 * std::f32::consts::PI / 9.0 - 0.015;
        let vertex = |phi: f32, r: f32, z| [x + r * phi.cos(), spring + r * phi.sin(), z];
        let [ia, ib, oa, ob] = [
            vertex(a, 8.1, z + 3.),
            vertex(b, 8.1, z + 3.),
            vertex(a, 13.5, z + 3.),
            vertex(b, 13.5, z + 3.),
        ];
        let rear = |mut p: [f32; 3]| {
            p[2] = z - 3.;
            p
        };
        let tone = if i == 4 {
            SANDSTONE
        } else {
            SANDSTONE.scale(0.88 + (i % 3) as f32 * 0.06)
        };
        mesh.surface([ia, oa, ob, ib], Material::Limestone, tone);
        mesh.surface([oa, rear(oa), rear(ob), ob], Material::Limestone, tone);
        mesh.surface([ib, rear(ib), rear(ia), ia], Material::Shale, tone);
        mesh.surface(
            [rear(ib), rear(ob), rear(oa), rear(ia)],
            Material::Limestone,
            tone,
        );
    }
    if gate {
        // Inset doors, behind the existing threshold and interaction anchor.
        for i in -3..=3 {
            let f = i as f32 * 2.05;
            mesh.prism(
                [x + f - 0.93, 0., z - 2.],
                [x + f + 0.93, spring + 1., z - 1.3],
                Material::BlackOak,
                MOONSTONE,
            );
        }
        mesh.prism(
            [x - 7.5, 8., z - 1.24],
            [x + 7.5, 9.4, z - 0.85],
            Material::Bronze,
            SANDSTONE,
        );
        mesh.prism(
            [x - 7.5, 16.0, z - 1.24],
            [x + 7.5, 17.4, z - 0.85],
            Material::Bronze,
            SANDSTONE,
        );
    }
}

fn octagon(rx: f32, ry: f32) -> [[f32; 2]; 8] {
    std::array::from_fn(|i| {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 8.0).sin_cos();
        [rx * c, ry * s]
    })
}

pub(super) fn wet_patch(mesh: &mut WorldMesh, [cx, cz]: [f32; 2], [rx, rz]: [f32; 2]) {
    let edge = octagon(1.0, 1.0);
    let pos = |p: [f32; 2]| [cx + p[0] * rx, 0.14, cz + p[1] * rz];
    let uv = |p: [f32; 2]| p.map(|v| v * 0.5 + 0.5);
    mesh.piece(false, |m| {
        for (i, b) in edge.iter().copied().enumerate() {
            let a = edge[(i + 1) % edge.len()];
            let center = [0.0; 2];
            m.face(
                [pos(center), pos(a), pos(b), pos(b)],
                [uv(center), uv(a), uv(b), uv(b)],
                Material::Water,
                Color::WHITE,
            );
        }
    });
}
