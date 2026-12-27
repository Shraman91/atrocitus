//! Shared 2x2 quadrant lighting and post-processing pipeline reused by
//! `LobbyScene` and `ForestScene` exploration views.

use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::lighting::{LightingEngine, LightingScratch, PointLight, ShadowCaster};
use crate::engine::postprocess::{PostProcessScratch, PostProcessor};
use crate::engine::render_backend::PostProcessConfig;

/// Reusable scratch storage for `apply_exploration_2x_fx`, avoiding per-frame allocations.
#[derive(Debug, Default)]
pub struct ExplorationFxScratch {
    pub upscale_src: Vec<Color>,
    pub upscale_is_glow: Vec<bool>,
    pub detail_glows: Vec<(usize, Color)>,
    pub lights_2x: Vec<PointLight>,
    pub casters_2x: Vec<ShadowCaster>,
    pub lighting: LightingScratch,
    pub post: PostProcessScratch,
}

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
    pub config: PostProcessConfig,
}

/// Promotes the unlit logical framebuffer into the `2W×2H` detail buffer using
/// edge-directed Scale2x bevels, then runs soft directional shadows, ACES filmic
/// lighting, emissive bloom, optional fog/fade, static 4×4 Bayer dither, and vignette.
pub fn apply_exploration_2x_fx(
    fb: &mut Framebuffer,
    params: ExplorationFxParams<'_>,
    scratch: &mut ExplorationFxScratch,
) {
    let lighting = LightingEngine {
        ambient: params.ambient,
    };
    let cfg = params.config;
    {
        let detail = fb.upscale_edge_directed_to_detail_with_scratch(
            params.glows,
            &mut scratch.upscale_src,
            &mut scratch.upscale_is_glow,
            &mut scratch.detail_glows,
        );
        scratch.lights_2x.clear();
        for l in params.lights {
            scratch.lights_2x.push(PointLight {
                x: l.x * 2.0,
                y: l.y * 2.0,
                radius: l.radius * 2.0,
                ..*l
            });
        }
        if cfg.enable_soft_shadows
            && let Some(mut b_light) = params.bonfire_light
        {
            scratch.casters_2x.clear();
            for c in params.shadow_casters {
                scratch.casters_2x.push(ShadowCaster {
                    x: c.x * 2.0,
                    y: c.y * 2.0,
                    width: c.width * 2.0,
                    height: c.height * 2.0,
                });
            }
            b_light.x *= 2.0;
            b_light.y *= 2.0;
            b_light.radius *= 2.0;
            lighting.render_shadows(
                detail,
                &b_light,
                &scratch.casters_2x,
                params.cam_x * 2,
                params.cam_y * 2,
            );
        }
        scratch
            .detail_glows
            .retain(|(index, col)| detail.pixels[*index] == *col);
        lighting.apply_lighting_cached(
            detail,
            &scratch.lights_2x,
            params.cam_x * 2,
            params.cam_y * 2,
            params.time,
            &mut scratch.lighting,
        );
        for &(index, col) in &scratch.detail_glows {
            detail.pixels[index] = col;
        }
        if cfg.enable_bloom && cfg.bloom_radius > 0 {
            PostProcessor::apply_emissive_bloom_cached(
                detail,
                185,
                0.44,
                cfg.bloom_radius,
                &mut scratch.post,
            );
        }
        if params.drifting_fog {
            PostProcessor::apply_drifting_fog_cached(detail, params.time, &mut scratch.post);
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
        if cfg.enable_dither {
            PostProcessor::apply_film_grain(detail, 0);
        }
        let vig = if cfg.vignette_strength > 0.0 {
            params.vignette_strength.min(cfg.vignette_strength)
        } else {
            0.0
        };
        if vig > 0.0 {
            PostProcessor::apply_vignette_cached(detail, vig, &mut scratch.post);
        }
    }
    fb.resolve_detail();
}
