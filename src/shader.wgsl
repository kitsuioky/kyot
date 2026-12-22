struct U {
    screen: vec2<f32>,
    atlas: vec2<f32>,
    post: f32,
    pad0: f32,
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VIn {
    @builtin(vertex_index) vi: u32,
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) kind: f32,
};

struct VOut {
    @builtin(position) p: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) kind: f32,
};

@vertex
fn vs(i: VIn) -> VOut {
    var c = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let k = c[i.vi];
    let px = i.pos + k * i.size;
    var o: VOut;
    o.p = vec4<f32>(px.x / u.screen.x * 2.0 - 1.0, 1.0 - px.y / u.screen.y * 2.0, 0.0, 1.0);
    o.uv = mix(i.uv.xy, i.uv.zw, k);
    o.color = i.color;
    o.kind = i.kind;
    return o;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    var out = i.color;
    if (i.kind > 1.5) {
        let c = textureSampleLevel(atlas, samp, i.uv, 0.0);
        out = vec4<f32>(c.rgb * c.a, c.a) * i.color.a;
    } else if (i.kind > 0.5) {
        let cov = textureSampleLevel(atlas, samp, i.uv, 0.0).r;
        out = i.color * cov;
    }
    if (u.post > 0.5 && out.a > 0.0) {
        out = vec4<f32>(out.rgb / out.a, out.a);
    }
    return out;
}
