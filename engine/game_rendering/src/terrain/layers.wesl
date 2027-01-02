// The standard material with up to three others over it. The vertex color holds their shares.
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Looks {
    // Color, and roughness in the last part.
    surface: array<vec4<f32>, 3>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> looks: Looks;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var first: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var first_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var second: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var second_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var third: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var third_sampler: sampler;

@fragment
fn fragment(vertex: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex;
    var shares = vec3<f32>(0.0);
@if(VERTEX_COLORS) {
    shares = vertex.color.rgb;
    in.color = vec4<f32>(1.0);
}
    var pbr = pbr_input_from_standard_material(in, is_front);
    let base = max(0.0, 1.0 - shares.x - shares.y - shares.z);
    let color = base * pbr.material.base_color.rgb
        + shares.x * looks.surface[0].rgb * textureSample(first, first_sampler, in.uv).rgb
        + shares.y * looks.surface[1].rgb * textureSample(second, second_sampler, in.uv).rgb
        + shares.z * looks.surface[2].rgb * textureSample(third, third_sampler, in.uv).rgb;
    pbr.material.base_color = alpha_discard(
        pbr.material.flags,
        pbr.material.alpha_cutoff,
        vec4<f32>(color, 1.0),
    );
    pbr.material.perceptual_roughness = base * pbr.material.perceptual_roughness
        + shares.x * looks.surface[0].a + shares.y * looks.surface[1].a + shares.z * looks.surface[2].a;
@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
