use crate::engine::Color;
use crate::engine::world_mesh::{Material, WorldMesh};
use crate::game::world::{PropType, World};

const WHITE: Color = Color::WHITE;
const SHADED_STONE: Color = Color::rgb(197, 188, 183);
const PALE_STONE: Color = Color::rgb(234, 225, 218);
const WORN_OAK: Color = Color::rgb(210, 194, 182);

pub(super) fn has_mesh(prop: PropType) -> bool {
    matches!(
        prop,
        PropType::ChapelArch
            | PropType::ChapelPew
            | PropType::ChapelAltar
            | PropType::BrokenColumn
            | PropType::FallenArchRubble
            | PropType::GraveStone
    )
}

pub(super) fn build(world: &World) -> WorldMesh {
    let mut mesh = WorldMesh::chunked_floor(world.width, world.height);
    for prop in &world.props {
        let x = prop.x as f32;
        let z = prop.base_y as f32;
        let sculpt = match prop.sprite_index {
            PropType::ChapelArch => arch,
            PropType::ChapelPew => pew,
            PropType::ChapelAltar => altar,
            PropType::BrokenColumn => column,
            PropType::FallenArchRubble => rubble,
            PropType::GraveStone => grave,
            _ => continue,
        };
        mesh.piece(true, |mesh| sculpt(mesh, x, z));
    }
    wet_flagstones(&mut mesh, world.width as f32, world.height as f32);
    retaining_walls(&mut mesh, world.width, world.height);
    mesh
}

fn wet_flagstones(mesh: &mut WorldMesh, width: f32, height: f32) {
    let outline = [
        [-1.0, -0.2],
        [-0.61, -0.78],
        [0.17, -0.95],
        [0.71, -0.63],
        [1.0, 0.18],
        [0.58, 0.72],
        [-0.19, 0.87],
        [-0.77, 0.63],
    ];
    for (x, z, rx, rz) in [
        (0.36, 0.44, 12., 6.),
        (0.54, 0.52, 15., 7.),
        (0.49, 0.71, 9., 5.),
    ] {
        let center = [width * x, 0.14, height * z];
        let edge = |i: usize| {
            let [x, z] = outline[i];
            [center[0] + x * rx, center[1], center[2] + z * rz]
        };
        let uv = |i: usize| outline[i].map(|axis| axis * 0.5 + 0.5);
        mesh.piece(false, |mesh| {
            for i in 0..outline.len() {
                let j = (i + 1) % outline.len();
                let a = edge(j);
                let b = edge(i);
                mesh.face(
                    [
                        center,
                        a,
                        b,
                        [
                            (b[0] + center[0]) * 0.5,
                            center[1],
                            (b[2] + center[2]) * 0.5,
                        ],
                    ],
                    [
                        [0.5, 0.5],
                        uv(j),
                        uv(i),
                        uv(i).map(|axis| (axis + 0.5) * 0.5),
                    ],
                    Material::Water,
                    WHITE,
                );
            }
        });
    }
}

fn retaining_walls(mesh: &mut WorldMesh, width: usize, height: usize) {
    let wall = Material::Limestone;
    for (length, cross, along_x) in [
        (width, 6.0, true),
        (width, height as f32 - 6.0, true),
        (height, 6.0, false),
        (height, width as f32 - 6.0, false),
    ] {
        // All stones sit inside the Chapel's existing impassable rim.
        for (index, along) in (12..length.saturating_sub(12)).step_by(28).enumerate() {
            let start = along as f32;
            let end = (along + 28).min(length - 12) as f32;
            let point = |axis, elevation, cross_offset| {
                if along_x {
                    [axis, elevation, cross + cross_offset]
                } else {
                    [cross + cross_offset, elevation, axis]
                }
            };
            mesh.piece(true, |mesh| {
                mesh.prism(
                    point(start, 0., -3.),
                    point(end, 5.5, 3.),
                    wall,
                    SHADED_STONE,
                );
                if index % 7 != 2 && end - start >= 5.0 {
                    let top = 10.0 + (index % 3) as f32 * 1.8;
                    mesh.prism(
                        point(start + 0.4, 5.5, -2.65),
                        point(end - 0.5, top, 2.65),
                        wall,
                        WHITE,
                    );
                    mesh.prism(
                        point(start + 1.2, top, -2.8),
                        point((start + 8.5).min(end - 0.5), top + 1.6, 2.85),
                        wall,
                        PALE_STONE,
                    );
                }
            });
        }
    }
}

fn arch(mesh: &mut WorldMesh, left: f32, z: f32) {
    use Material::{Limestone, Moss};
    let center = left + 16.0;
    for x in [center - 9.0, center + 9.0] {
        mesh.prism(
            [x - 3.8, 0., z - 4.6],
            [x + 3.8, 2.1, z + 4.6],
            Limestone,
            SHADED_STONE,
        );
        mesh.prism(
            [x - 2.6, 2.1, z - 3.4],
            [x + 2.6, 20., z + 3.4],
            Limestone,
            WHITE,
        );
        mesh.prism(
            [x - 3.5, 18.1, z - 4.1],
            [x + 3.5, 20., z + 4.1],
            Limestone,
            PALE_STONE,
        );
        mesh.prism(
            [x - 2.6, 2.1, z + 1.2],
            [x + 2.6, 2.25, z + 3.4],
            Moss,
            WHITE,
        );
    }

    // Extruded, pointed voussoirs. Separate bands preserve the arch aperture and
    // expose its underside as the camera passes the façade.
    let outer = [
        (-12., 19.),
        (-11., 28.),
        (-8., 35.),
        (-3., 41.),
        (0., 44.),
        (3., 41.),
        (8., 35.),
        (11., 28.),
        (12., 19.),
    ];
    let inner = [
        (-6.4, 19.),
        (-6., 27.),
        (-4., 32.),
        (-1.6, 36.),
        (0., 37.6),
        (1.6, 36.),
        (4., 32.),
        (6., 27.),
        (6.4, 19.),
    ];
    let point = |(x, y): (f32, f32), depth| [center + x, y, z + depth];
    if ((left as i32 + z as i32) / 10).rem_euclid(3) != 1 {
        let pane = |x, y| point((x, y), 1.7);
        for (shape, tint) in [
            (
                [
                    pane(-4.9, 26.),
                    pane(-1.8, 29.5),
                    pane(-3.9, 33.),
                    pane(-4.9, 26.),
                ],
                Color::rgb(174, 138, 201),
            ),
            (
                [
                    pane(3.5, 29.),
                    pane(6.0, 25.),
                    pane(4.4, 32.),
                    pane(3.5, 29.),
                ],
                Color::rgb(123, 177, 200),
            ),
            (
                [
                    pane(-2.1, 34.),
                    pane(1.4, 35.),
                    pane(0., 37.4),
                    pane(-2.1, 34.),
                ],
                Color::rgb(202, 159, 142),
            ),
        ] {
            mesh.surface(shape, Material::Glass, tint);
        }
    }
    for i in 0..outer.len() - 1 {
        let (a, b, c, d) = (outer[i], outer[i + 1], inner[i + 1], inner[i]);
        let back = -3.4;
        let front = 3.4;
        let tint = if i % 3 == 1 { SHADED_STONE } else { PALE_STONE };
        mesh.surface(
            [
                point(d, front),
                point(c, front),
                point(b, front),
                point(a, front),
            ],
            Limestone,
            tint,
        );
        mesh.surface(
            [
                point(a, back),
                point(b, back),
                point(c, back),
                point(d, back),
            ],
            Limestone,
            tint,
        );
        mesh.surface(
            [
                point(a, front),
                point(b, front),
                point(b, back),
                point(a, back),
            ],
            Limestone,
            tint,
        );
        mesh.surface(
            [
                point(d, back),
                point(c, back),
                point(c, front),
                point(d, front),
            ],
            Limestone,
            SHADED_STONE,
        );
    }
    mesh.prism(
        [center - 1.35, 37.7, z + 3.35],
        [center + 1.35, 42.1, z + 3.9],
        Limestone,
        WHITE,
    );
}

fn pew(mesh: &mut WorldMesh, left: f32, z: f32) {
    use Material::{BlackOak, Bronze};
    let ends = [left + 2.4, left + 20.3];
    for x in ends {
        mesh.prism(
            [x, 0., z - 3.4],
            [x + 1.4, 6.4, z + 3.4],
            BlackOak,
            WORN_OAK,
        );
    }
    mesh.prism(
        [left + 2., 5.1, z - 2.9],
        [left + 22., 6.7, z + 3.9],
        BlackOak,
        WHITE,
    );
    mesh.prism(
        [left + 2., 5.8, z - 3.2],
        [left + 22., 13.2, z - 1.75],
        BlackOak,
        WORN_OAK,
    );
    mesh.prism(
        [left + 2., 12.85, z - 3.3],
        [left + 22., 13.65, z - 1.6],
        BlackOak,
        WHITE,
    );
    for x in ends {
        mesh.prism(
            [x + 0.4, 7.7, z - 1.74],
            [x + 0.95, 10.7, z - 1.58],
            Bronze,
            PALE_STONE,
        );
    }
}

fn altar(mesh: &mut WorldMesh, left: f32, z: f32) {
    use Material::{Arcane, Bronze, Cloth, Glass, Limestone, Shale};
    mesh.prism(
        [left + 3.0, 0., z - 5.],
        [left + 27., 1.1, z + 5.],
        Limestone,
        SHADED_STONE,
    );
    mesh.prism(
        [left + 3.8, 1.1, z - 4.4],
        [left + 26.2, 2.4, z + 3.8],
        Limestone,
        PALE_STONE,
    );
    mesh.prism(
        [left + 4.6, 2.4, z - 3.5],
        [left + 25.4, 13., z + 2.8],
        Limestone,
        WHITE,
    );
    mesh.prism(
        [left + 6., 4.4, z + 2.81],
        [left + 24., 10.7, z + 3.],
        Shale,
        WHITE,
    );
    mesh.prism(
        [left + 13.0, 5.1, z + 3.01],
        [left + 17.0, 10.1, z + 3.25],
        Bronze,
        WHITE,
    );
    mesh.prism(
        [left + 3.6, 12.9, z - 4.2],
        [left + 26.4, 15., z + 4.15],
        Limestone,
        PALE_STONE,
    );
    mesh.surface(
        [
            [left + 12.2, 6.4, z + 4.18],
            [left + 17.8, 6.4, z + 4.18],
            [left + 17.8, 15.1, z + 4.18],
            [left + 12.2, 15.1, z + 4.18],
        ],
        Cloth,
        Color::rgb(192, 138, 151),
    );
    for x in [left + 7.0, left + 23.0] {
        mesh.prism(
            [x - 1.1, 15., z - 1.1],
            [x + 1.1, 15.7, z + 1.1],
            Bronze,
            WHITE,
        );
        mesh.prism(
            [x - 0.45, 15.70, z - 0.45],
            [x + 0.45, 17.8, z + 0.45],
            Arcane,
            Color::rgb(187, 207, 245),
        );
        mesh.prism(
            [x - 0.78, 15.71, z - 0.78],
            [x + 0.78, 18.1, z + 0.78],
            Glass,
            Color::rgb(138, 177, 192),
        );
    }
}

fn column(mesh: &mut WorldMesh, left: f32, z: f32) {
    use Material::Limestone;
    mesh.prism(
        [left + 2., 0., z - 3.],
        [left + 10., 2.0, z + 3.],
        Limestone,
        SHADED_STONE,
    );
    let ring = [
        [-3.1, -1.6],
        [-1.8, -2.7],
        [1.8, -2.7],
        [3.1, -1.6],
        [3.1, 1.6],
        [1.8, 2.7],
        [-1.8, 2.7],
        [-3.1, 1.6],
    ];
    let heights = [26., 24., 23., 19., 18.5, 21., 19.5, 23.];
    let p = |i: usize, h| [left + 6. + ring[i][0], h, z + ring[i][1]];
    for i in 0..ring.len() {
        let next = (i + 1) % ring.len();
        mesh.surface(
            [
                p(next, 2.),
                p(i, 2.),
                p(i, heights[i]),
                p(next, heights[next]),
            ],
            Limestone,
            WHITE,
        );
        // Triangle fan, with the edge's midpoint on its final side.
        let a = p(i, heights[i]);
        let b = p(next, heights[next]);
        mesh.surface(
            [
                [left + 6., 21., z],
                b,
                a,
                [
                    0.5 * (a[0] + left + 6.),
                    0.5 * (a[1] + 21.),
                    0.5 * (a[2] + z),
                ],
            ],
            Limestone,
            PALE_STONE,
        );
    }
}

fn grave(mesh: &mut WorldMesh, left: f32, z: f32) {
    let stone = Material::Shale;
    mesh.prism(
        [left + 2., 0., z - 3.],
        [left + 14., 1.8, z + 3.],
        stone,
        WHITE,
    );
    mesh.prism(
        [left + 3.5, 1.8, z - 1.8],
        [left + 12.5, 15.8, z + 1.8],
        stone,
        PALE_STONE,
    );
    mesh.prism(
        [left + 5.1, 15.8, z - 1.75],
        [left + 10.9, 18., z + 1.75],
        stone,
        WHITE,
    );
    mesh.prism(
        [left + 6., 10.1, z + 1.81],
        [left + 10., 10.7, z + 1.92],
        Material::Bronze,
        SHADED_STONE,
    );
}

fn rubble(mesh: &mut WorldMesh, left: f32, z: f32) {
    use Material::{Limestone, Moss};
    let pieces = [
        (2., -2.5, 6., 4.4),
        (8.6, -3.2, 5., 7.2),
        (13.8, 0.1, 4.1, 2.6),
    ];
    for (x, dz, w, h) in pieces {
        mesh.prism(
            [left + x, 0., z + dz],
            [left + x + w, h, z + dz + 3.6],
            Limestone,
            SHADED_STONE,
        );
    }
    mesh.prism(
        [left + 3.25, 4.4, z - 2.],
        [left + 6.5, 4.52, z + 0.7],
        Moss,
        WHITE,
    );
}
