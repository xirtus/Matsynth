// A street of stones under the sun, with one of five surfaces. `KIND` and `RELIEF` are put in front:
// 0 finished textures, 1 textures with a thin layer of grain textures over them, 2 everything live,
// 3 textures with a thin live layer.
struct Eye {
    at: vec3f, wide: f32,       // wide: half the picture's width at distance 1
    right: vec3f, tall: f32,
    up: vec3f, size: f32,       // metres the textures cover
    ahead: vec3f, texel: f32,   // metres to a texel of them
    sun: vec3f, half: f32,      // half the picture, 0 is all of it: what lies left is not drawn
};
@group(0) @binding(0) var<uniform> eye: Eye;
@group(0) @binding(1) var map_color: texture_2d<f32>;
@group(0) @binding(2) var map_normal: texture_2d<f32>;
@group(0) @binding(3) var map_rest: texture_2d<f32>;
@group(0) @binding(4) var map_smooth: sampler;
@group(0) @binding(5) var fine_color: texture_2d<f32>;
@group(0) @binding(6) var fine_normal: texture_2d<f32>;
@group(0) @binding(7) var fine_rest: texture_2d<f32>;

struct Shown { @builtin(position) at: vec4f, @location(0) ndc: vec2f };
@vertex fn screen(@builtin(vertex_index) i: u32) -> Shown {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return Shown(vec4f(uv, 0.0, 1.0), uv);
}

fn sky(d: vec3f) -> vec3f {
    let t = clamp(d.z, 0.0, 1.0);
    return mix(vec3f(0.62, 0.66, 0.70), vec3f(0.20, 0.33, 0.58), sqrt(t)) * 0.75;
}

fn high(p: vec2f, dx: vec2f, dy: vec2f) -> f32 {
    if (KIND == 2) { return trace_height(p); }
    return textureSampleGrad(map_rest, map_smooth, p / eye.size, dx, dy).z * 0.02;
}

@fragment fn look(v: Shown) -> @location(0) vec4f {
    let ray = normalize(eye.ahead + eye.right * v.ndc.x * eye.wide + eye.up * v.ndc.y * eye.tall);
    let top = 0.011;
    let down = min(ray.z, -1e-4);
    var p = eye.at.xy + ray.xy * (top - eye.at.z) / down;
    let dx = dpdx(p); let dy = dpdy(p);
    let far = length(vec3f(p, 0.0) - eye.at);
    let one = dx / eye.size; let two = dy / eye.size;
    // width of a pixel on the ground, across and along
    let long = max(length(dx), length(dy));
    let short = abs(dx.x * dy.y - dx.y * dy.x) / max(long, 1e-9);
    let px = clamp(sqrt(long * short), short, long);
    var h = top;
    if (RELIEF && long < 0.006) {
        let step = ray.xy / -down * top / 14.0;
        var last = top; var was = top;
        for (var i = 1; i <= 14; i++) {
            let line = top * (1.0 - f32(i) / 14.0);
            let now = high(p + step, one, two);
            if (now >= line) {
                let a = last - was; let b = now - line;
                p += step * (a / max(a + b, 1e-7)) * 1.0;
                h = now;
                break;
            }
            p += step; last = line; was = now; h = now;
        }
    }
    var albedo: vec3f; var slope: vec2f; var rough: f32; var open: f32;
    // far away the live one looks at a small picture of itself
    if (KIND == 2 && long < 0.0035) {
        let t = trace_look(p, px);
        albedo = t.albedo; slope = t.slope; rough = t.rough; open = t.open;
    } else {
        var q = p; var extra = Extra(vec3f(1.0), vec2f(0.0));
        let near = (KIND == 1 || KIND == 3) && px < eye.texel * 0.9;
        if (near) {
            // colour from a texel and a half inside, so that the edge can be drawn sharp
            let e = textureSampleGrad(map_color, map_smooth, p / eye.size, one, two).a;
            let s = (e - 0.5) * 0.01;
            let t = eye.texel;
            let push = max(1.3 * t - abs(s), 0.0) * select(-1.0, 1.0, s > 0.0);
            if (push != 0.0) {
                let g = vec2f(textureSampleLevel(map_color, map_smooth, (p + vec2f(t, 0.0)) / eye.size, 0.0).a - textureSampleLevel(map_color, map_smooth, (p - vec2f(t, 0.0)) / eye.size, 0.0).a,
                    textureSampleLevel(map_color, map_smooth, (p + vec2f(0.0, t)) / eye.size, 0.0).a - textureSampleLevel(map_color, map_smooth, (p - vec2f(0.0, t)) / eye.size, 0.0).a);
                q = p + g / max(length(g), 1e-4) * push;
            }
            if (KIND == 3) {
                extra = trace_extra(p, px, eye.texel, s);
            } else {
                let at = p / TRACE_GRAIN; let ax = dx / TRACE_GRAIN; let ay = dy / TRACE_GRAIN;
                extra = trace_grain(textureSampleGrad(fine_color, map_smooth, at, ax, ay), textureSampleGrad(fine_normal, map_smooth, at, ax, ay).xy, textureSampleGrad(fine_rest, map_smooth, at, ax, ay), px, s);
                // closer still, what even those have no room for
                let least = TRACE_GRAIN / f32(textureDimensions(fine_color).x);
                if (px < least * 0.6) {
                    let e = trace_extra(p, px, least, s);
                    extra.color *= e.color; extra.slope += e.slope;
                }
            }
        }
        let c = textureSampleGrad(map_color, map_smooth, q / eye.size, one, two);
        let n = textureSampleGrad(map_normal, map_smooth, p / eye.size, one, two).xy * 2.0 - 1.0;
        let r = textureSampleGrad(map_rest, map_smooth, p / eye.size, one, two);
        albedo = c.rgb * extra.color;
        slope = -n / sqrt(max(1.0 - dot(n, n), 0.02)) + extra.slope;
        rough = r.x; open = r.y;
    }
    let n = normalize(vec3f(-slope, 1.0));
    let l = eye.sun; let w = -ray;
    var lit = 1.0;
    if (RELIEF && long < 0.006) {
        let step = l.xy / l.z * (top - h) / 8.0;
        for (var i = 1; i <= 8; i++) {
            let line = h + (top - h) * f32(i) / 8.0;
            lit = min(lit, clamp(1.0 - (high(p + step * f32(i), one, two) - line - 0.0002) / (0.0002 + 0.0010 * f32(i) / 8.0), 0.0, 1.0));
        }
    }
    let half = normalize(l + w);
    let nl = max(dot(n, l), 0.0); let nw = max(dot(n, w), 0.02); let nh = max(dot(n, half), 0.0);
    let a = max(rough * rough, 0.02); let a2 = a * a;
    let d = a2 / (3.14159 * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = 0.5 * a;
    let g = 0.25 / ((nl * (1.0 - k) + k) * (nw * (1.0 - k) + k));
    let f = 0.04 + 0.96 * pow(1.0 - max(dot(w, half), 0.0), 5.0);
    let sun = vec3f(2.5, 2.2, 1.75) * lit;
    var c = albedo * (sun * nl + sky(n) * open * (0.75 + 0.25 * n.z)) + sun * nl * d * g * f;
    c += sky(reflect(ray, n)) * open * 0.04 * (1.0 - rough);
    c = mix(c, sky(ray) , 1.0 - exp(-max(far - 6.0, 0.0) * 0.012));
    if (ray.z > -0.001) { c = sky(ray); }
    c = c * 1.05;
    // soft shoulder, then what a screen wants
    c = c * (c * 0.18 + 1.0) / (c * 0.55 + 0.75);
    return vec4f(pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2)), 1.0);
}
