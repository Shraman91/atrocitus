// Atrocitus Hybrid GPU Backend — WGSL Shaders
// Passes:
//   1. Bloom threshold + separable horizontal/vertical blur (half-resolution friendly)
//   2. Composite viewport quad (nearest-neighbor pixel-art + bloom + vignette + optional CRT)
//   3. Instanced UiCanvas glyph overlay (crisp monospace bitmap atlas, alpha-transparent holes)

struct SceneUniforms {
    // x, y = normalized rect origin [0,1], z, w = normalized rect size [0,1]
    viewport_rect: vec4<f32>,
    // x = 1/scene_w, y = 1/scene_h, z = ui_cols, w = ui_rows
    texel_and_grid: vec4<f32>,
    // x = bloom_threshold, y = bloom_strength, z = vignette_strength, w = crt_strength
    fx_params: vec4<f32>,
    // x = time_secs, y = damage_flash, z = corruption, w = integer_pixel_hint
    mood_params: vec4<f32>,
    // x = native transfer mode (0 legacy, 1 UNORM surface, 2 sRGB surface), y = fade, z = traversal flash, w = tint
    native_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u_scene: SceneUniforms;
@group(0) @binding(1) var t_scene: texture_2d<f32>;
@group(0) @binding(2) var s_nearest: sampler;
@group(0) @binding(3) var s_linear: sampler;
@group(0) @binding(4) var t_bloom: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> VsOut {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

@fragment
fn fs_bloom_h(in: VsOut) -> @location(0) vec4<f32> {
    let step_x = u_scene.texel_and_grid.x;
    let thr = u_scene.fx_params.x;
    let weights = array<f32, 5>(0.227027, 0.194595, 0.121622, 0.054054, 0.016216);
    var acc = vec3<f32>(0.0);

    for (var i = -4; i <= 4; i = i + 1) {
        let uv = clamp(in.uv + vec2<f32>(f32(i) * step_x * 1.5, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let col = textureSampleLevel(t_scene, s_linear, uv, 0.0).rgb;
        let peak = max(col.r, max(col.g, col.b));
        let excess = max(peak - thr, 0.0) / max(1.0 - thr, 0.001);
        acc = acc + col * excess * weights[abs(i)];
    }
    return vec4<f32>(acc, 1.0);
}

@fragment
fn fs_bloom_v(in: VsOut) -> @location(0) vec4<f32> {
    let step_y = u_scene.texel_and_grid.y;
    let weights = array<f32, 5>(0.227027, 0.194595, 0.121622, 0.054054, 0.016216);
    var acc = vec3<f32>(0.0);

    for (var i = -4; i <= 4; i = i + 1) {
        let uv = clamp(in.uv + vec2<f32>(0.0, f32(i) * step_y * 1.5), vec2<f32>(0.0), vec2<f32>(1.0));
        let col = textureSampleLevel(t_bloom, s_linear, uv, 0.0).rgb;
        acc = acc + col * weights[abs(i)];
    }
    return vec4<f32>(acc, 1.0);
}

fn quad_vertex(idx: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    return corners[idx];
}

fn rect_uv_to_clip(rect: vec4<f32>, local: vec2<f32>) -> vec2<f32> {
    let screen_uv = rect.xy + local * rect.zw;
    return vec2<f32>(screen_uv.x * 2.0 - 1.0, 1.0 - screen_uv.y * 2.0);
}

@vertex
fn vs_viewport(@builtin(vertex_index) idx: u32) -> VsOut {
    let uv = quad_vertex(idx);
    var out: VsOut;
    out.clip_pos = vec4<f32>(rect_uv_to_clip(u_scene.viewport_rect, uv), 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {
    var uv = in.uv;
    let corruption = u_scene.mood_params.z;
    if (corruption > 0.001) {
        let wave = sin(uv.y * 28.0 + u_scene.mood_params.x * 2.4) * 0.0025 * corruption;
        uv.x = clamp(uv.x + wave, 0.0, 1.0);
    }

    // Nearest-neighbor pixel-art sampling keeps sprite edges and eyes sharp.
    var color = textureSampleLevel(t_scene, s_nearest, uv, 0.0).rgb;

    let bloom_strength = u_scene.fx_params.y;
    if (bloom_strength > 0.001) {
        let glow = textureSampleLevel(t_bloom, s_linear, uv, 0.0).rgb;
        color = color + glow * bloom_strength;
    }

    let native_transfer = u_scene.native_params.x;
    if native_transfer > 0.0 {
        // Preserve linear midtones and compress only the upper range.
        let peak = max(color.r, max(color.g, color.b));
        color /= 1.0 + max(peak - 0.72, 0.0) * 0.85;
        let zone = u_scene.mood_params.w;
        if zone > 0.0 {
            let luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
            let shadows = 1.0 - smoothstep(0.06, 0.45, luma);
            let colors = array<vec3<f32>, 5>(
                vec3(0.94, 1.00, 1.07), vec3(1.02, 0.95, 1.06), vec3(1.06, 0.98, 0.96),
                vec3(1.08, 0.98, 0.87), vec3(0.88, 1.055, 1.08),
            );
            let grade = colors[min(u32(zone) - 1u, 4u)];
            color *= mix(vec3<f32>(1.0), grade, shadows);
        }
    } else {
        // Legacy footage was lit and encoded by the CPU before this pass.
        color = (color * (2.51 * color + vec3<f32>(0.03))) / (color * (2.43 * color + vec3<f32>(0.59)) + vec3<f32>(0.14));
    }

    let vig_strength = u_scene.fx_params.z;
    if (vig_strength > 0.001) {
        let centered = (uv - vec2<f32>(0.5)) * 2.0;
        let d = clamp(length(centered) * 0.70710678, 0.0, 1.0);
        let vig = 1.0 - pow(d, 2.2) * vig_strength * 0.35;
        color = color * clamp(vig, 0.35, 1.0);
    }

    let crt = u_scene.fx_params.w;
    if (crt > 0.001) {
        let scan_y = sin(uv.y * (1.0 / max(u_scene.texel_and_grid.y, 0.001)) * 3.14159265);
        let scan = 1.0 - crt * 0.14 * (0.5 - 0.5 * scan_y);
        color = color * scan;
    }

    let flash = u_scene.mood_params.y;
    if (flash > 0.001) {
        color = mix(color, vec3<f32>(0.78, 0.14, 0.16), clamp(flash, 0.0, 0.65));
    }

    if native_transfer > 0.0 {
        color = mix(color, vec3<f32>(0.86, 0.90, 0.93), u_scene.native_params.z);
        color = mix(color, vec3<f32>(0.084, 0.015, 0.209), u_scene.native_params.w);
        color *= 1.0 - u_scene.native_params.y;
        if native_transfer < 1.5 {
            let linear = max(color, vec3<f32>(0.0));
            color = select(
                1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055,
                linear * 12.92,
                linear <= vec3<f32>(0.0031308),
            );
        }
    }

    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// -----------------------------------------------------------------------------
// Instanced UI Glyph Overlay Pass
// -----------------------------------------------------------------------------

@group(1) @binding(0) var t_atlas: texture_2d<f32>;
@group(1) @binding(1) var s_atlas: sampler;

struct GlyphInstance {
    // x = col, y = row, z = glyph_index (0..255), w = flags (bit0=bold, bit1=dim, bit2=has_bg)
    @location(0) cell_data: vec4<u32>,
    @location(1) fg_color: vec4<f32>,
    @location(2) bg_color: vec4<f32>,
};

struct GlyphVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) atlas_uv: vec2<f32>,
    @location(1) fg_color: vec4<f32>,
    @location(2) bg_color: vec4<f32>,
    @location(3) has_bg: f32,
};

@vertex
fn vs_ui_glyph(
    @builtin(vertex_index) v_idx: u32,
    inst: GlyphInstance,
) -> GlyphVsOut {
    let local = quad_vertex(v_idx);
    let cols = max(u_scene.texel_and_grid.z, 1.0);
    let rows = max(u_scene.texel_and_grid.w, 1.0);

    let cell_uv = (vec2<f32>(f32(inst.cell_data.x), f32(inst.cell_data.y)) + local) / vec2<f32>(cols, rows);
    let clip = rect_uv_to_clip(u_scene.viewport_rect, cell_uv);

    let glyph_idx = inst.cell_data.z & 255u;
    let gx = f32(glyph_idx & 15u);
    let gy = f32(glyph_idx >> 4u);
    let atlas_uv = (vec2<f32>(gx, gy) + local) / vec2<f32>(16.0, 16.0);

    let flags = inst.cell_data.w;
    var fg = inst.fg_color;
    if ((flags & 1u) != 0u) {
        fg = vec4<f32>(min(fg.rgb * 1.18 + vec3<f32>(0.04), vec3<f32>(1.0)), fg.a);
    } else if ((flags & 2u) != 0u) {
        fg = vec4<f32>(fg.rgb * 0.68, fg.a);
    }

    var out: GlyphVsOut;
    out.clip_pos = vec4<f32>(clip, 0.0, 1.0);
    out.atlas_uv = atlas_uv;
    out.fg_color = fg;
    out.bg_color = inst.bg_color;
    out.has_bg = select(0.0, 1.0, (flags & 4u) != 0u);
    return out;
}

@fragment
fn fs_ui_glyph(in: GlyphVsOut) -> @location(0) vec4<f32> {
    let cov = textureSampleLevel(t_atlas, s_atlas, in.atlas_uv, 0.0).r;
    if (in.has_bg < 0.5) {
        if (cov < 0.05) {
            discard;
        }
        return vec4<f32>(in.fg_color.rgb, cov * in.fg_color.a);
    }
    let rgb = mix(in.bg_color.rgb, in.fg_color.rgb, cov);
    let a = max(in.bg_color.a, cov * in.fg_color.a);
    return vec4<f32>(rgb, a);
}
