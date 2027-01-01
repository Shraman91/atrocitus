//! Shared terminal lighting and post-processing pipeline reused by
//! `LobbyScene` and `ForestScene` exploration views.

use crate::engine::color::Color;
use crate::engine::framebuffer::Framebuffer;
use crate::engine::lighting::{LightingEngine, LightingScratch, PointLight, ShadowCaster};
use crate::engine::postprocess::{PostProcessScratch, PostProcessor};
use crate::engine::render_backend::PostProcessConfig;

/// Reusable scratch storage for `apply_exploration_fx`, avoiding per-frame allocations.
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
    pub fog_time: Option<f32>,
    pub traversal_whiteout_alpha: u8,
    pub vignette_strength: f32,
    pub config: PostProcessConfig,
}

/// For detailed modes, promotes the logical framebuffer into the `2W×2H` detail buffer using
/// edge-directed Scale2x bevels, then runs soft directional shadows, ACES filmic
/// lighting, emissive bloom, optional fog/fade, static 4×4 Bayer dither, and vignette.
pub fn apply_exploration_fx(
    fb: &mut Framebuffer,
    params: ExplorationFxParams<'_>,
    scratch: &mut ExplorationFxScratch,
) {
    let lighting = LightingEngine {
        ambient: params.ambient,
    };
    let cfg = params.config;
    if !cfg.use_quadrants {
        if cfg.enable_soft_shadows
            && let Some(light) = params.bonfire_light
        {
            lighting.render_shadows(
                fb,
                &light,
                params.shadow_casters,
                params.cam_x,
                params.cam_y,
            );
        }
        scratch.detail_glows.clear();
        scratch.detail_glows.extend_from_slice(params.glows);
        light_and_finish(
            fb,
            &params,
            params.lights,
            1,
            &mut scratch.lighting,
            &mut scratch.post,
            &mut scratch.detail_glows,
        );
        return;
    }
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
        light_and_finish(
            detail,
            &params,
            &scratch.lights_2x,
            2,
            &mut scratch.lighting,
            &mut scratch.post,
            &mut scratch.detail_glows,
        );
    }
    fb.resolve_detail();
}

fn light_and_finish(
    fb: &mut Framebuffer,
    params: &ExplorationFxParams<'_>,
    lights: &[PointLight],
    scale: i32,
    lighting_scratch: &mut LightingScratch,
    post: &mut PostProcessScratch,
    glows: &mut Vec<(usize, Color)>,
) {
    // Occluded emissive pixels must stay occluded when lighting is applied.
    glows.retain(|&(index, color)| fb.pixels.get(index) == Some(&color));
    LightingEngine {
        ambient: params.ambient,
    }
    .apply_lighting_cached(
        fb,
        lights,
        params.cam_x * scale,
        params.cam_y * scale,
        params.time,
        lighting_scratch,
    );
    for &(index, color) in glows.iter() {
        fb.pixels[index] = color;
    }
    let cfg = params.config;
    if cfg.enable_bloom && cfg.bloom_radius > 0 {
        PostProcessor::apply_emissive_bloom_cached(fb, 185, 0.44, cfg.bloom_radius, post);
    }
    if let Some(time) = params.fog_time {
        PostProcessor::apply_drifting_fog_cached(fb, time, post);
    }
    if params.traversal_whiteout_alpha > 0 {
        fb.draw_rect(
            0,
            0,
            fb.width as i32,
            fb.height as i32,
            Color::rgba(215, 230, 255, params.traversal_whiteout_alpha),
            true,
        );
    }
    if cfg.enable_dither {
        PostProcessor::apply_film_grain(fb, 0);
    }
    let vignette = params.vignette_strength.min(cfg.vignette_strength);
    if vignette > 0.0 {
        PostProcessor::apply_vignette_cached(fb, vignette, post);
    }
}
