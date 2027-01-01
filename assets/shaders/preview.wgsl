// Plain WGSL, using Bevy's mesh vertex shader UV at location 2.
// The two colors make the custom fragment output easy to identify on a cube.
@fragment
fn fragment(@location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let tiles = vec2<u32>(floor(uv * 8.0));
    let checker = (tiles.x + tiles.y) % 2u == 0u;
    let cyan = vec3<f32>(0.02, 0.72, 0.9);
    let purple = vec3<f32>(0.35, 0.035, 0.65);
    return vec4<f32>(select(purple, cyan, checker), 1.0);
}
