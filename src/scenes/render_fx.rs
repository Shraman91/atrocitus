//! Shared 2x2 quadrant lighting and post-processing pipeline reused by
//! `LobbyScene` and `ForestScene` exploration views.

use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::lighting::{LightingEngine, PointLight, ShadowCaster};
use crate::engine::postprocess::PostProcessor;

pub struct ExplorationFxParams<'a> {
    pub ambient: Color,
    pub bonfire_light: Option<PointLight>,
    pub lights: &'a [PointLight],
    pub shadow_casters: &'a [ShadowCaster],
    pub glows: &'a [(usize, Color)],
    pub cam_x: i32,
    pub cam_y: i32,
    pub time: f32,
    pub drifting_fog: bool,
    pub traversal_whiteout_alpha: u8,
    pub vignette_strength: f32,
}

/// Promotes the unlit logical framebuffer into the `2W×2H` detail buffer using
/// edge-directed Scale2x bevels, then runs soft directional shadows, ACES filmic
/// lighting, emissive bloom, optional fog/fade, static 4×4 Bayer dither, and vignette.
pub fn apply_exploration_2x_fx(fb: &mut Framebuffer, params: ExplorationFxParams<'_>) {
    let lighting = LightingEngine {
        ambient: params.ambient,
    };
    {
        let (detail, mut detail_glows) = fb.upscale_edge_directed_to_detail(params.glows);
        let lights_2x: Vec<_> = params
            .lights
            .iter()
            .map(|l| PointLight {
                x: l.x * 2.0,
                y: l.y * 2.0,
                radius: l.radius * 2.0,
                ..*l
            })
            .collect();
        let casters_2x: Vec<_> = params
            .shadow_casters
            .iter()
            .map(|c| ShadowCaster {
                x: c.x * 2.0,
                y: c.y * 2.0,
                width: c.width * 2.0,
                height: c.height * 2.0,
            })
            .collect();

        if let Some(mut b_light) = params.bonfire_light {
            b_light.x *= 2.0;
            b_light.y *= 2.0;
            b_light.radius *= 2.0;
            lighting.render_shadows(detail, &b_light, &casters_2x, params.cam_x * 2, params.cam_y * 2);
        }
        detail_glows.retain(|(index, col)| detail.pixels[*index] == *col);
        lighting.apply_lighting(detail, &lights_2x, params.cam_x * 2, params.cam_y * 2, params.time);
        for (index, col) in detail_glows {
            detail.pixels[index] = col;
        }
        PostProcessor::apply_emissive_bloom(detail, 185, 0.44, 3);
        if params.drifting_fog {
            PostProcessor::apply_drifting_fog(detail, params.time);
        }
        if params.traversal_whiteout_alpha > 0 {
            detail.draw_rect(
                0,
                0,
                detail.width as i32,
                detail.height as i32,
                Color::rgba(215, 230, 255, params.traversal_whiteout_alpha),
                true,
            );
        }
        PostProcessor::apply_film_grain(detail, 0);
        PostProcessor::apply_vignette(detail, params.vignette_strength);
    }
    fb.resolve_detail();
}
