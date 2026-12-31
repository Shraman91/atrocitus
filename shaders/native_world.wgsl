struct Light {
    position_radius_intensity: vec4<f32>,
    color: vec4<f32>,
};

struct Lighting {
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    fog: vec4<f32>,
    atmosphere: vec4<f32>,
    shadow_rows: array<vec4<f32>, 3>,
};

struct World {
    camera: vec4<f32>,
    ambient: vec4<f32>,
    projection: vec4<f32>,
    arena_origin_yaw: vec4<f32>,
    arena_lens: vec4<f32>,
    time_and_light_count: vec4<f32>,
    lighting: Lighting,
    lights: array<Light, 24>,
};

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var emission: texture_2d<f32>;
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var terrain: texture_2d<f32>;
@group(0) @binding(5) var nearest: sampler;
@group(0) @binding(6) var materials: texture_2d<f32>;
@group(0) @binding(7) var directional_depth: texture_depth_2d;
@group(0) @binding(8) var local_depth: texture_2d<f32>;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) mode: vec4<f32>,
    @location(4) shape: vec4<f32>,
    @location(5) placement: vec4<f32>,
};

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_xy: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) mode: vec4<f32>,
    @location(5) @interpolate(flat) shape: vec4<f32>,
    @location(6) position: vec3<f32>,
    @location(7) @interpolate(flat) standing: u32,
};

fn project(position: vec3<f32>) -> vec2<f32> {
    return vec2(position.x, position.z - position.y * world.projection.x);
}

fn clip_at(point: vec2<f32>, depth: f32) -> vec4<f32> {
    let view = (point - world.camera.xy) / world.camera.zw;
    return vec4(view.x * 2.0 - 1.0, 1.0 - view.y * 2.0, depth, 1.0);
}

fn camera_depth(position: vec3<f32>) -> f32 {
    let forward = position.z + position.y / world.projection.x;
    return 0.12 + 0.8 * clamp((world.projection.y - forward) / world.projection.z, 0.0, 1.0);
}

fn arena_clip(position: vec3<f32>, bias: f32) -> vec4<f32> {
    let delta = position.xz - world.arena_origin_yaw.xy;
    let s = world.arena_origin_yaw.z;
    let c = world.arena_origin_yaw.w;
    let cam = vec2(delta.x * c + delta.y * s, -delta.x * s + delta.y * c);
    let tilt = world.arena_lens.x;
    let zoom = world.arena_lens.y;
    let w = 1.0 - tilt * cam.y / 100.0;
    let vertical = 1.0 - tilt * 0.48;
    let elevation = mix(world.projection.x, 1.0, tilt) * position.y;
    let z = 0.66 * (w - 0.15 * tilt) - (1.0 - tilt) * cam.y / 4096.0;
    return vec4(
        2.0 * zoom * cam.x / world.camera.z,
        (1.0 - 2.0 * world.arena_lens.z / world.camera.w) * w
            - 2.0 * zoom * (cam.y * vertical - elevation) / world.camera.w,
        z - bias * w,
        w,
    );
}

fn world_clip(position: vec3<f32>, bias: f32) -> vec4<f32> {
    if world.arena_lens.w > 0.0 {
        return arena_clip(position, bias);
    }
    return clip_at(project(position), camera_depth(position) - bias);
}

fn quad_corner(vertex: u32) -> vec2<f32> {
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    return corners[vertex];
}

fn sheet_position(point: vec2<f32>, placement: vec4<f32>) -> vec3<f32> {
    switch u32(placement.x) {
        case 1u: {
            let z = placement.y;
            return vec3(point.x, max(0.0, (z - point.y) / world.projection.x), max(z, point.y));
        }
        case 3u: {
            let right = world.arena_origin_yaw.wz;
            let world_xz = placement.yz + right * point.x;
            return vec3(world_xz.x, max(0.0, -point.y), world_xz.y);
        }
        case 4u: {
            return vec3(point.x, placement.y, point.y);
        }
        default: {
            return vec3(point.x, 0.0, point.y);
        }
    }
}

@vertex fn vs_world(@builtin(vertex_index) vertex: u32, instance: Instance) -> Varyings {
    var out: Varyings;
    out.local = quad_corner(vertex);
    out.world_xy = instance.rect.xy + out.local * instance.rect.zw;
    let placement = u32(instance.placement.x);
    out.position = sheet_position(out.world_xy, instance.placement);
    out.standing = u32(placement == 1u || placement == 3u);
    if placement == 3u {
        let foot = arena_clip(vec3(instance.placement.y, 0.0, instance.placement.z), instance.placement.w);
        let offset = out.world_xy * (2.0 * world.arena_lens.y) / world.camera.zw;
        out.clip = vec4(foot.x + offset.x, foot.y - offset.y, foot.z, foot.w);
    } else if placement == 2u {
        out.clip = clip_at(out.world_xy, instance.placement.y - instance.placement.z);
    } else {
        out.clip = world_clip(out.position, instance.placement.z);
    }
    out.uv = mix(instance.uv.xy, instance.uv.zw, out.local);
    out.tint = instance.tint;
    out.mode = instance.mode;
    out.shape = instance.shape;
    return out;
}

fn shadow_clip(p: vec3<f32>) -> vec4<f32> {
    let point = vec4(p, 1.0);
    return vec4(
        dot(world.lighting.shadow_rows[0], point),
        dot(world.lighting.shadow_rows[1], point),
        dot(world.lighting.shadow_rows[2], point),
        1.0,
    );
}

struct ShadowSprite {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn vs_shadow_sprite(@builtin(vertex_index) vertex: u32, instance: Instance) -> ShadowSprite {
    let corner = quad_corner(vertex);
    let point = instance.rect.xy + corner * instance.rect.zw;
    return ShadowSprite(
        shadow_clip(sheet_position(point, instance.placement)),
        mix(instance.uv.xy, instance.uv.zw, corner),
    );
}

@fragment fn fs_shadow_sprite(in: ShadowSprite) {
    if textureSampleLevel(atlas, nearest, in.uv, 0.0).a < 0.6 {
        discard;
    }
}

fn visibility(position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let dimensions = vec2<i32>(textureDimensions(directional_depth));
    if dimensions.x <= 1 {
        return 1.0;
    }
    let p = shadow_clip(position + normal * 0.42).xyz;
    let uv = p.xy * vec2(0.5, -0.5) + 0.5;
    if any(uv <= vec2(0.0)) || any(uv >= vec2(1.0)) || p.z <= 0.0 || p.z >= 1.0 {
        return 1.0;
    }
    let texel = uv * vec2<f32>(dimensions) - 0.5;
    let cell = vec2<i32>(floor(texel));
    let t = fract(texel);
    let depth = p.z - 0.0007;
    let hi = dimensions - vec2(1);
    // Coverage from four neighboring depth tests. The texel footprint remains
    // in light space when the window resizes or the encounter camera orbits.
    let a = step(depth, textureLoad(directional_depth, clamp(cell, vec2(0), hi), 0));
    let b = step(depth, textureLoad(directional_depth, clamp(cell + vec2(1, 0), vec2(0), hi), 0));
    let c = step(depth, textureLoad(directional_depth, clamp(cell + vec2(0, 1), vec2(0), hi), 0));
    let d = step(depth, textureLoad(directional_depth, clamp(cell + vec2(1), vec2(0), hi), 0));
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}

fn view_direction(position: vec3<f32>) -> vec3<f32> {
    if world.arena_lens.w > 0.0 {
        let forward = vec2(-world.arena_origin_yaw.z, world.arena_origin_yaw.w);
        let eye = world.arena_origin_yaw.xy + forward * (100.0 / max(world.arena_lens.x, 0.24));
        let offset = eye - position.xz;
        return normalize(vec3(offset.x, max(2.0, 55.0 - position.y), offset.y));
    }
    return normalize(vec3(0.0, 0.82, 0.64));
}

fn highlight(normal: vec3<f32>, view: vec3<f32>, light: vec3<f32>, roughness: f32) -> f32 {
    let half_angle = view + light;
    let halfway = half_angle * inverseSqrt(max(dot(half_angle, half_angle), 0.001));
    return pow(max(dot(normal, halfway), 0.0), mix(58.0, 4.0, roughness))
        * (1.0 - roughness) * max(dot(normal, light), 0.0);
}

struct Response {
    irradiance: vec3<f32>,
    specular: vec3<f32>,
};

fn local_visibility(row: f32, delta: vec2<f32>, height: f32) -> f32 {
    if row < 1.0 || height >= 35.0 {
        return 1.0;
    }
    let bins = i32(textureDimensions(local_depth).x);
    let azimuth = fract(atan2(delta.y, delta.x) / 6.2831853 + 1.0) * f32(bins) - 0.5;
    let i = i32(floor(azimuth)) + bins;
    let slot = i32(row - 1.0);
    let corner = textureLoad(local_depth, vec2(i % bins, slot), 0).r;
    let next = textureLoad(local_depth, vec2((i + 1) % bins, slot), 0).r;
    let distance = length(delta);
    let shadow = mix(
        smoothstep(corner - 0.3, corner + 2.9, distance),
        smoothstep(next - 0.3, next + 2.9, distance),
        fract(azimuth),
    );
    return 1.0 - 0.82 * shadow * (1.0 - smoothstep(12.0, 35.0, height));
}

fn lighting(position: vec3<f32>, normal: vec3<f32>, roughness: f32, shadow: f32) -> Response {
    let env = world.lighting;
    let detailed = env.atmosphere.z > 0.0;
    let view = view_direction(position);
    let sun_dir = normalize(env.sun.xyz);
    let key = env.sun_color.rgb * env.sun.w * shadow;
    var result = Response(
        world.ambient.rgb * mix(0.88, 1.0, shadow) + key * max(dot(normal, sun_dir), 0.0),
        vec3(0.0),
    );
    if detailed && roughness < 0.90 {
        result.specular = key * highlight(normal, view, sun_dir, roughness);
    }
    for (var i = 0u; i < u32(world.time_and_light_count.y); i += 1u) {
        let light = world.lights[i];
        let offset = light.position_radius_intensity.xy - position.xz;
        let radius = light.position_radius_intensity.z;
        let vertical = radius * 0.40 - position.y;
        let distance = length(vec3(offset.x, vertical * 0.50, offset.y));
        if distance >= radius {
            continue;
        }
        let falloff = 1.0 - distance / radius;
        let ray = vec3(offset.x, vertical, offset.y);
        let direction = ray * inverseSqrt(max(dot(ray, ray), 0.001));
        let unobstructed = local_visibility(light.color.w, -offset, position.y);
        let energy = light.color.rgb * (light.position_radius_intensity.w * falloff * falloff * unobstructed);
        result.irradiance += energy * max(0.22, dot(normal, direction));
        if detailed && roughness < 0.90 {
            result.specular += energy * highlight(normal, view, direction, roughness);
        }
    }
    return result;
}

fn aerial_perspective(ink: vec3<f32>, position: vec3<f32>, silhouette: f32, lit: f32) -> vec3<f32> {
    let env = world.lighting;
    if env.atmosphere.w == 0.0 {
        return ink;
    }
    var distance = world.camera.y + world.camera.w * 0.82 - position.z;
    if world.arena_lens.w > 0.0 {
        let forward = vec2(-world.arena_origin_yaw.z, world.arena_origin_yaw.w);
        distance = -dot(position.xz - world.arena_origin_yaw.xy, forward) + 22.0;
    }
    let height_falloff = exp2(-max(0.0, position.y) * env.atmosphere.x);
    var density = env.fog.a * smoothstep(4.0, 165.0, distance) * (0.25 + height_falloff * 0.75);
    var scatter = env.fog.rgb;
    if env.atmosphere.z >= 1.0 {
        let drift = world.time_and_light_count.x * 0.18;
        let haze = sin(dot(position.xz, vec2(0.047, 0.039)) + position.y * 0.047 + drift);
        density *= 0.84 + 0.16 * haze;
        // Broad shafts follow fixed world-space bands and the light's height
        // direction. Shadowed surfaces show haze without receiving the shaft.
        let sun = env.sun.xyz;
        let bank = position.xz - position.y * sun.xz / sun.y;
        let windows = abs(fract(dot(bank, vec2(0.015625, -0.0052))) - 0.5);
        let shaft = (1.0 - smoothstep(0.08, 0.24, windows)) * env.atmosphere.y * lit;
        scatter += env.sun_color.rgb * shaft;
    }
    return mix(ink, scatter, clamp(density * silhouette, 0.0, 0.74));
}

fn wet_normal(position: vec3<f32>) -> vec3<f32> {
    let clock = world.time_and_light_count.x;
    let a = sin(position.x * 0.42 + position.z * 0.31 + clock * 2.1);
    let b = cos(position.x * -0.28 + position.z * 0.37 - clock * 1.7);
    return normalize(vec3(a * 0.13, 1.0, b * 0.16));
}

fn reflection_floor(position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let env = world.lighting;
    let ray = reflect(-view_direction(position), normal);
    let fresnel = 0.08 + 0.53 * pow(1.0 - max(dot(view_direction(position), normal), 0.0), 4.0);
    let sky = mix(env.fog.rgb, env.sun_color.rgb * 0.31, smoothstep(-0.08, 1.0, ray.y));
    let glint = max(dot(ray, normalize(env.sun.xyz)), 0.0);
    return sky * fresnel + env.sun_color.rgb * (env.sun.w * pow(glint, 38.0) * 0.26);
}

fn shade(in: Varyings) -> vec4<f32> {
    let kind = u32(in.mode.x);
    var ink = in.tint;
    var glow = 0.0;
    var tangent = vec3(1.0 / 255.0, 1.0 / 255.0, 1.0);
    var mantle_fill = vec3(0.0);
    var roughness = 0.93;
    if kind == 0u || kind == 10u {
        ink *= textureSampleLevel(atlas, nearest, in.uv, 0.0);
        glow = textureSampleLevel(emission, nearest, in.uv, 0.0).r;
        let plate = textureSampleLevel(normals, nearest, in.uv, 0.0);
        tangent = plate.xyz * 2.0 - 1.0;
        tangent.x *= select(1.0, -1.0, in.shape.x > 0.0);
        // The authored plate's coverage supplies a cool fill for readable silhouettes.
        mantle_fill = vec3(0.44, 0.46, 0.54) * plate.a;
        roughness = mix(0.93, mix(0.68, 0.24, glow), plate.a);
        if kind == 10u {
            let pixel = vec2<i32>(floor(in.world_xy / in.shape.z));
            let seed = bitcast<u32>(pixel.x) * 0x045d9f3bu ^ bitcast<u32>(pixel.y) * 0x27d4eb2du;
            let grain = f32(((seed ^ (seed >> 13u)) * 0x85ebca6bu) >> 24u) / 255.0;
            let height = clamp(1.0 + f32(pixel.y) / 135.0, 0.0, 1.0);
            let threshold = 0.08 + height * 0.65 + grain * 0.24;
            if in.shape.y >= threshold {
                discard;
            }
            let edge = clamp((in.shape.y + 0.18 - threshold) * 3.1 + in.shape.y * 0.7, 0.15, 1.0);
            ink = vec4(mix(ink.rgb, vec3(0.279, 0.250, 0.309), edge), ink.a);
            glow = 0.0;
        }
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
    } else if kind == 7u {
        let delta = in.local * 2.0 - 1.0;
        let radius = length(delta);
        if radius < in.shape.x || radius > 1.0
            || dot(delta, in.shape.yz) < in.shape.w * radius {
            discard;
        }
        let edge = smoothstep(0.90, 1.0, radius);
        ink = vec4(ink.rgb * (1.0 + 0.30 * edge), ink.a * (0.54 + 0.46 * edge));
        glow = 0.80;
    } else if kind == 8u {
        let radius = length(in.local * 2.0 - 1.0);
        if radius > 1.0 {
            discard;
        }
        ink.a *= 0.83 + smoothstep(0.82, 0.99, radius) * 0.17;
        glow = 0.19 + smoothstep(0.83, 0.99, radius) * 0.13;
    } else if kind == 9u {
        let radial = max(0.0, 1.0 - length(in.local * 2.0 - 1.0));
        return vec4(ink.rgb, ink.a * radial * radial);
    } else if kind == 11u {
        let delta = abs(in.local * 2.0 - 1.0);
        let diamond = 1.0 - smoothstep(0.24, 0.88, delta.x + delta.y);
        let halo = 0.32 * (1.0 - smoothstep(0.26, 1.0, length(delta)));
        return vec4(ink.rgb * 1.12, ink.a * max(diamond, halo));
    }

    if ink.a < 0.004 {
        discard;
    }
    if in.mode.z > 0.0 {
        return ink;
    }
    let right = select(vec2(1.0, 0.0), world.arena_origin_yaw.wz, world.arena_lens.w > 0.0);
    let facing = vec2(-right.y, right.x);
    let side = right * tangent.x + facing * (tangent.z * 0.72 + tangent.y * 0.7);
    let standing_normal = vec3(side.x, tangent.z * 0.7 - tangent.y * 0.72, side.y);
    let normal = select(normalize(tangent.xzy), normalize(standing_normal), in.standing != 0u);
    let lit = visibility(in.position, normal);
    if kind == 8u && world.lighting.atmosphere.z > 0.0 {
        let ripple = wet_normal(in.position);
        let light = lighting(in.position, ripple, 0.26, lit);
        let color = ink.rgb * (light.irradiance + glow) + 0.38 * light.specular
            + reflection_floor(in.position, ripple) * 0.78;
        return vec4(aerial_perspective(color, in.position, 0.7, lit), ink.a);
    }
    let light = lighting(in.position, normal, roughness, lit);
    let color = ink.rgb * mix(max(light.irradiance, mantle_fill), vec3(1.45), glow)
        + light.specular * 0.19;
    let silhouette = select(0.76, 0.34, in.standing != 0u) * (1.0 - glow * 0.75);
    return vec4(aerial_perspective(color, in.position, silhouette, lit), ink.a);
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


struct MeshVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) material: u32,
    @location(5) surface: vec4<f32>,
};

struct MeshVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) position: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) material: u32,
    @location(5) @interpolate(flat) faded: u32,
    @location(6) @interpolate(flat) surface: vec4<f32>,
};

@vertex fn vs_mesh(vertex: MeshVertex, @builtin(instance_index) faded: u32) -> MeshVarying {
    var out: MeshVarying;
    out.clip = world_clip(vertex.position, 0.0);
    out.position = vertex.position;
    out.normal = vertex.normal;
    out.uv = vertex.uv;
    out.tint = vertex.tint;
    out.material = vertex.material;
    out.faded = faded;
    out.surface = vertex.surface;
    return out;
}

@vertex fn vs_shadow_mesh(vertex: MeshVertex) -> @builtin(position) vec4<f32> {
    return shadow_clip(vertex.position);
}

@fragment fn fs_mesh(in: MeshVarying) -> @location(0) vec4<f32> {
    if in.material == 6u && world.arena_lens.w > 0.0 && world.arena_lens.x > 0.02 {
        // At the rim the chase eye can sit outside a wall. Only the inward
        // face in front of the eye is visible.
        let eye_distance = 100.0 / world.arena_lens.x;
        let direction = vec2(-world.arena_origin_yaw.z, world.arena_origin_yaw.w);
        let eye = world.arena_origin_yaw.xy + direction * eye_distance;
        if dot(eye - in.position.xz, in.normal.xz) <= 0.0 {
            discard;
        }
    }
    if in.faded != 0u || in.surface.w < 1.0 {
        // Stable subpixel coverage for cutout glass and foreground fading.
        let pixel = vec2<i32>(floor(project(in.position)));
        let row = (pixel.y & 3) * 4 + (pixel.x & 3);
        let bayer = array<i32, 16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
        let coverage = select(in.surface.w, min(0.44, in.surface.w), in.faded != 0u);
        if f32(bayer[row]) >= coverage * 16.0 {
            discard;
        }
    }
    var ink = in.tint.rgb;
    let wet_stone = in.material == 9u;
    let reflection = wet_stone && world.lighting.atmosphere.z > 0.0;
    let wetness = select(0.0, 1.0 - smoothstep(0.51, 0.98, length(in.uv * 2.0 - 1.0)), wet_stone);
    var normal = in.normal;
    if reflection {
        normal = normalize(mix(in.normal, wet_normal(in.position), wetness));
    }
    if wet_stone {
        let ground_uv = in.position.xz / vec2<f32>(textureDimensions(terrain));
        ink *= textureSampleLevel(terrain, nearest, ground_uv, 0.0).rgb;
        ink *= mix(vec3(1.0), vec3(0.67, 0.74, 0.83), wetness);
    } else if in.material == 0u {
        ink *= textureSampleLevel(terrain, nearest, in.uv, 0.0).rgb;
    } else {
        // Integer loads avoid sampling the neighboring atlas tile at a seam.
        let tile = select(select(in.material - 1u, in.material - 2u, in.material > 6u), 0u, in.material == 6u);
        let texel = vec2<i32>(floor(fract(in.uv) * 32.0)) + vec2<i32>(i32(tile) * 32, 0);
        ink *= textureLoad(materials, texel, 0).rgb;
    }
    let shadow = visibility(in.position, normal);
    let roughness = select(in.surface.x, mix(0.91, in.surface.x, wetness), wet_stone);
    let light = lighting(in.position, normal, roughness, shadow);
    let diffuse = ink * (1.0 - 0.29 * in.surface.y);
    let reflectance = mix(vec3(0.28), ink * 1.3, in.surface.y);
    var color = diffuse * light.irradiance + light.specular * reflectance + ink * in.surface.z;
    if reflection {
        color += reflection_floor(in.position, normal) * wetness * 0.65;
    }
    return vec4(aerial_perspective(color, in.position, 1.0 - in.surface.z, shadow), 1.0);
}
