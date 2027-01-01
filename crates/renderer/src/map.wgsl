@group(0) @binding(0) var<uniform> camera: vec4f;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var nearest: sampler;
struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) tint: vec4f
}
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) rect: vec4f,
              @location(1) uv: vec4f, @location(2) tint: vec4f) -> Out {
    let q = array<vec2f,6>(vec2f(0,0),vec2f(0,1),vec2f(1,1),vec2f(1,1),vec2f(1,0),vec2f(0,0))[i];
    let pos = (rect.xy + q * rect.zw - camera.xy) * camera.zw;
    let texel = uv.xy + vec2f(q.x,1.-q.y) * uv.zw;
    return Out(vec4f(pos,0,1),texel,tint);
}
@fragment fn fs(v: Out) -> @location(0) vec4f {
    return textureSample(atlas, nearest, v.uv/vec2f(textureDimensions(atlas)))*v.tint;
}
