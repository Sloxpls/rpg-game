import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Sky {
    sun_daylight: vec4<f32>,
    moon_twilight: vec4<f32>,
    haze: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var cloud_sampler: sampler;

const PI: f32 = 3.14159265359;

fn random(cell: vec2<f32>) -> f32 {
    let v = fract(vec3<f32>(cell.xyx) * vec3<f32>(0.1031, 0.0973, 0.1099));
    let mixed = v + dot(v, v.yzx + 33.33);
    return fract((mixed.x + mixed.y) * mixed.z);
}

fn stars(uv: vec2<f32>, altitude: f32) -> vec3<f32> {
    let grid = uv * vec2<f32>(256.0, 64.0);
    let cell = floor(grid);
    let seed = random(cell);
    let center = 0.30 + 0.40 * vec2<f32>(random(cell + 17.0), random(cell + 83.0));
    let delta = (fract(grid) - center) * vec2<f32>(max(cos(altitude), 0.40), 1.0);
    let radius = mix(0.026, 0.093, pow(random(cell + 31.0), 4.0));
    let edge = 0.015;
    let point = 1.0 - smoothstep(radius - edge, radius + edge, length(delta));
    let density = 0.20 * cos(altitude);
    let amount = select(0.0, point, seed < density);
    let tint = mix(vec3<f32>(0.47, 0.66, 1.0), vec3<f32>(1.0, 0.89, 0.72), random(cell + 61.0));
    return tint * amount * (0.25 + 0.75 * random(cell + 97.0));
}

fn crater(uv: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 {
    return 1.0 - smoothstep(radius * 0.5, radius, length(uv - center));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ray = normalize(in.world_position.xyz - view.world_position);
    let sun = sky.sun_daylight.xyz;
    let moon = sky.moon_twilight.xyz;
    let daylight = sky.sun_daylight.w;
    let twilight = sky.moon_twilight.w;
    let up = max(ray.y, 0.0);
    let altitude = asin(clamp(up, 0.0, 1.0));
    let azimuth = fract(atan2(ray.z, ray.x) / (2.0 * PI) + 1.0);
    let uv = vec2<f32>(azimuth, altitude / (0.5 * PI));
    let middle = mix(vec3<f32>(0.007, 0.016, 0.049), vec3<f32>(0.27, 0.49, 0.83), daylight);
    let zenith = mix(vec3<f32>(0.002, 0.006, 0.023), vec3<f32>(0.085, 0.22, 0.56), daylight);
    let horizon = sky.haze.rgb;
    let rise = 1.0 - pow(1.0 - min(up / 0.34, 1.0), 2.0);
    var color = mix(mix(horizon, middle, rise), zenith, smoothstep(0.20, 1.0, up));

    let horizon_fade = smoothstep(0.0, 0.09, up);
    let sunward = max(dot(ray, sun), 0.0);
    let moonward = max(dot(ray, moon), 0.0);
    let warmth = mix(vec3<f32>(1.0, 0.78, 0.48), vec3<f32>(1.0, 0.45, 0.20), twilight);
    color += warmth * pow(sunward, 10.0) * (0.08 + 0.38 * twilight) * daylight * horizon_fade;
    color += stars(uv, altitude) * (1.0 - smoothstep(0.02, 0.32, daylight)) * horizon_fade;

    let cloud_size = vec2<f32>(textureDimensions(clouds));
    let cloud_uv = (uv * (cloud_size - vec2<f32>(0.0, 1.0)) + 0.5) / cloud_size;
    let cover = textureSample(clouds, cloud_sampler, cloud_uv).r * smoothstep(0.03, 0.19, up);
    let cloud_shade = mix(vec3<f32>(0.018, 0.029, 0.062), vec3<f32>(0.66, 0.76, 0.91), daylight);
    let cloud_light = cloud_shade + warmth * pow(sunward, 4.0) * daylight * (0.24 + 0.30 * twilight);
    color = mix(color, cloud_light, cover * mix(0.33, 0.80, daylight));

    let above_horizon = smoothstep(0.0, 0.007, up);
    let solar_disc = smoothstep(0.99945, 0.99955, sunward);
    color += warmth * (1.1 * pow(sunward, 260.0) * horizon_fade + 2.0 * solar_disc * above_horizon)
        * smoothstep(-0.035, 0.008, sun.y);

    let lunar_disc = smoothstep(0.99963, 0.99971, moonward) * above_horizon;
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), moon));
    let face = vec2<f32>(dot(ray, right), dot(ray, cross(moon, right))) / 0.025;
    let maria = crater(face, vec2<f32>(-0.31, 0.25), 0.47)
        + crater(face, vec2<f32>(0.30, 0.36), 0.28)
        + crater(face, vec2<f32>(0.09, -0.29), 0.33)
        + 0.45 * crater(face, vec2<f32>(0.53, -0.34), 0.18);
    let moon_color = vec3<f32>(0.88, 0.94, 1.05) * (0.91 - 0.44 * maria);
    color += vec3<f32>(0.11, 0.18, 0.32) * pow(moonward, 120.0) * horizon_fade
        * smoothstep(0.0, 0.13, moon.y);
    color = mix(color, moon_color, lunar_disc * smoothstep(-0.026, 0.008, moon.y) * (1.0 - 0.35 * cover));
    var overcast = vec4<f32>(horizon * (1.0 - 0.13 * rise + 0.16 * cover), 1.0);
    // Match the distance fog's output when the camera tone maps materials inline.
    @if(TONEMAP_IN_SHADER) {
        overcast = tone_mapping(overcast, view.color_grading);
    }
    return mix(vec4<f32>(color, 1.0), overcast, sky.haze.w);
}
