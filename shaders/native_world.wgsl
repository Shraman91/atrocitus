struct Light {
    position_radius_intensity: vec4<f32>,
    color: vec4<f32>,
};

struct World {
    camera: vec4<f32>,
    ambient: vec4<f32>,
    projection: vec4<f32>,
    arena_origin_yaw: vec4<f32>,
    arena_lens: vec4<f32>,
    time_and_light_count: vec4<f32>,
    lights: array<Light, 24>,
};

@group(0) @binding(0) var<uniform> world: World;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var emission: texture_2d<f32>;
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var terrain: texture_2d<f32>;
@group(0) @binding(5) var nearest: sampler;
@group(0) @binding(6) var materials: texture_2d<f32>;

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

@vertex fn vs_world(@builtin(vertex_index) vertex: u32, instance: Instance) -> Varyings {
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    var out: Varyings;
    out.local = corners[vertex];
    out.world_xy = instance.rect.xy + out.local * instance.rect.zw;
    let placement = u32(instance.placement.x);
    out.position = vec3(out.world_xy.x, 0.0, out.world_xy.y);
    out.standing = 0u;
    if placement == 1u {
        let z = instance.placement.y;
        // Existing sprite art is laid out in projected pixels. Reconstruct an
        // upright world-space sheet while preserving its logical foot pivot.
        let elevation = max(0.0, (z - out.world_xy.y) / world.projection.x);
        out.position = vec3(out.world_xy.x, elevation, max(z, out.world_xy.y));
        out.standing = 1u;
    }
    if placement == 3u {
        out.position = vec3(instance.placement.y, max(0.0, -out.world_xy.y), instance.placement.z);
        out.standing = 1u;
        let foot = arena_clip(vec3(out.position.x, 0.0, out.position.z), instance.placement.w);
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

fn shade(in: Varyings) -> vec4<f32> {
    let kind = u32(in.mode.x);
    var ink = in.tint;
    var glow = 0.0;
    var tangent = vec3(1.0 / 255.0, 1.0 / 255.0, 1.0);
    var mantle_fill = vec3(0.0);
    if kind == 0u {
        ink *= textureSampleLevel(atlas, nearest, in.uv, 0.0);
        glow = textureSampleLevel(emission, nearest, in.uv, 0.0).r;
        let plate = textureSampleLevel(normals, nearest, in.uv, 0.0);
        tangent = plate.xyz * 2.0 - 1.0;
        tangent.x *= select(1.0, -1.0, in.shape.x > 0.0);
        // The authored plate's coverage supplies a cool fill for readable silhouettes.
        mantle_fill = vec3(0.44, 0.46, 0.54) * plate.a;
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
    }

    if in.mode.z > 0.0 {
        return ink;
    }
    let standing_normal = vec3(tangent.x, tangent.z * 0.7 - tangent.y * 0.72,
        tangent.z * 0.72 + tangent.y * 0.7);
    let normal = select(normalize(tangent.xzy), normalize(standing_normal), in.standing != 0u);
    let lighting = max(point_lighting(in.position, normal), mantle_fill);
    let color = ink.rgb * mix(lighting, vec3(1.45), glow);
    return vec4(color, ink.a);
}

fn point_lighting(position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var lighting = world.ambient.rgb;
    for (var i = 0u; i < u32(world.time_and_light_count.y); i += 1u) {
        let light = world.lights[i];
        let offset = light.position_radius_intensity.xy - position.xz;
        let radius = light.position_radius_intensity.z;
        let vertical = radius * 0.55 - position.y;
        let falloff = max(0.0, 1.0 - sqrt(dot(offset, offset) + vertical * vertical * 0.16) / radius);
        let ray = vec3(offset.x, vertical, offset.y);
        let incidence = max(0.3, dot(normal, ray * inverseSqrt(max(dot(ray, ray), 0.001))));
        lighting += light.color.rgb * (light.position_radius_intensity.w * falloff * falloff * incidence);
    }
    return lighting;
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
};

struct MeshVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) position: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) material: u32,
    @location(5) @interpolate(flat) faded: u32,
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
    return out;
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
    if in.faded != 0u {
        // Stable coverage in logical pixels, with no holes in the solid base.
        let pixel = vec2<i32>(floor(project(in.position)));
        let row = (pixel.y & 3) * 4 + (pixel.x & 3);
        let bayer = array<i32, 16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
        if bayer[row] >= 7 {
            discard;
        }
    }
    let lighting = point_lighting(in.position, in.normal);
    if in.material == 0u {
        let ink = textureSampleLevel(terrain, nearest, in.uv, 0.0).rgb;
        return vec4(ink * lighting, 1.0);
    }
    // Each square has its own nearest-sampled, repeating tile. Integer loads
    // keep the adjacent material from leaking into the seam.
    let tile = select(in.material - 1u, 0u, in.material == 6u);
    let texel = vec2<i32>(floor(fract(in.uv) * 32.0)) + vec2<i32>(i32(tile) * 32, 0);
    let ink = textureLoad(materials, texel, 0).rgb * in.tint.rgb;
    let sky = max(dot(in.normal, normalize(vec3(-0.48, 0.84, 0.39))), 0.0);
    let stone_light = lighting + sky * vec3(0.26, 0.29, 0.35);
    return vec4(ink * stone_light, 1.0);
}
