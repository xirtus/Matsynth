// SPDX-License-Identifier: MPL-2.0
// Yarn, weave and felt. The twin of src/cloth.rs, line for line; `cloth_wgsl()` puts the list of cloths in front.
// For things that hang still or move with their own uv: nothing here knows the world.

struct ClothSpot { uv: vec2f, px: f32, seed: u32, width: f32, wear: f32 };
struct ClothLook { albedo: vec3f, height: f32, open: f32, cover: f32, rough: f32, along: vec2f, thread: i32 };
struct ClothDyes { even: vec3f, odd: vec3f, weft: vec3f };
struct ClothRaw { c: vec3f, h: f32, open: f32, cover: f32, along: vec2f, thread: i32 };
struct ClothHair { z: f32, t: f32, way: vec2f };
struct ClothYarn { c: vec3f, h: f32, lean: f32 };

const CLOTH_PI: f32 = 3.14159265;
const CLOTH_TAU: f32 = 6.2831853;

fn cloth_rol(h: u32, k: u32) -> u32 { return (h << k) | (h >> (32u - k)); }
fn cloth_mod(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }
fn cloth_div(a: i32, n: i32) -> i32 { return (a - cloth_mod(a, n)) / n; }

fn cloth_lift(b: i32, i: i32, j: i32) -> f32 {
    var up = cloth_mod(i + j, 2) == 0;
    if (b == 1) { up = cloth_mod(i + j, 4) < 2; }
    if (b == 2) { up = cloth_mod(i * 2 + j, 5) != 0; }
    return select(-1.0, 1.0, up);
}

fn cloth_dyes(c: Cloth, uv: vec2f, width: f32, seed: u32) -> ClothDyes {
    let SAND = vec3f(0.27, 0.185, 0.105);
    let BONE = vec3f(0.58, 0.50, 0.37);
    let SAFFRON = vec3f(0.46, 0.225, 0.028);
    let INDIGO = vec3f(0.022, 0.050, 0.125);
    let PINE = vec3f(0.022, 0.085, 0.040);
    let SOOT = vec3f(0.020, 0.015, 0.013);
    let a = c.warp;
    let b = c.weft;
    if (c.draft == 1) {
        let h = solid_hash(i32(seed), 5, 91);
        if (h % 5u < 2u) { return ClothDyes(a, a, b); }
        let w = select(0.65, width, width > 0.0);
        let x = abs(fract(uv.x / w) - mix(0.30, 0.70, solid_unit(cloth_rol(h, 9u)))) * w;
        let n = mix(0.018, 0.060, solid_unit(cloth_rol(h, 17u)));
        let pale = mix(SAND, BONE, solid_unit(cloth_rol(h, 23u)) * 0.6);
        if (x < n) { return ClothDyes(pale, pale, b); }
        if (x < n + 0.010) { return ClothDyes(pale, a, b); }
        return ClothDyes(a, a, b);
    }
    if (c.draft == 2) {
        let x = abs(fract(uv.x / 0.32) - 0.5) * 0.32;
        let row = i32(floor(uv.y / c.pitch.y - 0.5));
        let col = i32(floor(uv.x / c.pitch.x));
        if (x < 0.040) {
            let y = abs(fract(uv.y / 0.080) - 0.5) * 0.080;
            let d = x + y;
            let on = (d >= 0.014 && d < 0.024) || d < 0.006 || (d > 0.040 && d < 0.050);
            let k = select(SOOT, BONE, on);
            return ClothDyes(k, k, b);
        }
        if (x < 0.046) { return ClothDyes(SAFFRON, SAFFRON, b); }
        if (x < 0.074) { return ClothDyes(a, a, b); }
        if (x < 0.086) { return ClothDyes(BONE, SOOT, b); }
        if (x < 0.110) { return ClothDyes(SOOT, SOOT, b); }
        if (x < 0.116) { return ClothDyes(PINE, PINE, b); }
        if (x < 0.134) {
            let t = abs(cloth_mod(cloth_div(row, 2), 8) - 4);
            let from_ = i32(select(0.304, 0.016, fract(uv.x / 0.32) * 0.32 < 0.16) / c.pitch.x);
            let k = select(a, INDIGO, cloth_mod(col - from_, 14) < 3 * t);
            return ClothDyes(k, k, b);
        }
        return ClothDyes(a, a, b);
    }
    if (c.draft == 3) {
        let y = fract(uv.y / 0.42) * 0.42;
        var w = b;
        if (y < 0.12) { w = b; }
        else if (y < 0.13 || (y >= 0.19 && y < 0.20)) { w = BONE; }
        else if (y < 0.19) { w = INDIGO; }
        else if (y < 0.30) { w = b; }
        else if (y < 0.31 || (y >= 0.35 && y < 0.36)) { w = SOOT; }
        else if (y < 0.35) { w = SAFFRON; }
        return ClothDyes(a, a, w);
    }
    return ClothDyes(a, a, b);
}

fn cloth_strewn(q: vec2f, n: i32, r: f32, seed: i32) -> ClothHair {
    let c = floor(q);
    var best = ClothHair(-1.0, 0.0, vec2f(1.0, 0.0));
    for (var k = 0; k < 9; k++) {
        let cell = c + vec2f(f32(k % 3 - 1), f32(k / 3 - 1));
        for (var m = 0; m < n; m++) {
            let h = solid_hash(i32(cell.x), i32(cell.y), seed + m);
            let a = solid_three(h);
            let b = solid_three((h * 0x9e3779b1u) ^ (h >> 13u));
            let s = sin(b.x * CLOTH_TAU);
            let co = cos(b.x * CLOTH_TAU);
            let d = q - cell - a.xy;
            let x = d.x * co + d.y * s;
            let y = d.y * co - d.x * s;
            let k1 = (b.y - 0.5) * 2.4;
            let line_ = k1 * (x * x - 0.2) + 0.05 * sin(x * 9.0 + a.z * CLOTH_TAU);
            let slope = 2.0 * k1 * x + 0.45 * cos(x * 9.0 + a.z * CLOTH_TAU);
            let l = sqrt(1.0 + slope * slope);
            let off = abs(y - line_) / l;
            if (abs(x) < 0.95 && off < r) {
                let z = b.z + 0.10 * sqrt(1.0 - (off / r) * (off / r)) - 0.35 * abs(x);
                if (z > best.z) { best = ClothHair(max(z, 0.0), a.z, vec2f(co - s * slope, s + co * slope) / l); }
            }
        }
    }
    return best;
}

fn cloth_spun(c: Cloth, dye: vec3f, d: f32, s: f32, r: f32, r0: f32, id: i32, seed: u32, px: f32) -> ClothYarn {
    let phi = asin(clamp(d, -1.0, 1.0));
    let lot = solid_unit(solid_hash(id, i32(seed), 311));
    let slow = solid_noise(vec3f(s * 23.0, f32(id) * 3.7, 0.5));
    var col = dye * (1.0 + 0.34 * c.hand * (lot - 0.5) + 0.20 * c.hand * slow);
    var h = 0.0;
    var lean = c.twist * r0 * 1.2;
    if (c.plies > 1.5) {
        let turns = (phi / CLOTH_TAU + c.twist * s + lot) * c.plies;
        let q = fract(turns);
        let round_ = sqrt(max(1.0 - (2.0 * q - 1.0) * (2.0 * q - 1.0), 0.0));
        let k = solid_keep(2.0 * r, px);
        h += k * 0.30 * r * (round_ - 1.0);
        let ply = solid_unit(solid_hash(i32(floor(turns)) & 1, id, 17));
        col *= 1.0 + k * (0.24 * (ply - 0.5) - 0.38 * (1.0 - round_) * (1.0 - round_));
        lean = c.twist * CLOTH_TAU * r0 * 0.55;
    }
    let across = phi * r0 - lean * s;
    let own = f32(id) * 1.37 + f32(seed) * 0.31;
    let kb = solid_keep(c.fibre * 10.0, px);
    let kf = solid_keep(c.fibre * 2.6, px);
    if (kb > 0.0) {
        let n = solid_noise(vec3f(across / (c.fibre * 5.0), s / (c.fibre * 90.0), own));
        h += kb * 1.5 * c.fibre * n;
        col *= 1.0 + 0.42 * kb * n;
    }
    let w = c.fibre * 1.3;
    var odd = c.odd;
    if (kf > 0.0) {
        let n = solid_noise(vec3f(across / w, s / (c.fibre * 70.0), own + 9.0));
        h += kf * 0.9 * c.fibre * n;
        col *= 1.0 + 0.45 * kf * n;
        let pick = solid_noise(vec3f(across / (w * 1.5), s / (c.fibre * 220.0), own + 31.0));
        let t = 0.08 - 0.118 * log(max(c.odd, 1e-4));
        odd = mix(c.odd, solid_ss(t - 0.06, t + 0.06, pick), kf);
    }
    return ClothYarn(mix(col, c.fleck, odd), h, lean);
}

fn cloth_woven(c: Cloth, a: ClothSpot) -> ClothRaw {
    let pw = c.pitch.x;
    let pf = c.pitch.y;
    let rw = 0.5 * c.yarn.x;
    let rf = 0.5 * c.yarn.y;
    let bow = (rw + rf) * 0.40;
    let aw = bow * c.crimp;
    let af = bow * (1.0 - c.crimp);
    let s = f32(a.seed) * 0.713;
    let near = solid_keep(2.0 * min(pw, pf), a.px);
    let dyes = cloth_dyes(c, a.uv, a.width, a.seed);
    var top = select(0.5, 0.8, c.bind == 2);
    if (c.crimp > 0.8) { top = 0.985; } else if (c.crimp < 0.2) { top = 0.015; }
    let drift = 1.0 + 0.10 * c.hand * solid_noise(vec3f(a.uv.x * 90.0, a.uv.y * 7.0, s)) + 0.10 * c.hand * solid_noise(vec3f(a.uv.x * 6.0, a.uv.y * 60.0, s + 5.0));
    let far_ = mix(mix(mix(dyes.weft, mix(dyes.even, dyes.odd, 0.5), top), c.fleck, c.odd) * drift, c.fleck, 0.05 * c.nap);
    var out = ClothRaw(far_, 0.0, 0.80, 1.0 - 0.012 * c.gaps, select(vec2f(1.0, 0.0), vec2f(0.0, 1.0), top > 0.5), 0);
    if (near <= 0.0) { return out; }
    let u = a.uv.x;
    let v = a.uv.y;
    let loose = 0.16 * c.hand;
    var z = -1.0;
    var warp = false;
    var n = 0;
    var d = 0.0;
    var r = 0.0;
    let j = v / pf - 0.5;
    let jt = 0.5 - 0.5 * cos(CLOTH_PI * fract(j));
    for (var k = -1; k <= 1; k++) {
        let i = i32(floor(u / pw)) + k;
        let x = (f32(i) + 0.5 + loose * solid_noise(vec3f(v * 60.0, f32(i) * 5.3, s))) * pw;
        let b = mix(cloth_lift(c.bind, i, i32(floor(j))), cloth_lift(c.bind, i, i32(floor(j)) + 1), jt);
        let t = rw * (1.0 + 0.24 * c.hand * solid_noise(vec3f(v * 38.0, f32(i) * 2.9, s + 3.0))) * (1.0 + 0.42 * b * c.crimp);
        let e = (u - x) / t;
        if (abs(e) < 1.0) {
            let h = aw * b + rw * 0.75 * sqrt(1.0 - e * e);
            if (h > z) { z = h; warp = true; n = i; d = e; r = t; }
        }
    }
    let i = u / pw - 0.5;
    let it = 0.5 - 0.5 * cos(CLOTH_PI * fract(i));
    for (var k = -1; k <= 1; k++) {
        let m = i32(floor(v / pf)) + k;
        let y = (f32(m) + 0.5 + loose * solid_noise(vec3f(u * 60.0, f32(m) * 4.1, s + 7.0))) * pf;
        let b = mix(cloth_lift(c.bind, i32(floor(i)), m), cloth_lift(c.bind, i32(floor(i)) + 1, m), it);
        let t = rf * (1.0 + 0.24 * c.hand * solid_noise(vec3f(u * 38.0, f32(m) * 3.3, s + 11.0))) * (1.0 - 0.42 * b * (1.0 - c.crimp));
        let e = (v - y) / t;
        if (abs(e) < 1.0) {
            let h = -af * b + rf * 0.75 * sqrt(1.0 - e * e);
            if (h > z) { z = h; warp = false; n = m; d = e; r = t; }
        }
    }
    if (z <= -1.0) { return ClothRaw(far_, -(rw + rf), 0.3, 1.0 - near, out.along, 0); }
    let dye = select(dyes.weft, select(dyes.odd, dyes.even, cloth_mod(n, 2) == 0), warp);
    let id = select(-1 - n, n, warp);
    let yarn = cloth_spun(c, dye, d, select(u, v, warp), r, select(rf, rw, warp), id, a.seed, a.px);
    let crest = max(aw, af) + 0.75 * max(rw, rf);
    let deep = clamp((crest - z) / (1.9 * bow + 0.2 * rw), 0.0, 1.0);
    let open_ = (1.0 - 0.80 * pow(deep, 1.4)) * (1.0 - 0.35 * d * d * d * d);
    let l = sqrt(1.0 + yarn.lean * yarn.lean);
    let g = solid_hash(i32(floor(i)), i32(floor(j)), 71 + i32(a.seed));
    var cover = 1.0;
    if (solid_unit(g) < c.gaps) {
        let q = vec2f(fract(i) - 0.5, (fract(j) - 0.5) * pf / pw);
        let e = length(q * vec2f(1.9, 0.8)) + 0.06 * solid_noise(vec3f(u * 9000.0, v * 9000.0, 1.0));
        cover = solid_ss(0.10, 0.18 + 0.5 * a.px / pw, e / (0.6 + solid_unit(cloth_rol(g, 13u))));
    }
    out.c = mix(far_, yarn.c, near);
    out.h = near * (z + yarn.h);
    out.open = mix(out.open, open_, near);
    out.cover = mix(out.cover, cover, near);
    out.along = select(vec2f(1.0, yarn.lean), vec2f(yarn.lean, 1.0), warp) / l;
    out.thread = id;
    return out;
}

fn cloth_felted(c: Cloth, a: ClothSpot) -> ClothRaw {
    let u = a.uv.x;
    let v = a.uv.y;
    let s = f32(a.seed) * 0.713;
    let w = vec3f(u * 55.0, v * 55.0, s);
    let q = vec3f(u * 28.0 + 0.9 * solid_noise(w), v * 28.0 + 0.9 * solid_noise(w + vec3f(5.0, 9.0, 0.0)), s + 2.0);
    let cloud = solid_ss(-0.55, 0.65, solid_fbm(q));
    let lump = solid_noise(vec3f(u * 260.0, v * 260.0, s + 4.0)) * solid_keep(0.004, a.px);
    let lay = 0.00040 * solid_noise(vec3f(u * 90.0, v * 90.0, s + 6.0)) + 0.00026 * lump;
    var base = mix(c.weft, c.warp, cloud);
    var out = ClothRaw(mix(base, c.fleck, c.odd * 0.6), lay, 0.88, 1.0, vec2f(0.7071, 0.7071), 0);
    for (var l = 0; l < 2; l++) {
        let cell = array<f32, 2>(0.015, 0.0065)[l];
        let r = array<f32, 2>(0.00065, 0.00024)[l];
        let kl = solid_keep(r * 3.0, a.px);
        if (kl > 0.0) {
            let p = vec2f((u + 0.0016 * solid_noise(vec3f(u * 210.0, v * 210.0, s + 12.0))) / cell + s, (v + 0.0016 * solid_noise(vec3f(u * 210.0, v * 210.0, s + 17.0))) / cell - s);
            let f = cloth_strewn(p, 8 + l, r / cell, 400 + 50 * l);
            let up = select(0.0, min(f.z, 1.0), f.z >= 0.0);
            let tone = select(0.82, 0.86 + 0.24 * f.t, f.z >= 0.0);
            base *= 1.0 + kl * (tone - 0.96);
            out.c *= 1.0 + kl * (tone - 0.96);
            out.h += kl * r * array<f32, 2>(0.16, 0.34)[l] * (up - 0.5);
            out.open += kl * (0.10 * up - 0.07);
        }
    }
    let pit = out.open;
    let k = solid_keep(c.fibre * 5.0, a.px);
    let kb = solid_keep(c.fibre * 22.0, a.px);
    if (kb > 0.0) {
        let n = solid_noise(vec3f(q.xy * 60.0, s + 8.0)) + 0.6 * solid_noise(vec3f(u * 2900.0, v * 2900.0, s));
        out.c *= 1.0 + 0.16 * kb * n;
        out.h += 0.00006 * kb * n;
    }
    if (k > 0.0) {
        var deep = base * 0.72;
        var h = -2.0 * c.fibre;
        var open_ = 0.55;
        var dir = out.along;
        for (var l = 0; l < 3; l++) {
            let cell = c.pitch.x * array<f32, 3>(0.42, 0.6, 0.95)[l];
            let turn = array<f32, 3>(0.0, 0.9, 2.1)[l];
            let sn = sin(turn);
            let co = cos(turn);
            let p = vec2f((u * co - v * sn) / cell + s, (u * sn + v * co) / cell - s);
            let f = cloth_strewn(p, 9 - l, 0.75 * c.fibre / cell, 1000 * l + 13);
            if (f.z >= 0.0) {
                deep = select(base * (0.8 + 0.5 * f.t), c.fleck, f.t < c.odd);
                h = c.fibre * (f32(l) * 1.6 + 2.4 * f.z);
                open_ = 0.62 + 0.19 * f32(l);
                dir = vec2f(f.way.x * co + f.way.y * sn, f.way.y * co - f.way.x * sn);
            }
        }
        out.c = mix(out.c, deep, k);
        out.h += k * h;
        out.open = mix(pit, open_ * pit / 0.88, k);
        out.along = dir;
    }
    return out;
}

fn cloth_look(kind: u32, spot: ClothSpot) -> ClothLook {
    var a = spot;
    a.seed = spot.seed & 1023u;
    let c = cloth_kind(kind);
    var r: ClothRaw;
    if (c.felt) { r = cloth_felted(c, a); } else { r = cloth_woven(c, a); }
    if (!c.felt && c.nap > 0.0) {
        let w = max(c.fibre, 0.00003);
        let k = solid_keep(w * 4.0, a.px);
        if (k > 0.0) {
            let f = cloth_strewn(a.uv / 0.0042, i32(1.0 + 6.0 * c.nap), 0.4 * w / 0.0042, 77 + i32(a.seed));
            if (f.z >= 0.0) {
                r.c = mix(r.c, select(r.c * (1.0 + 0.9 * f.t), mix(r.c, c.fleck, 0.7), f.t < c.odd), k);
                r.h = mix(r.h, max(r.h, 0.35 * (c.yarn.x + c.yarn.y) * 0.35) + w, k);
                r.open = mix(r.open, 1.0, k);
                r.cover = max(r.cover, k);
                r.along = f.way;
            }
        }
    }
    if (a.wear > 0.0) {
        let t = a.wear * solid_ss(0.4, 1.0, r.open);
        let grey = (r.c.x + r.c.y + r.c.z) / 3.0;
        r.c = mix(r.c, (r.c + grey + 0.05) * 0.62, 0.6 * t);
        r.h *= 1.0 - 0.35 * a.wear;
    }
    let rough = 0.92 - select(0.0, 0.25 * (1.0 - c.nap), c.sheen < 0.05);
    return ClothLook(clamp(r.c, vec3f(0.0), vec3f(1.0)), r.h, r.open, clamp(r.cover, 0.0, 1.0), rough, r.along, r.thread);
}

// The slope of the relief at a spot, by differences: up to four more looks, so ask only where the relief can be seen.
fn cloth_normal(kind: u32, a: ClothSpot) -> vec3f {
    let e = max(0.5 * a.px, 0.25 * cloth_kind(kind).fibre);
    var b = a;
    b.uv = a.uv + vec2f(e, 0.0); let x1 = cloth_look(kind, b).height;
    b.uv = a.uv - vec2f(e, 0.0); let x0 = cloth_look(kind, b).height;
    b.uv = a.uv + vec2f(0.0, e); let y1 = cloth_look(kind, b).height;
    b.uv = a.uv - vec2f(0.0, e); let y0 = cloth_look(kind, b).height;
    return normalize(vec3f(-(x1 - x0) / (2.0 * e), -(y1 - y0) / (2.0 * e), 1.0));
}
