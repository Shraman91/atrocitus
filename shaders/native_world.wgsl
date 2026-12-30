struct Light {
    position_radius_intensity: vec4<f32>,
    color: vec4<f32>,
};

struct World {
    camera: vec4<f32>,
    ambient: vec4<f32>,
    time_and_light_count: vec4<f32>,
    lights: array<Light, 24>,
};

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var emission: texture_2d<f32>;
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var terrain: texture_2d<f32>;
@group(0) @binding(5) var nearest: sampler;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) mode: vec4<f32>,
    @location(4) shape: vec4<f32>,
};

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_xy: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) mode: vec4<f32>,
    @location(5) @interpolate(flat) shape: vec4<f32>,
};

@vertex fn vs_world(@builtin(vertex_index) vertex: u32, instance: Instance) -> Varyings {
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    var out: Varyings;
    out.local = corners[vertex];
    out.world_xy = instance.rect.xy + out.local * instance.rect.zw;
    let view = (out.world_xy - world.camera.xy) / world.camera.zw;
    out.clip = vec4(view.x * 2.0 - 1.0, 1.0 - view.y * 2.0, instance.mode.y, 1.0);
    out.uv = mix(instance.uv.xy, instance.uv.zw, out.local);
    out.tint = instance.tint;
    out.mode = instance.mode;
    out.shape = instance.shape;
    return out;
}

fn shade(in: Varyings) -> vec4<f32> {
    let kind = u32(in.mode.x);
    var ink = in.tint;
    var glow = 0.0;
    if kind == 0u {
        ink *= textureSampleLevel(atlas, nearest, in.uv, 0.0);
        glow = textureSampleLevel(emission, nearest, in.uv, 0.0).r;
    } else if kind == 1u {
        ink *= textureSampleLevel(terrain, nearest, in.uv, 0.0);
    } else if kind == 3u || kind == 4u {
        let radius = length(in.local * 2.0 - 1.0);
        if radius > 1.0 || (kind == 4u && radius < 1.0 - in.shape.x) {
            discard;
        }
    } else if kind == 5u {
        let edge = in.shape.zw - in.shape.xy;
        let t = clamp(dot(in.world_xy - in.shape.xy, edge) / max(dot(edge, edge), 0.001), 0.0, 1.0);
        if length(in.world_xy - (in.shape.xy + t * edge)) > 0.62 {
            discard;
        }
    } else if kind == 6u {
        let pixel = floor(in.local * vec2(38.0, 36.0));
        let top = floor(abs(pixel.x - 19.0) * 8.0 / 15.0) + 6.0;
        if pixel.x < 5.0 || pixel.x > 32.0 || pixel.y < top {
            discard;
        }
        let wave = sin(pixel.x * 0.33 + pixel.y * 0.42 - world.time_and_light_count.x * 2.5);
        ink = vec4(ink.rgb * (1.2 + wave * 0.30), ink.a * (0.7 + wave * 0.24));
        glow = 0.36;
    }

    if in.mode.z > 0.0 {
        return ink;
    }
    // A neutral normal is bound for the current art. Authored tangent-space
    // masks can use the same atlas coordinates when provided by the asset pipeline.
    let normal = normalize(textureSampleLevel(normals, nearest, in.uv, 0.0).xyz * 2.0 - 1.0);
    var lighting = world.ambient.rgb;
    for (var i = 0u; i < u32(world.time_and_light_count.y); i += 1u) {
        let light = world.lights[i];
        let offset = light.position_radius_intensity.xy - in.world_xy;
        let radius = light.position_radius_intensity.z;
        let falloff = max(0.0, 1.0 - length(offset) / radius);
        let incidence = max(0.3, dot(normal, normalize(vec3(offset, radius * 0.55))));
        lighting += light.color.rgb * (light.position_radius_intensity.w * falloff * falloff * incidence);
    }
    let color = ink.rgb * mix(lighting, vec3(1.45), glow);
    return vec4(color, ink.a);
}

@fragment fn fs_cutout(in: Varyings) -> @location(0) vec4<f32> {
    let ink = shade(in);
    if ink.a < 0.999 {
        discard;
    }
    return ink;
}

@fragment fn fs_transparent(in: Varyings) -> @location(0) vec4<f32> {
    let ink = shade(in);
    if ink.a < 0.004 || (in.mode.w > 0.0 && ink.a >= 0.999) {
        discard;
    }
    return ink;
}
