use crate::engine::Color;
use crate::engine::lighting::PointLight;
use crate::engine::render_backend::QualityPreset;
use crate::engine::world_scene::{Atmosphere, Placement, Quad, Shape, WorldView};
use bytemuck::{Pod, Zeroable};

use super::native::linear;

pub(super) const MAX_LIGHTS: usize = 24;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct LightingUniforms {
    pub sun: [f32; 4],
    pub sun_color: [f32; 4],
    pub fog: [f32; 4],
    pub atmosphere: [f32; 4],
    pub shadow_rows: [[f32; 4]; 3],
}

pub(super) struct FrameLighting {
    pub uniforms: LightingUniforms,
    pub shadow_size: u32,
    pub center: [f32; 2],
    pub shadow_radius: f32,
    pub light_budget: usize,
    mote_cells: i32,
    mote_color: Color,
}

impl FrameLighting {
    pub fn new(view: &WorldView<'_>, quality: QualityPreset) -> Self {
        let [x, y, w, h] = view.camera;
        let center = view
            .arena
            .map_or([x + w * 0.5, y + h * 0.5], |arena| [arena.x, arena.y]);
        let (mut shadow_size, light_budget, mut mote_cells, detail) = match quality {
            QualityPreset::Low => (0, 8, 0, 0.0),
            QualityPreset::Medium => (384, 12, 2, 1.0),
            QualityPreset::High => (768, 18, 3, 2.0),
            QualityPreset::Ultra => (1024, MAX_LIGHTS, 4, 3.0),
        };
        let (sun, sun_color, fog, air, mote_color) = match view.atmosphere {
            Atmosphere::Neutral => {
                shadow_size = 0;
                mote_cells = 0;
                (
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0; 4],
                    [0.0; 4],
                    [0.0; 4],
                    Color::TRANSPARENT,
                )
            }
            Atmosphere::Chapel => (
                [-0.48, 0.81, -0.33, 0.73],
                [0.71, 0.83, 1.0, 0.0],
                [0.073, 0.086, 0.125, 0.42],
                [0.023, 0.11, detail, 1.0],
                Color::rgba(189, 203, 222, 74),
            ),
            Atmosphere::Keep => (
                [-0.43, 0.75, -0.50, 0.66],
                [0.84, 0.82, 1.0, 0.0],
                [0.070, 0.080, 0.144, 0.49],
                [0.031, 0.055, detail, 1.0],
                Color::rgba(234, 154, 100, 91),
            ),
            Atmosphere::Colosseum => (
                [-0.47, 0.78, -0.42, 0.66],
                [0.78, 0.86, 1.0, 0.0],
                [0.089, 0.071, 0.068, 0.27],
                [0.026, 0.07, detail, 1.0],
                Color::rgba(237, 162, 101, 78),
            ),
            Atmosphere::Autumn => (
                [-0.42, 0.83, -0.36, 0.82],
                [1.0, 0.76, 0.52, 0.0],
                [0.14, 0.084, 0.047, 0.46],
                [0.017, 0.094, detail, 1.0],
                Color::rgba(246, 161, 79, 97),
            ),
            Atmosphere::Gloomwood => (
                [-0.37, 0.86, -0.35, 0.51],
                [0.42, 0.81, 0.79, 0.0],
                [0.049, 0.108, 0.126, 0.54],
                [0.044, 0.059, detail, 1.0],
                Color::rgba(119, 210, 186, 89),
            ),
        };
        let fog = view.fog.map_or(fog, |region_fog| {
            let (r, g, b) = region_fog.color;
            let [r, g, b, _] = super::native::linear(Color::rgb(r, g, b));
            [r, g, b, region_fog.density]
        });
        let shadow_radius = (w.max(h) * 0.86 + 56.0).max(170.0);
        let shadow_rows = if shadow_size > 0 {
            shadow_projection(center, shadow_radius, shadow_size, [sun[0], sun[1], sun[2]])
        } else {
            [[0.0; 4]; 3]
        };
        Self {
            uniforms: LightingUniforms {
                sun,
                sun_color,
                fog,
                atmosphere: air,
                shadow_rows,
            },
            shadow_size,
            center,
            shadow_radius,
            light_budget,
            mote_cells,
            mote_color,
        }
    }

    pub fn motes<'a>(&'a self, view: &'a WorldView<'_>) -> impl Iterator<Item = Quad> + 'a {
        let side = self.mote_cells;
        let frame = view.time * 0.14;
        const CELL: f32 = 28.0;
        let origin = self.center.map(|coord| (coord / CELL).floor() as i32);
        let [w, h] = view.ground.size.map(|side| side as f32);
        (-side..side).flat_map(move |cz| {
            (-side..side).filter_map(move |cx| {
                let ix = origin[0] + cx;
                let iz = origin[1] + cz;
                let hash = |salt: u32| {
                    let mut value = (ix as u32).wrapping_mul(0x9e37_79b9)
                        ^ (iz as u32).wrapping_mul(0x85eb_ca6b)
                        ^ salt;
                    value = (value ^ (value >> 16)).wrapping_mul(0x7feb_352d);
                    ((value ^ (value >> 15)) & 1023) as f32 / 1024.0
                };
                let x = (ix as f32 + hash(11)) * CELL + (frame + hash(53) * 6.0).sin() * 5.0;
                let z = (iz as f32 + hash(29)) * CELL + (frame * 0.71 + hash(31) * 6.0).cos() * 6.0;
                if !(0.0..w).contains(&x) || !(0.0..h).contains(&z) {
                    return None;
                }
                let rise = (hash(71) + frame * 0.21).fract();
                let intensity = (rise * std::f32::consts::PI).sin();
                let size = 0.65 + hash(43) * 0.9;
                Some(Quad {
                    rect: [x, z, size, size],
                    shape: Shape::Mote,
                    color: Color::rgba(
                        self.mote_color.r,
                        self.mote_color.g,
                        self.mote_color.b,
                        (f32::from(self.mote_color.a) * intensity) as u8,
                    ),
                    placement: Placement::Elevated {
                        height: 3.0 + rise * 28.0,
                    },
                    bias: 0.000_08,
                    unlit: true,
                    transparent: true,
                    additive: true,
                })
            })
        })
    }
}

pub(super) fn select_lights(
    output: &mut [[[f32; 4]; 2]; MAX_LIGHTS],
    candidates: &mut Vec<(f32, usize)>,
    lights: &[PointLight],
    view: &WorldView<'_>,
    frame: &FrameLighting,
) -> usize {
    let [x, z, w, h] = view.camera;
    let reach = frame.shadow_radius + 40.0;
    candidates.clear();
    for (index, source) in lights.iter().enumerate() {
        let radius = source.radius;
        let [dx, dz] = [source.x - frame.center[0], source.y - frame.center[1]];
        let relevant = if view.arena.is_some() {
            dx.abs() <= reach + radius && dz.abs() <= reach + radius
        } else {
            source.x + radius >= x
                && source.x - radius <= x + w
                && source.y + radius >= z
                && source.y - radius <= z + h
        };
        if radius <= 0.0 || source.intensity <= 0.0 || !relevant {
            continue;
        }
        let importance = source.intensity * radius * radius / (radius * radius + dx * dx + dz * dz);
        candidates.push((importance, index));
    }
    candidates.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (&(_, index), slot) in candidates.iter().take(frame.light_budget).zip(output) {
        let light = lights[index];
        let flicker = if light.flicker_amount > 0.0 {
            (view.time * 9.0 + light.x * 0.27).sin() * light.flicker_amount
        } else {
            0.0
        };
        *slot = [
            [
                light.x,
                light.y,
                light.radius,
                (light.intensity + flicker).max(0.0),
            ],
            linear(light.color),
        ];
    }
    candidates.len().min(frame.light_budget)
}

fn shadow_projection(center: [f32; 2], radius: f32, size: u32, sun: [f32; 3]) -> [[f32; 4]; 3] {
    let normalize = |v: [f32; 3]| {
        let length = v.into_iter().map(|n| n * n).sum::<f32>().sqrt();
        v.map(|n| n / length)
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a.into_iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let sun = normalize(sun);
    let right = normalize([sun[2], 0.0, -sun[0]]);
    let up = [
        sun[1] * right[2],
        sun[2] * right[0] - sun[0] * right[2],
        -sun[1] * right[0],
    ];
    let origin = [center[0], 9.0, center[1]];
    let world_texel = 2.0 * radius / size as f32;
    let plane = |axis| {
        let snapped = (dot(axis, origin) / world_texel).round() * world_texel;
        [
            axis[0] / radius,
            axis[1] / radius,
            axis[2] / radius,
            -snapped / radius,
        ]
    };
    let depth_scale = -0.5 / (radius + 80.0);
    [
        plane(right),
        plane(up),
        [
            sun[0] * depth_scale,
            sun[1] * depth_scale,
            sun[2] * depth_scale,
            0.5 - dot(sun, origin) * depth_scale,
        ],
    ]
}
