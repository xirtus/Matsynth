// SPDX-License-Identifier: MPL-2.0
//! Cloth made the way cloth is made: fibres twisted into plies, plies into yarn, yarn crossed on a
//! loom; or fibres matted into felt.
//!
//! [`look`] is the cloth itself at any distance: height, colour, the lie of its fibres, and the
//! holes light comes through. The pattern lives in the crossings, so a stripe ends on a thread and
//! never inside one. Detail fades to its own average before it gets finer than the pixels. Hairs
//! that leave the surface are real strands and live in [`crate::strand`].
use crate::solid::{add, fbm3, hash, keep, lerp, mix, mul, noise, ss, three, unit};
use std::f32::consts::{PI, TAU};

type V = [f32; 3];
type P = [f32; 2];

/// Which warps pass over which wefts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bind {
    /// Over one, under one.
    Plain = 0,
    /// Over two, under two, stepping sideways: diagonal ribs.
    Twill = 1,
    /// Over four, under one: smooth.
    Satin = 2,
}

/// The coloured drawing, thread by thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draft {
    /// One colour each way.
    Solid = 0,
    /// Black tent strip: undyed dark hair, a few pale warp stripes, stitched selvedges.
    Tent = 1,
    /// Bedouin band weave: warp stripes in five dyes, with bars and teeth picked out in pairs of warps.
    Sadu = 2,
    /// Broad stripes across the piece, as in a flat-woven rug.
    Bands = 3,
}

/// A cloth: how it is made and what it is made of. Lengths in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cloth {
    /// How the threads cross.
    pub bind: Bind,
    /// The drawing.
    pub draft: Draft,
    /// Matted fibre and no threads at all: felt.
    pub felt: bool,
    /// Between neighbouring warps, and neighbouring wefts.
    pub pitch: P,
    /// Thickness of the warp yarn and the weft yarn.
    pub yarn: P,
    /// Share of the bending the warp does: 1 = straight weft hidden under the warps (warp-faced),
    /// 0 = the other way about.
    pub crimp: f32,
    /// Plies to a yarn (1 = single), and turns to the metre.
    pub plies: f32,
    /// Turns of the plies round each other to the metre.
    pub twist: f32,
    /// Unevenness of the spinning, 0 mill yarn to 1 hand spindle.
    pub hand: f32,
    /// Thickness of a fibre.
    pub fibre: f32,
    /// Hairs lying loose over the surface, 0 to 1.
    pub nap: f32,
    /// Share of the crossings with a pinhole.
    pub gaps: f32,
    /// Linear colours of the warp, the weft and the odd fibre among them.
    pub dye: [V; 3],
    /// How many fibres have that odd colour.
    pub odd: f32,
    /// Strength of the pale edge that short hairs give, seen along the cloth.
    pub sheen: f32,
    /// Share of the light that falls on it and comes out behind.
    pub through: f32,
}

const BASE: Cloth = Cloth { bind: Bind::Plain, draft: Draft::Solid, felt: false, pitch: [0.0005, 0.0005], yarn: [0.00042, 0.00042], crimp: 0.5, plies: 1.0, twist: 700.0, hand: 0.3, fibre: 0.00002, nap: 0.1, gaps: 0.0, dye: [[0.55, 0.50, 0.40]; 3], odd: 0.0, sheen: 0.10, through: 0.15 };

/// Cloths ready to use. The order is the number the shader knows them by: add at the end only.
pub const CLOTHS: [(&str, Cloth); 9] = [
    // Roof and walls of a Bedouin tent: two-ply goat hair off the spindle, so close in the warp that
    // the weft cannot be seen.
    ("goat hair", Cloth { draft: Draft::Tent, pitch: [0.00165, 0.0036], yarn: [0.0021, 0.0019], crimp: 1.0, plies: 2.0, twist: 150.0, hand: 0.9, fibre: 0.00008, nap: 0.55, gaps: 0.012, dye: [[0.030, 0.022, 0.017], [0.026, 0.019, 0.015], [0.30, 0.24, 0.17]], odd: 0.07, sheen: 0.10, through: 0.035, ..BASE }),
    ("sadu", Cloth { draft: Draft::Sadu, pitch: [0.0013, 0.0032], yarn: [0.00165, 0.0015], crimp: 1.0, plies: 2.0, twist: 230.0, hand: 0.6, fibre: 0.000032, nap: 0.35, dye: [[0.27, 0.022, 0.018], [0.05, 0.035, 0.028], [0.55, 0.40, 0.30]], odd: 0.03, sheen: 0.22, through: 0.04, ..BASE }),
    // The other way about: the wefts are beaten down until the warp is gone.
    ("kilim", Cloth { draft: Draft::Bands, pitch: [0.0034, 0.0012], yarn: [0.0015, 0.0016], crimp: 0.0, plies: 2.0, twist: 260.0, hand: 0.6, fibre: 0.00003, nap: 0.3, dye: [[0.45, 0.38, 0.27], [0.27, 0.030, 0.022], [0.5, 0.36, 0.27]], odd: 0.03, sheen: 0.22, through: 0.04, ..BASE }),
    ("linen", Cloth { pitch: [0.00062, 0.00066], yarn: [0.00052, 0.00054], hand: 0.7, nap: 0.12, gaps: 0.0, dye: [[0.52, 0.45, 0.33], [0.55, 0.48, 0.36], [0.40, 0.33, 0.22]], odd: 0.05, sheen: 0.05, through: 0.22, ..BASE }),
    ("canvas", Cloth { pitch: [0.00095, 0.0011], yarn: [0.00098, 0.00098], plies: 2.0, twist: 420.0, hand: 0.25, nap: 0.1, dye: [[0.62, 0.56, 0.45], [0.60, 0.54, 0.43], [0.45, 0.38, 0.28]], odd: 0.02, sheen: 0.06, through: 0.16, ..BASE }),
    ("wool twill", Cloth { bind: Bind::Twill, pitch: [0.0009, 0.00095], yarn: [0.00095, 0.00095], twist: 480.0, hand: 0.35, fibre: 0.000025, nap: 0.8, dye: [[0.055, 0.060, 0.075], [0.20, 0.20, 0.21], [0.38, 0.36, 0.33]], odd: 0.06, sheen: 0.30, through: 0.05, ..BASE }),
    ("felt", Cloth { felt: true, pitch: [0.004, 0.004], fibre: 0.00003, nap: 1.0, dye: [[0.36, 0.30, 0.22], [0.22, 0.17, 0.12], [0.62, 0.55, 0.44]], odd: 0.18, sheen: 0.35, through: 0.03, ..BASE }),
    ("sateen", Cloth { bind: Bind::Satin, pitch: [0.00028, 0.0004], yarn: [0.00031, 0.00031], twist: 900.0, hand: 0.05, nap: 0.0, dye: [[0.42, 0.035, 0.055], [0.38, 0.03, 0.05], [0.5, 0.06, 0.08]], sheen: 0.04, through: 0.08, ..BASE }),
    // Coarse hopsack of a car seat of the seventies and eighties: thick pale yarns over dark ones.
    ("seat cloth", Cloth { pitch: [0.0024, 0.0021], yarn: [0.0024, 0.0022], crimp: 0.45, plies: 2.0, twist: 190.0, hand: 0.35, fibre: 0.00003, nap: 0.30, dye: [[0.055, 0.075, 0.115], [0.16, 0.20, 0.27], [0.30, 0.34, 0.40]], odd: 0.05, sheen: 0.12, through: 0.02, ..BASE }),
];

/// A cloth by name.
pub fn cloth(name: &str) -> Option<Cloth> {
    CLOTHS.iter().find(|c| c.0 == name).map(|c| c.1)
}

/// Where one looks. `uv` in metres: x across the piece (along the weft), y along the warp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Place on the cloth.
    pub uv: P,
    /// Width of a pixel there.
    pub px: f32,
    /// Number of the piece.
    pub seed: u32,
    /// Width of the piece from selvedge to selvedge, for drafts that know it; 0 = endless.
    pub width: f32,
    /// Trodden and rubbed: 0 new, 1 threadbare.
    pub wear: f32,
}
impl Default for Spot {
    fn default() -> Self {
        Self { uv: [0.0; 2], px: 0.0001, seed: 1, width: 0.0, wear: 0.0 }
    }
}

/// What is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weft {
    /// Linear colour, without any shadow in it.
    pub albedo: V,
    /// Height over the middle of the cloth.
    pub height: f32,
    /// How open to the sky, 0 to 1: the gaps between threads are dark.
    pub open: f32,
    /// 1 cloth, 0 a hole.
    pub cover: f32,
    /// Roughness, grown by the relief too fine to see.
    pub rough: f32,
    /// The way the fibres lie, a unit vector over `uv`.
    pub along: P,
    /// Which thread, for picking: warps count up from 0, wefts down from -1; 0 for felt.
    pub thread: i32,
}

fn lift(b: Bind, i: i32, j: i32) -> f32 {
    let up = match b {
        Bind::Plain => (i + j).rem_euclid(2) == 0,
        Bind::Twill => (i + j).rem_euclid(4) < 2,
        Bind::Satin => (i * 2 + j).rem_euclid(5) != 0,
    };
    if up { 1.0 } else { -1.0 }
}
/// How often the warp is on top.
fn face(b: Bind) -> f32 {
    match b {
        Bind::Satin => 0.8,
        _ => 0.5,
    }
}

const SAND: V = [0.27, 0.185, 0.105];
const BONE: V = [0.58, 0.50, 0.37];
const SAFFRON: V = [0.46, 0.225, 0.028];
const INDIGO: V = [0.022, 0.050, 0.125];
const PINE: V = [0.022, 0.085, 0.040];
const SOOT: V = [0.020, 0.015, 0.013];

/// Colours of the even warps, the odd warps and the wefts at a place, before the spinning.
pub(crate) fn dyes(c: &Cloth, uv: P, width: f32, seed: u32) -> [V; 3] {
    let [a, b, _] = c.dye;
    match c.draft {
        Draft::Solid => [a, a, b],
        Draft::Tent => {
            // most strips are plain; some carry a pair of pale stripes with checked edges
            let h = hash(seed as i32, 5, 91);
            if h % 5 < 2 {
                return [a, a, b];
            }
            let w = if width > 0.0 { width } else { 0.65 };
            let x = (uv[0].rem_euclid(w) / w - lerp(0.30, 0.70, unit(h.rotate_left(9)))).abs() * w;
            let n = lerp(0.018, 0.060, unit(h.rotate_left(17)));
            let pale = mix(SAND, BONE, unit(h.rotate_left(23)) * 0.6);
            if x < n { [pale, pale, b] } else if x < n + 0.010 { [pale, a, b] } else { [a, a, b] }
        }
        Draft::Sadu => {
            // bands across the width, mirrored about the middle, a repeat every 32 cm
            let x = ((uv[0] / 0.32).rem_euclid(1.0) - 0.5).abs() * 0.32;
            let row = (uv[1] / c.pitch[1] - 0.5).floor() as i32;
            let col = (uv[0] / c.pitch[0]).floor() as i32;
            // in the middle, lozenges drawn by swapping pairs of warps
            if x < 0.040 {
                let y = ((uv[1] / 0.080).rem_euclid(1.0) - 0.5).abs() * 0.080;
                let d = x + y;
                let on = (0.014..0.024).contains(&d) || d < 0.006 || (d > 0.040 && d < 0.050);
                return if on { [BONE, BONE, b] } else { [SOOT, SOOT, b] };
            }
            if x < 0.046 {
                return [SAFFRON, SAFFRON, b];
            }
            if x < 0.074 {
                return [a, a, b];
            }
            if x < 0.086 {
                // bars: one shed one colour, the other shed the other
                return [BONE, SOOT, b];
            }
            if x < 0.110 {
                return [SOOT, SOOT, b];
            }
            if x < 0.116 {
                return [PINE, PINE, b];
            }
            if x < 0.134 {
                // teeth, eight picks deep
                let t = (row.div_euclid(2)).rem_euclid(8);
                let t = (t - 4).abs();
                return if (col - ((if uv[0].rem_euclid(0.32) < 0.16 { 0.016 } else { 0.304 }) / c.pitch[0]) as i32).rem_euclid(14) < 3 * t { [INDIGO, INDIGO, b] } else { [a, a, b] };
            }
            [a, a, b]
        }
        Draft::Bands => {
            let y = (uv[1] / 0.42).rem_euclid(1.0) * 0.42;
            let w = if y < 0.12 {
                b
            } else if y < 0.13 || (0.19..0.20).contains(&y) {
                BONE
            } else if y < 0.19 {
                INDIGO
            } else if y < 0.30 {
                b
            } else if y < 0.31 || (0.35..0.36).contains(&y) {
                SOOT
            } else if y < 0.35 {
                SAFFRON
            } else {
                b
            };
            [a, a, w]
        }
    }
}

/// Bent hairs strewn over a cell: height of the topmost, 0 to 1 (-1 none), its random number,
/// the way it lies, and how far from its middle line. `r` is half a hair in cells.
fn strewn(q: P, n: i32, r: f32, seed: i32) -> (f32, f32, P) {
    let c = q.map(|v| v.floor());
    let mut best = (-1.0f32, 0.0f32, [1.0f32, 0.0]);
    for k in 0..9 {
        let cell = [c[0] + (k % 3 - 1) as f32, c[1] + (k / 3 - 1) as f32];
        for m in 0..n {
            let h = hash(cell[0] as i32, cell[1] as i32, seed + m);
            let [a, b, t] = three(h);
            let [turn, bend, up] = three(h.wrapping_mul(0x9e37_79b1) ^ (h >> 13));
            let (s, co) = (turn * TAU).sin_cos();
            let d = [q[0] - cell[0] - a, q[1] - cell[1] - b];
            let x = d[0] * co + d[1] * s;
            let y = d[1] * co - d[0] * s;
            // a curl, with a finer crimp on it
            let k1 = (bend - 0.5) * 2.4;
            let line = k1 * (x * x - 0.2) + 0.05 * (x * 9.0 + t * TAU).sin();
            let slope = 2.0 * k1 * x + 0.45 * (x * 9.0 + t * TAU).cos();
            let off = (y - line).abs() / (1.0 + slope * slope).sqrt();
            if x.abs() < 0.95 && off < r {
                let z = up + 0.10 * (1.0 - (off / r).powi(2)).sqrt() - 0.35 * x.abs();
                if z > best.0 {
                    let l = (1.0 + slope * slope).sqrt();
                    best = (z.max(0.0), t, [(co - s * slope) / l, (s + co * slope) / l]);
                }
            }
        }
    }
    best
}

struct Raw {
    c: V,
    h: f32,
    open: f32,
    cover: f32,
    along: P,
    thread: i32,
}

/// One yarn lying along `s` metres, `d` from -1 to 1 across it, `r` its half thickness here and `r0` as spun. Gives the
/// colour, the relief of the plies and hairs (m), and the slope of the hairs against the yarn.
#[allow(clippy::too_many_arguments)]
fn spun(c: &Cloth, dye: V, d: f32, s: f32, r: f32, r0: f32, id: i32, seed: u32, px: f32) -> (V, f32, f32) {
    let phi = d.clamp(-1.0, 1.0).asin();
    let lot = unit(hash(id, seed as i32, 311));
    let slow = noise([s * 23.0, id as f32 * 3.7, 0.5]);
    let mut col = mul(dye, 1.0 + 0.34 * c.hand * (lot - 0.5) + 0.20 * c.hand * slow);
    let mut h = 0.0;
    let mut lean = c.twist * r0 * 1.2;
    if c.plies > 1.5 {
        let turns = (phi / TAU + c.twist * s + lot) * c.plies;
        let q = turns - turns.floor();
        let round = (1.0 - (2.0 * q - 1.0).powi(2)).max(0.0).sqrt();
        let k = keep(2.0 * r, px);
        h += k * 0.30 * r * (round - 1.0);
        let ply = unit(hash(turns.floor() as i32 & 1, id, 17));
        col = mul(col, 1.0 + k * (0.24 * (ply - 0.5) - 0.38 * (1.0 - round).powi(2)));
        lean = c.twist * TAU * r0 * 0.55;
    }
    // hairs, almost along the yarn; coarse bundles first
    let across = phi * r0 - lean * s;
    let own = id as f32 * 1.37 + seed as f32 * 0.31;
    let kb = keep(c.fibre * 10.0, px);
    let kf = keep(c.fibre * 2.6, px);
    if kb > 0.0 {
        let n = noise([across / (c.fibre * 5.0), s / (c.fibre * 90.0), own]);
        h += kb * 1.5 * c.fibre * n;
        col = mul(col, 1.0 + 0.42 * kb * n);
    }
    let w = c.fibre * 1.3;
    let odd = if kf > 0.0 {
        let n = noise([across / w, s / (c.fibre * 70.0), own + 9.0]);
        h += kf * 0.9 * c.fibre * n;
        col = mul(col, 1.0 + 0.45 * kf * n);
        let pick = noise([across / (w * 1.5), s / (c.fibre * 220.0), own + 31.0]);
        let t = 0.08 - 0.118 * c.odd.max(1e-4).ln(); // so much of the noise lies above
        lerp(c.odd, ss(t - 0.06, t + 0.06, pick), kf)
    } else {
        c.odd
    };
    (mix(col, c.dye[2], odd), h, lean)
}

fn woven(c: &Cloth, a: &Spot) -> Raw {
    let [pw, pf] = c.pitch;
    let (rw, rf) = (0.5 * c.yarn[0], 0.5 * c.yarn[1]);
    let bow = (rw + rf) * 0.40;
    let (aw, af) = (bow * c.crimp, bow * (1.0 - c.crimp));
    let s = a.seed as f32 * 0.713;
    let near = keep(2.0 * pw.min(pf), a.px);
    let [even, odd, weft] = dyes(c, a.uv, a.width, a.seed);
    // the average, for afar: what the face shows of each
    let top = if c.crimp > 0.8 { 0.985 } else if c.crimp < 0.2 { 0.015 } else { face(c.bind) };
    let drift = 1.0 + 0.10 * c.hand * noise([a.uv[0] * 90.0, a.uv[1] * 7.0, s]) + 0.10 * c.hand * noise([a.uv[0] * 6.0, a.uv[1] * 60.0, s + 5.0]);
    let far = mix(mul(mix(mix(weft, mix(even, odd, 0.5), top), c.dye[2], c.odd), drift), c.dye[2], 0.05 * c.nap);
    let warpwise = top > 0.5;
    let mut out = Raw { c: far, h: 0.0, open: 0.80, cover: 1.0 - 0.012 * c.gaps, along: if warpwise { [0.0, 1.0] } else { [1.0, 0.0] }, thread: 0 };
    if near <= 0.0 {
        return out;
    }
    let (u, v) = (a.uv[0], a.uv[1]);
    let loose = 0.16 * c.hand;
    let mut z = -1.0f32;
    let mut hit = (false, 0i32, 0.0f32, 0.0f32); // warp?, number, across, half thickness
    let i0 = (u / pw).floor() as i32;
    for k in -1..=1 {
        let i = i0 + k;
        let x = (i as f32 + 0.5 + loose * noise([v * 60.0, i as f32 * 5.3, s])) * pw;
        let r = rw * (1.0 + 0.24 * c.hand * noise([v * 38.0, i as f32 * 2.9, s + 3.0]));
        let j = v / pf - 0.5;
        let j0 = j.floor();
        let t = 0.5 - 0.5 * (PI * (j - j0)).cos();
        let b = lerp(lift(c.bind, i, j0 as i32), lift(c.bind, i, j0 as i32 + 1), t);
        // beaten tight, a thread spreads over the one it crosses and is squeezed where it dives
        let r = r * (1.0 + 0.42 * b * c.crimp);
        let d = (u - x) / r;
        if d.abs() < 1.0 {
            let h = aw * b + rw * 0.75 * (1.0 - d * d).sqrt();
            if h > z {
                z = h;
                hit = (true, i, d, r);
            }
        }
    }
    let j0 = (v / pf).floor() as i32;
    for k in -1..=1 {
        let j = j0 + k;
        let y = (j as f32 + 0.5 + loose * noise([u * 60.0, j as f32 * 4.1, s + 7.0])) * pf;
        let r = rf * (1.0 + 0.24 * c.hand * noise([u * 38.0, j as f32 * 3.3, s + 11.0]));
        let i = u / pw - 0.5;
        let i0 = i.floor();
        let t = 0.5 - 0.5 * (PI * (i - i0)).cos();
        let b = lerp(lift(c.bind, i0 as i32, j), lift(c.bind, i0 as i32 + 1, j), t);
        let r = r * (1.0 - 0.42 * b * (1.0 - c.crimp));
        let d = (v - y) / r;
        if d.abs() < 1.0 {
            let h = -af * b + rf * 0.75 * (1.0 - d * d).sqrt();
            if h > z {
                z = h;
                hit = (false, j, d, r);
            }
        }
    }
    if z <= -1.0 {
        // between the threads
        return Raw { c: far, h: -(rw + rf), open: 0.3, cover: 1.0 - near, along: out.along, thread: 0 };
    }
    let (warp, n, d, r) = hit;
    let dye = if warp { if n.rem_euclid(2) == 0 { even } else { odd } } else { weft };
    let (sc, id) = if warp { (v, n) } else { (u, -1 - n) };
    let (col, fine, lean) = spun(c, dye, d, sc, r, if warp { rw } else { rf }, id, a.seed, a.px);
    // depth below the crests
    let crest = aw.max(af) + 0.75 * rw.max(rf);
    let deep = ((crest - z) / (1.9 * bow + 0.2 * rw)).clamp(0.0, 1.0);
    let open = (1.0 - 0.80 * deep.powf(1.4)) * (1.0 - 0.35 * d.abs().powi(4));
    let l = (1.0 + lean * lean).sqrt();
    let along = if warp { [lean / l, 1.0 / l] } else { [1.0 / l, lean / l] };
    // a pinhole where two warps part over the bend of the weft
    let g = hash((u / pw - 0.5).floor() as i32, (v / pf - 0.5).floor() as i32, 71 + a.seed as i32);
    let mut cover = 1.0;
    if unit(g) < c.gaps {
        let q = [(u / pw - 0.5).rem_euclid(1.0) - 0.5, ((v / pf - 0.5).rem_euclid(1.0) - 0.5) * pf / pw];
        let e = (q[0] * 1.9).hypot(q[1] * 0.8) + 0.06 * noise([u * 9000.0, v * 9000.0, 1.0]);
        cover = ss(0.10, 0.18 + 0.5 * a.px / pw, e / (0.6 + unit(g.rotate_left(13))));
    }
    out.c = mix(far, col, near);
    out.h = near * (z + fine);
    out.open = lerp(out.open, open, near);
    out.cover = lerp(out.cover, cover, near);
    out.along = along;
    out.thread = id;
    out
}

fn felted(c: &Cloth, a: &Spot) -> Raw {
    let (u, v) = (a.uv[0], a.uv[1]);
    let s = a.seed as f32 * 0.713;
    // clouds of the wool as it was carded, pulled and swirled by the wetting
    let w = [u * 55.0, v * 55.0, s];
    let q = [u * 28.0 + 0.9 * noise(w), v * 28.0 + 0.9 * noise(add(w, [5.0, 9.0, 0.0])), s + 2.0];
    let cloud = ss(-0.55, 0.65, fbm3(q));
    let lump = noise([u * 260.0, v * 260.0, s + 4.0]) * keep(0.004, a.px);
    let lay = 0.00040 * noise([u * 90.0, v * 90.0, s + 6.0]) + 0.00026 * lump;
    let base = mix(c.dye[1], c.dye[0], cloud);
    let far = mix(base, c.dye[2], c.odd * 0.6);
    let mut out = Raw { c: far, h: lay, open: 0.88, cover: 1.0, along: [std::f32::consts::FRAC_1_SQRT_2; 2], thread: 0 };
    let mut base = base;
    // The hairs mat in locks: wisps a finger's breadth long that swirl, cross and sink into each
    // other, small ones over large ones, with dark pits between.
    for l in 0..2 {
        let cell = [0.015, 0.0065][l];
        let r = [0.00065, 0.00024][l];
        let kl = keep(r * 3.0, a.px);
        if kl > 0.0 {
            let p = [(u + 0.0016 * noise([u * 210.0, v * 210.0, s + 12.0])) / cell + s, (v + 0.0016 * noise([u * 210.0, v * 210.0, s + 17.0])) / cell - s];
            let (z, t, _) = strewn(p, [8, 9][l], r / cell, 400 + 50 * l as i32);
            let up = if z >= 0.0 { z.min(1.0) } else { 0.0 };
            let tone = if z >= 0.0 { 0.86 + 0.24 * t } else { 0.82 };
            base = mul(base, 1.0 + kl * (tone - 0.96));
            out.c = mul(out.c, 1.0 + kl * (tone - 0.96));
            out.h += kl * r * [0.16, 0.34][l] * (up - 0.5);
            out.open += kl * (0.10 * up - 0.07);
        }
    }
    let pit = out.open;
    let k = keep(c.fibre * 5.0, a.px);
    let kb = keep(c.fibre * 22.0, a.px);
    if kb > 0.0 {
        let n = noise([q[0] * 60.0, q[1] * 60.0, s + 8.0]) + 0.6 * noise([u * 2900.0, v * 2900.0, s]);
        out.c = mul(out.c, 1.0 + 0.16 * kb * n);
        out.h += 0.00006 * kb * n;
    }
    if k > 0.0 {
        // three lays of single hairs, the deep ones darker
        let mut deep = mul(base, 0.72);
        let mut h = -2.0 * c.fibre;
        let mut open = 0.55;
        let mut dir = out.along;
        for l in 0..3 {
            let cell = c.pitch[0] * [0.42, 0.6, 0.95][l];
            let turn = [0.0f32, 0.9, 2.1][l];
            let (sn, co) = turn.sin_cos();
            let p = [(u * co - v * sn) / cell + s, (u * sn + v * co) / cell - s];
            let (z, t, way) = strewn(p, [9, 8, 7][l], 0.75 * c.fibre / cell, 1000 * l as i32 + 13);
            if z >= 0.0 {
                let tone = if t < c.odd { c.dye[2] } else { mul(base, 0.8 + 0.5 * t) };
                deep = tone;
                h = c.fibre * (l as f32 * 1.6 + 2.4 * z);
                open = 0.62 + 0.19 * l as f32;
                dir = [way[0] * co + way[1] * sn, way[1] * co - way[0] * sn];
            }
        }
        out.c = mix(out.c, deep, k);
        out.h += k * h;
        out.open = lerp(pit, open * pit / 0.88, k);
        out.along = dir;
    }
    out
}

/// The cloth at a spot.
pub fn look(c: &Cloth, a: &Spot) -> Weft {
    // a big number would swallow the fractions of the noise
    let a = &Spot { seed: a.seed & 1023, ..*a };
    let mut r = if c.felt { felted(c, a) } else { woven(c, a) };
    // hairs lying loose over the weave
    if !c.felt && c.nap > 0.0 {
        let w = c.fibre.max(0.00003);
        let k = keep(w * 4.0, a.px);
        if k > 0.0 {
            let cell = 0.0042;
            let (z, t, way) = strewn([a.uv[0] / cell, a.uv[1] / cell], (1.0 + 6.0 * c.nap) as i32, 0.4 * w / cell, 77 + a.seed as i32);
            if z >= 0.0 {
                let tone = if t < c.odd { mix(r.c, c.dye[2], 0.7) } else { mul(r.c, 1.0 + 0.9 * t) };
                r.c = mix(r.c, tone, k);
                r.h = lerp(r.h, r.h.max(0.35 * (c.yarn[0] + c.yarn[1]) * 0.35) + w, k);
                r.open = lerp(r.open, 1.0, k);
                r.cover = r.cover.max(k);
                r.along = way;
            }
        }
    }
    if a.wear > 0.0 {
        // rubbed paler and flatter on the crests
        let t = a.wear * ss(0.4, 1.0, r.open);
        let grey = (r.c[0] + r.c[1] + r.c[2]) / 3.0;
        r.c = mix(r.c, mul(add(r.c, [grey + 0.05; 3]), 0.62), 0.6 * t);
        r.h *= 1.0 - 0.35 * a.wear;
    }
    Weft { albedo: r.c.map(|v| v.clamp(0.0, 1.0)), height: r.h, open: r.open, cover: r.cover.clamp(0.0, 1.0), rough: 0.92 - 0.25 * (1.0 - c.nap) * (c.sheen < 0.05) as u32 as f32, along: r.along, thread: r.thread }
}

/// The normal of the cloth's own relief in `uv`-space (x across, y along the warp, z out), by differences a pixel wide.
pub fn normal(c: &Cloth, a: &Spot) -> V {
    let e = (0.5 * a.px).max(0.25 * c.fibre);
    let at = |du: f32, dv: f32| look(c, &Spot { uv: [a.uv[0] + du, a.uv[1] + dv], ..*a }).height;
    let g = [(at(e, 0.0) - at(-e, 0.0)) / (2.0 * e), (at(0.0, e) - at(0.0, -e)) / (2.0 * e)];
    let l = (1.0 + g[0] * g[0] + g[1] * g[1]).sqrt();
    [-g[0] / l, -g[1] / l, 1.0 / l]
}

/// The shader's side of this file: [`crate::solid::TOOLS_WGSL`] must come before it. `cloth_look(kind, spot)`
/// answers as [`look`] does for the cloth of that number in [`CLOTHS`], `cloth_shape` gives the normal too.
pub fn cloth_wgsl() -> String {
    use std::fmt::Write;
    let mut o = String::from("struct Cloth { bind: i32, draft: i32, felt: bool, pitch: vec2f, yarn: vec2f, crimp: f32, plies: f32, twist: f32, hand: f32, fibre: f32, nap: f32, gaps: f32, warp: vec3f, weft: vec3f, fleck: vec3f, odd: f32, sheen: f32, through: f32 };\n");
    let _ = writeln!(o, "fn cloth_kind(k: u32) -> Cloth {{\n    switch k {{");
    let v = |v: V| format!("vec3f({:?}, {:?}, {:?})", v[0], v[1], v[2]);
    for (k, (name, c)) in CLOTHS.iter().enumerate().rev() {
        let case = if k == 0 { "default".to_string() } else { format!("case {k}u") };
        let _ = writeln!(
            o,
            "        {case}: {{ return Cloth({}, {}, {}, vec2f({:?}, {:?}), vec2f({:?}, {:?}), {:?}, {:?}, {:?}, {:?}, {:?}, {:?}, {:?}, {}, {}, {}, {:?}, {:?}, {:?}); }} // {name}",
            c.bind as i32, c.draft as i32, c.felt, c.pitch[0], c.pitch[1], c.yarn[0], c.yarn[1], c.crimp, c.plies, c.twist, c.hand, c.fibre, c.nap, c.gaps, v(c.dye[0]), v(c.dye[1]), v(c.dye[2]), c.odd, c.sheen, c.through
        );
    }
    o.push_str("    }\n}\n");
    o.push_str(include_str!("shaders/cloth.wgsl"));
    o
}
