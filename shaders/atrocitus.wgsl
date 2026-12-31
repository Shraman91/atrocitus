// Atrocitus Hybrid GPU Backend — WGSL Shaders
// Passes:
//   1. Bloom threshold + separable horizontal/vertical blur (half-resolution friendly)
//   2. Composite viewport quad (nearest-neighbor pixel-art + bloom + vignette + optional CRT)
//   3. Output-resolution text and vector interface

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

    let bounded = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(select(bounded, ui_linear(bounded), native_transfer < 0.0), 1.0);
}

// UI quads are projected directly into the output surface after world effects.
@group(1) @binding(0) var t_atlas: texture_2d<f32>;
@group(1) @binding(1) var s_atlas: sampler;

struct GlyphInstance {
    @location(0) cell_data: vec4<u32>,
    @location(1) fg_color: vec4<f32>,
    @location(2) bg_color: vec4<f32>,
    @location(3) rect: vec4<f32>,
};

struct GlyphVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) fg_color: vec4<f32>,
    @location(2) bg_color: vec4<f32>,
    @location(3) @interpolate(flat) paint: vec2<u32>,
};

@vertex
fn vs_ui_glyph(@builtin(vertex_index) index: u32, inst: GlyphInstance) -> GlyphVsOut {
    let local = quad_vertex(index);
    let grid = max(u_scene.texel_and_grid.zw, vec2<f32>(1.0));
    let uv = (inst.rect.xy + local * inst.rect.zw) / grid;
    let flags = inst.cell_data.w;
    let style = select(1.0, 0.78, (flags & 2u) != 0u)
        * select(1.0, 1.12, (flags & 1u) != 0u);
    var out: GlyphVsOut;
    out.clip_pos = vec4<f32>(rect_uv_to_clip(u_scene.viewport_rect, uv), 0.0, 1.0);
    out.local = local;
    out.paint = inst.cell_data.zw;
    out.fg_color = vec4<f32>(clamp(inst.fg_color.rgb * style, vec3<f32>(0.0), vec3<f32>(1.0)), inst.fg_color.a);
    out.bg_color = inst.bg_color;
    return out;
}

fn ui_linear(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb / 12.92, pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)), rgb > vec3<f32>(0.04045));
}

@fragment
fn fs_ui_glyph(in: GlyphVsOut) -> @location(0) vec4<f32> {
    let id = in.paint.x;
    let flags = in.paint.y;
    let p = in.local;
    let pixel = fwidth(p);
    var bg = in.bg_color;
    var coverage = 0.0;
    if ((flags & 16u) != 0u) {
        let segment = select(2u, 1u, p.x < 0.5);
        let vertical = select(8u, 4u, p.y < 0.5);
        let h = select(0.0, 1.0 - smoothstep(pixel.y * 0.25, pixel.y * 1.25, abs(p.y - 0.5)), (id & segment) != 0u);
        let v = select(0.0, 1.0 - smoothstep(pixel.x * 0.25, pixel.x * 1.25, abs(p.x - 0.5)), (id & vertical) != 0u);
        coverage = max(h, v);
    } else if ((flags & 32u) != 0u) {
        let band = 1.0 - smoothstep(0.20 - pixel.y * 0.5, 0.20 + pixel.y * 0.5, abs(p.y - 0.5));
        let fraction = f32(id) / 255.0;
        let partial = 1.0 - smoothstep(fraction - pixel.x * 0.5, fraction + pixel.x * 0.5, p.x);
        coverage = band * select(partial, fraction, id == 0u || id == 255u);
        bg.a *= band;
    } else if ((flags & 128u) == 0u) {
        let tile = vec2<f32>(f32(id % 16u), f32(id / 16u));
        let inset = vec2<f32>(0.5 / 48.0, 0.5 / 80.0);
        let grid = vec2<f32>(16.0, 48.0);
        let sample_offset = pixel * 0.24;
        for (var y = -1; y <= 1; y += 2) {
            for (var x = -1; x <= 1; x += 2) {
                let tap = p + sample_offset * vec2<f32>(f32(x), f32(y));
                let atlas_uv = (tile + clamp(tap, inset, 1.0 - inset)) / grid;
                coverage += textureSampleLevel(t_atlas, s_atlas, atlas_uv, 0.0).r * 0.25;
            }
        }
        if ((flags & 64u) != 0u) {
            coverage = pow(coverage, 0.65);
        }
    }
    let fg_alpha = coverage * in.fg_color.a;
    let bg_alpha = bg.a * (1.0 - fg_alpha);
    let alpha = fg_alpha + bg_alpha;
    if (alpha < 0.004) {
        discard;
    }
    let linear = (flags & 8u) != 0u;
    let ink = select(in.fg_color.rgb, ui_linear(in.fg_color.rgb), linear);
    let backing = select(bg.rgb, ui_linear(bg.rgb), linear);
    return vec4<f32>((ink * fg_alpha + backing * bg_alpha) / alpha, alpha);
}
