//! What lies under a skin: bone, muscle, sinew, fat, gut and organs, wet and fresh.
//!
//! The colours are worked out, not painted. Flesh is a cloudy white stuff with blood in it: how
//! red it is depends on how much haemoglobin and myoglobin a litre of it holds, how much oxygen
//! that carries, and how strongly the tissue scatters ([`colour`]). So a lung full of air is
//! pink, a liver a quarter of which is blood is brown, a spleen nearly black, and a sinew white,
//! by the same two lines. Absorption is measured (Prahl's table of haemoglobin, after Gratzer and
//! Kollias; Jacques's fit for melanin). How much blood each tissue holds and how it scatters are
//! set within the ranges of published measurements (Jacques 2013), and tuned by eye there.
//!
//! The relief follows how each one is built: bone is laid down in long strands round vessels that
//! leave pits where they come out, muscle is packed bundle in bundle, fat hangs in lobes between
//! sheets, a liver is a pavement of lobules round a vein each. The sizes of these are anatomy's.
//!
//! ```
//! use matsynth::tissue::{At, Tissue, look};
//! let at = At { p: [0.1, 0.2, 0.3], ..At::default() };
//! let (meat, sinew) = (look(Tissue::Muscle, &at), look(Tissue::Sinew, &at));
//! assert!(meat.albedo[0] > 2.5 * meat.albedo[1]);
//! assert!(sinew.albedo[1] > 0.3);
//! ```

use crate::solid::{Raw, add, dot, fbm3, grains, keep, lerp, mix, mul, noise, ss, unit3};

type V = [f32; 3];

/// What light in red, green and blue (615, 545 and 465 nm) loses in a metre to a gram of blood's
/// red in each litre: with oxygen, and without.
const OXY: V = [4.3, 171.8, 138.7];
const DEOXY: V = [28.5, 178.6, 70.6];
/// The same for pure melanin, per metre.
const MELANIN: V = [34_100.0, 50_900.0, 86_400.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tissue {
    Bone,
    /// The spongy inside of a bone that was cut through.
    SawnBone,
    Gristle,
    Tooth,
    Muscle,
    /// Muscle cut across its fibres.
    CutMuscle,
    Sinew,
    Fat,
    /// The small gut, and the great one.
    Gut,
    Colon,
    /// The sheet that carries the gut.
    Veil,
    Stomach,
    Liver,
    Lung,
    Kidney,
    Spleen,
    Heart,
    /// The wet lining of chest and belly.
    Lining,
    Artery,
    Vein,
    Nerve,
    /// Skin with its hair shorn off.
    Skin,
    Brain,
    Tongue,
    /// Gullet, bladder and glands: pale muscle in a wet sheet.
    Gullet,
}

/// A point of it, in metres, in the space of the animal at rest, so that nothing swims when it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At {
    pub p: V,
    pub n: V,
    /// Which way its fibres run; for bone, its length.
    pub along: V,
    /// On a muscle: metres across its fibres and along them, and a number of its own.
    pub fibre: V,
    /// How much blood has run over it, 0..1.
    pub bloody: f32,
    /// How dark its skin is: the share of pigment in its outermost layer, 0.02 pale to 0.4 black.
    pub pigment: f32,
    /// Width of a pixel there.
    pub px: f32,
}

impl Default for At {
    fn default() -> Self {
        Self { p: [0.0; 3], n: [0.0, 1.0, 0.0], along: [0.0, 0.0, 1.0], fibre: [0.0; 3], bloody: 0.0, pigment: 0.3, px: 0.0002 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Linear.
    pub albedo: V,
    /// The normal with the fine relief in it.
    pub normal: V,
    pub rough: f32,
    pub height: f32,
}

/// The colour of a thick piece that holds `red` grams of haemoglobin and myoglobin a litre, `oxygen`
/// of it full (0..1), scatters `cloudy` times a metre, and swallows `yellow` of blue light a metre
/// besides (fat, bile).
#[must_use]
pub fn colour(red: f32, oxygen: f32, cloudy: f32, yellow: f32) -> V {
    let other = [0.02, 0.14, 1.0];
    let one: V = std::array::from_fn(|k| {
        let eats = red * lerp(DEOXY[k], OXY[k], oxygen) + yellow * other[k];
        (-4.0 * (eats / (3.0 * cloudy)).sqrt()).exp()
    });
    // Each of a screen's colours takes in a wide band, and blood is far darker at one end of the
    // red band than at the other: the bands run into each other.
    [0.80 * one[0] + 0.18 * one[1] + 0.02 * one[2], 0.09 * one[0] + 0.83 * one[1] + 0.08 * one[2], 0.05 * one[0] + 0.12 * one[1] + 0.83 * one[2]]
}

/// Lines that wander, thin out and come back, like small vessels on a sheet: 1 on them. `size` is
/// how far they are apart, `wide` how wide.
fn threads(p: V, size: f32, wide: f32, px: f32, seed: f32) -> f32 {
    let own = wide * (0.35 + 1.3 * ss(-0.35, 0.5, noise(add(mul(p, 0.6 / size), [3.0 + seed, 9.0, 1.0]))));
    let seen = own / (own + 0.7 * px);
    if seen < 0.12 {
        return 0.0;
    }
    let q = add(mul(p, 1.0 / size), [seed, 1.7 * seed, -seed]);
    let bend = [noise(mul(q, 1.9)), noise(add(mul(q, 1.9), [7.0, 0.0, 3.0])), noise(add(mul(q, 1.9), [0.0, 11.0, 5.0]))];
    let fine = [noise(mul(q, 6.1)), noise(add(mul(q, 6.1), [2.0, 0.0, 8.0])), noise(add(mul(q, 6.1), [0.0, 3.0, 1.0]))];
    let q = add(q, add(mul(bend, 0.42), mul(fine, 0.07)));
    let v = noise(q);
    if v.abs() > 0.5 {
        return 0.0;
    }
    // How far the line really is: its value over how steeply that changes. Where it hardly
    // does there is no line but a pool, and pools are left out.
    let e = 0.04;
    let g = [noise(add(q, [e, 0.0, 0.0])) - v, noise(add(q, [0.0, e, 0.0])) - v, noise(add(q, [0.0, 0.0, e])) - v];
    let steep = dot(g, g).sqrt() / e;
    let far = v.abs() / steep.max(0.05) * size;
    seen * ss(own + px, (0.45 * own - 0.5 * px).min(own * 0.45), far) * ss(0.35, 0.8, steep) * ss(-0.35, 0.05, noise(add(mul(q, 0.45), [21.0, 2.0, 8.0])))
}

/// Blood vessels of three sizes on a sheet: how much is seen, and how far they stand out.
fn vessels(p: V, size: f32, px: f32) -> (f32, f32) {
    let a = threads(p, size, 0.017 * size, px, 3.0);
    let b = threads(p, 0.40 * size, 0.0075 * size, px, 11.0);
    let c = threads(p, 0.16 * size, 0.0032 * size, px, 29.0);
    let d = threads(p, 0.07 * size, 0.0016 * size, px, 53.0);
    (a.max(0.85 * b).max(0.65 * c).max(0.5 * d), a * 0.010 * size + b * 0.0035 * size)
}

/// Splits a place into how far it lies along a way, and beside it.
fn split(p: V, along: V) -> (f32, V) {
    let l = dot(p, along);
    (l, add(p, mul(along, -l)))
}

fn bone(a: &At, p: V) -> Raw {
    let along = unit3(a.along);
    let (l, off) = split(p, along);
    // Long strands, laid down round vessels that run the length of it.
    let long = |w: f32, k: f32, s: f32| noise(add(add(mul(off, 1.0 / w), mul(along, l / (w * k))), [s, 0.0, -s])) * keep(w, a.px);
    let patch = fbm3(mul(p, 21.0));
    let rough = ss(-0.1, 0.7, patch);
    let strands = 0.55 * long(0.0011, 14.0, 5.0) + 0.45 * long(0.00042, 18.0, 9.0);
    let swell = noise(mul(p, 85.0));
    let mut h = 0.00022 * swell + (0.00006 + 0.00010 * rough) * strands;
    // Where vessels come out, pits drawn out along the bone; many small ones near its ends.
    let mut pit = 0.0f32;
    for (size, share, wide, deep) in [(0.0125f32, 0.30, 0.00062f32, 0.0011f32), (0.0042, 0.10 + 0.45 * rough, 0.00026, 0.0005), (0.0016, 0.05 + 0.60 * ss(0.15, 0.8, patch), 0.00016, 0.0003)] {
        let k = keep(2.4 * wide, a.px);
        if k <= 0.0 {
            continue;
        }
        let q = add(mul(off, 1.0 / size), mul(along, l / (1.9 * size)));
        let (d, luck) = nearest(q, 17.0 * size);
        let w = ss(1.35, 0.55, d * size / wide) * f32::from(u8::from(luck < share)) * k;
        pit = pit.max(w);
        h -= deep * w;
    }
    // Hairlines, where it dried a little.
    let line = threads(p, 0.030, 0.00012, a.px, 41.0) * ss(0.0, 0.5, noise(mul(p, 13.0)));
    h -= 0.0001 * line;
    let stain = ss(-0.15, 0.75, fbm3(add(mul(p, 14.0), [4.0, 0.0, 9.0])));
    let red = 0.10 + 0.55 * stain + 1.1 * ss(0.35, 0.9, fbm3(add(mul(p, 38.0), [0.0, 6.0, 1.0])));
    let c = colour(1.5 * red + 0.12, 0.5, 2200.0, 210.0 + 330.0 * ss(-0.5, 0.6, noise(mul(p, 17.0))));
    let c = mul(c, 0.66 * (1.0 + 0.07 * strands + 0.05 * swell));
    let c = mix(c, colour(24.0, 0.3, 900.0, 200.0), 0.88 * pit);
    let c = mix(c, colour(7.0, 0.4, 1100.0, 260.0), 0.5 * line);
    Raw { c, r: 0.44 - 0.10 * stain + 0.10 * rough, h }
}

/// The nearest of some points strewn in space, one to a cell: how far (in cells), and its luck.
fn nearest(p: V, seed: f32) -> (f32, f32) {
    let q = add(p, [seed, -seed, 2.0 * seed]);
    let g = q.map(|v| v.floor());
    let c = g.map(|v| v as i32);
    let mut best = (9.0f32, 1.0f32);
    for k in 0..27 {
        let o = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
        let h = crate::solid::hash(c[0] + o[0], c[1] + o[1], c[2] + o[2]);
        let r = crate::solid::three(h);
        let d: V = std::array::from_fn(|k| o[k] as f32 + 0.15 + 0.7 * r[k] - (q[k] - g[k]));
        let d = dot(d, d);
        if d < best.0 {
            best = (d, crate::solid::unit(h.wrapping_mul(0x9e37_79b1)));
        }
    }
    (best.0.sqrt(), best.1)
}

fn sawn_bone(a: &At, p: V) -> Raw {
    // Beams and plates of bone with red marrow between them.
    let g = grains(mul(p, 1.0 / 0.0021));
    let beam = ss(0.30, 0.10, g[0]);
    let c = mix(colour(38.0, 0.6, 900.0, 200.0), mul(colour(1.6, 0.6, 2300.0, 200.0), 0.85), beam);
    Raw { c, r: 0.30, h: 0.0006 * beam * keep(0.002, a.px) }
}

fn muscle(a: &At, _: V, f: V) -> Raw {
    let [across, along, own] = f;
    let s = 17.0 * own;
    // Bundles in bundles: they wander, taper and end, so none runs the whole length.
    let bend = 0.0016 * noise([across / 0.009, along / 0.050, s]) + 0.0005 * noise([across / 0.003, along / 0.020, s + 5.0]);
    let x = across + bend;
    let ridge = |w: f32, long: f32, k: f32| {
        // How far from the nearest seam between two bundles, 0..1, and the luck of this one.
        let u = x / w + 0.75 * noise([x / w * 0.33, along / long, s + k]) + 0.42 * noise([x / w * 0.7, along / long * 1.7, s + k]) + k;
        let i = u.floor();
        let t = u - i;
        let luck = crate::solid::unit(crate::solid::hash(i as i32, (s * 3.0) as i32, k as i32));
        (1.0 - (2.0 * t - 1.0).powi(2), luck)
    };
    let ((big, own_big), (mid, own_mid), (fine, own_fine)) = (ridge(0.0074, 0.11, 1.0), ridge(0.0019, 0.055, 2.0), ridge(0.00042, 0.03, 3.0));
    let (km, kf) = (keep(0.0019, a.px), keep(0.00042, a.px));
    let h = 0.00055 * big.powf(0.6) + km * 0.00024 * mid.powf(0.7) + kf * 0.00005 * fine;
    let red = 10.5 * (0.75 + 0.5 * own) * (1.0 + 0.22 * (own_big - 0.5) + km * 0.35 * (own_mid - 0.5) + kf * 0.25 * (own_fine - 0.5));
    let mut c = colour(1.5 * red, 0.62, 430.0, 380.0);
    // The thin white sheets round every bundle.
    let sheet = (0.34 * ss(0.30, 0.02, big)).max(km * 0.34 * ss(0.40, 0.03, mid)).max(kf * 0.16 * ss(0.4, 0.0, fine));
    let sheet = sheet * ss(-0.35, 0.45, noise([x / 0.012, along / 0.045, s + 9.0]));
    c = mix(c, colour(1.6, 0.7, 1500.0, 230.0), sheet);
    // Fat has crept in along some of the seams.
    let marble = ss(0.40, 0.75, noise([x / 0.0045, along / 0.075, s + 31.0])) * ss(0.45, 0.1, big);
    c = mix(c, colour(0.7, 0.7, 1500.0, 420.0), 0.7 * marble);
    // And over all of it a film that clouds here and there.
    let film = ss(-0.25, 0.85, fbm3([x / 0.026, along / 0.11, s + 50.0])) * (0.75 + 0.5 * noise([x / 0.0024, along / 0.05, s + 60.0]));
    c = mix(c, colour(5.5, 0.6, 1100.0, 260.0), 0.30 * film);
    Raw { c, r: 0.25 + 0.10 * film + 0.05 * sheet, h: h * (1.0 - 0.35 * film) }
}

fn cut_muscle(a: &At, p: V) -> Raw {
    let bend = mul([noise(mul(p, 210.0)), noise(add(mul(p, 210.0), [5.0; 3])), noise(add(mul(p, 210.0), [9.0; 3]))], 0.0007);
    let q = add(p, bend);
    let (big, mid) = (grains(mul(q, 1.0 / 0.0115)), grains(mul(q, 1.0 / 0.0026)));
    let km = keep(0.0026, a.px);
    let c = colour(16.0 * (0.85 + 0.3 * big[1] + 0.25 * km * (mid[1] - 0.5)), 0.6, 300.0, 420.0);
    let seam = (0.9 * ss(0.11, 0.02, big[0])).max(0.45 * km * ss(0.20, 0.03, mid[0]));
    let c = mix(c, mix(colour(1.2, 0.7, 1700.0, 90.0), colour(0.6, 0.7, 1500.0, 420.0), ss(0.4, 0.8, big[2])), seam);
    Raw { c, r: 0.22 + 0.15 * seam, h: km * 0.00035 * ss(0.0, 0.35, mid[0]) - 0.0002 * seam }
}

fn sinew(a: &At, _: V, f: V) -> Raw {
    let [across, along, own] = f;
    let s = 13.0 * own;
    let x = across + 0.0006 * noise([across / 0.006, along / 0.06, s]);
    let strand = 0.6 * noise([x / 0.0011, along / 0.075, s]) * keep(0.0011, a.px) + 0.4 * noise([x / 0.00036, along / 0.05, s + 3.0]) * keep(0.00036, a.px);
    // Slack collagen lies in waves, which show as fine bands across it.
    let crimp = (along / 0.00032 + 1.8 * noise([x / 0.0018, along / 0.012, s])).sin() * keep(0.00032, a.px) * ss(-0.1, 0.5, noise([x / 0.010, along / 0.030, s + 8.0]));
    // Thin places let the red through.
    let thin = ss(-0.1, 0.75, noise([x / 0.007, along / 0.05, s + 21.0]) + 0.35 * strand);
    let c = mul(colour(0.45 + 2.6 * thin, 0.7, 2300.0, 210.0), 0.72 * (1.0 + 0.09 * strand + 0.018 * crimp));
    Raw { c, r: 0.30 + 0.05 * strand, h: 0.00011 * strand + 0.000006 * crimp }
}

fn fat(a: &At, p: V) -> Raw {
    let bend = mul([noise(mul(p, 170.0)), noise(add(mul(p, 170.0), [5.0; 3])), noise(add(mul(p, 170.0), [9.0; 3]))], 0.0012);
    let (g, f) = (grains(mul(add(p, bend), 1.0 / 0.0056)), grains(mul(add(p, bend), 1.0 / 0.0019)));
    let k = keep(0.0019, a.px);
    let dome = ss(0.0, 0.42, g[0]);
    let seam = ss(0.13, 0.01, g[0]);
    let (v, _) = vessels(p, 0.030, a.px);
    let c = colour(0.35 + 0.5 * seam, 0.8, 1700.0, 330.0 + 260.0 * g[1]);
    let c = mix(c, colour(0.9, 0.8, 2400.0, 120.0), 0.55 * seam);
    let c = mix(c, colour(26.0, 0.75, 900.0, 100.0), 0.70 * v);
    Raw { c: mul(c, 0.94 + 0.08 * k * (f[1] - 0.5)), r: 0.30, h: 0.0007 * dome + k * 0.00018 * ss(0.0, 0.4, f[0]) }
}

fn gut(a: &At, p: V, great: bool) -> Raw {
    let (v, hv) = vessels(p, if great { 0.052 } else { 0.026 }, a.px);
    let flush = ss(-0.45, 0.65, fbm3(mul(p, if great { 12.0 } else { 19.0 })));
    // What is in it shows a little green through the wall.
    let full = ss(-0.1, 0.8, fbm3(add(mul(p, 7.5), [8.0, 1.0, 3.0]))) * if great { 0.75 } else { 0.4 };
    let wrinkle = noise(mul(p, 310.0)) * keep(0.0032, a.px);
    let weave = noise(mul(p, 900.0)) * keep(0.0011, a.px);
    let c = colour(1.7 + 4.2 * flush, 0.74, 1150.0, 420.0 + 460.0 * full + 220.0 * flush);
    let c = mix(c, mul(colour(1.2, 0.5, 900.0, 700.0), 0.8), 0.32 * full);
    let c = mix(c, colour(46.0, 0.45 + 0.35 * noise(mul(p, 31.0)), 800.0, 900.0), 0.80 * v);
    // Fat follows the greater vessels.
    let along = if great { 0.55 * ss(0.10, 0.55, threads(p, 0.052, 0.0040, a.px, 3.0) - 0.8 * v) } else { 0.0 };
    let c = mix(c, colour(0.6, 0.8, 1700.0, 380.0), along);
    Raw { c: mul(c, 1.0 + 0.05 * weave), r: 0.17 + 0.07 * ss(-0.2, 0.6, noise(mul(p, 60.0))), h: hv + 0.00016 * wrinkle + 0.00003 * weave + 0.0004 * along }
}

fn veil(a: &At, p: V) -> Raw {
    let (v, hv) = vessels(p, 0.040, a.px);
    let lace = ss(0.05, 0.55, fbm3(mul(p, 32.0)) + 0.5 * v);
    let c = mix(colour(3.0, 0.75, 1300.0, 420.0), colour(0.7, 0.8, 1700.0, 520.0), 0.75 * lace);
    Raw { c: mix(c, colour(40.0, 0.6, 800.0, 60.0), 0.75 * v), r: 0.20, h: hv + 0.0006 * lace }
}

fn liver(a: &At, p: V, red: f32, yellow: f32, lobule: f32) -> Raw {
    let bend = mul([noise(mul(p, 140.0)), noise(add(mul(p, 140.0), [5.0; 3])), noise(add(mul(p, 140.0), [9.0; 3]))], 0.0004);
    let g = grains(mul(add(p, bend), 1.0 / lobule));
    let k = keep(lobule, a.px);
    let rim = ss(0.22, 0.02, g[0]);
    let cloud = fbm3(mul(p, 16.0));
    let c = colour(red * (1.0 + 0.20 * cloud - 0.30 * k * rim + 0.18 * k * (g[1] - 0.5)), 0.5, 1050.0, yellow);
    let (v, _) = vessels(p, 0.060, a.px);
    // A tight clear capsule: smooth, and what light it sends back is one clean gleam.
    Raw { c: mix(c, mul(c, 1.8), 0.25 * v), r: 0.13 + 0.05 * ss(-0.3, 0.6, noise(mul(p, 45.0))), h: 0.00030 * noise(mul(p, 75.0)) - k * 0.000035 * rim }
}

fn lung(a: &At, p: V) -> Raw {
    let bend = mul([noise(mul(p, 60.0)), noise(add(mul(p, 60.0), [5.0; 3])), noise(add(mul(p, 60.0), [9.0; 3]))], 0.0030);
    let (big, small) = (grains(mul(add(p, bend), 1.0 / 0.0150)), grains(mul(p, 1.0 / 0.00125)));
    let k = keep(0.00125, a.px);
    let line = ss(0.075, 0.008, big[0]);
    // Lobules hold more air or less, and those with less are darker.
    let full = 0.5 + 0.5 * big[1] + 0.35 * noise(mul(p, 11.0));
    let c = colour(5.5 + 6.0 * (1.0 - full), 0.88, 2700.0 + 2300.0 * full, 900.0);
    let c = mix(c, colour(17.0, 0.6, 2000.0, 1300.0), 0.55 * line);
    let (v, _) = vessels(p, 0.024, a.px);
    let c = mix(c, colour(30.0, 0.6, 1500.0, 60.0), 0.35 * v);
    let bubble = ss(0.0, 0.45, small[0]);
    Raw { c: mul(c, 0.93 + 0.10 * k * bubble), r: 0.24, h: 0.0005 * ss(0.0, 0.3, big[0]) + k * 0.00007 * bubble }
}

fn heart(a: &At, p: V) -> Raw {
    let q = unit3(a.along);
    let (l, off) = split(p, q);
    let strand = noise(add(mul(off, 1.0 / 0.0011), mul(q, l / 0.016))) * keep(0.0011, a.px);
    let c = colour(14.0 * (1.0 + 0.20 * strand + 0.15 * fbm3(mul(p, 18.0))), 0.7, 620.0, 1000.0);
    // Fat lies in the furrows with the vessels that feed it.
    let run = threads(p, 0.085, 0.0095, a.px, 7.0);
    let lobe = fat(a, p);
    let (v, hv) = vessels(p, 0.062, a.px);
    let c = mix(mix(c, lobe.c, 0.92 * run), colour(34.0, 0.7, 900.0, 60.0), 0.78 * v);
    Raw { c, r: 0.17 + 0.06 * run, h: 0.00012 * strand + 0.0016 * run + run * lobe.h + hv }
}

fn skin(a: &At, p: V) -> Raw {
    let bend = mul([noise(mul(p, 120.0)), noise(add(mul(p, 120.0), [5.0; 3])), noise(add(mul(p, 120.0), [9.0; 3]))], 0.0012);
    let q = add(p, bend);
    let (big, small) = (grains(mul(q, 1.0 / 0.0062)), grains(mul(q, 1.0 / 0.0016)));
    let k = keep(0.0016, a.px);
    let (pore, _) = nearest(mul(p, 1.0 / 0.00095), 3.0);
    let kp = keep(0.0007, a.px);
    let stub = kp * ss(0.30, 0.16, pore);
    // Veins run under it and lift it.
    let vein = threads(p, 0.115, 0.0052, a.px, 5.0);
    let h = 0.00028 * ss(0.0, 0.30, big[0]) + k * 0.00010 * ss(0.0, 0.35, small[0]) + 0.0019 * vein - 0.00005 * stub + 0.0007 * noise(mul(p, 33.0));
    let c = colour(2.1 + 1.8 * vein, 0.6, 1900.0, 260.0);
    let dye = a.pigment * (1.0 + 0.30 * fbm3(mul(p, 26.0)) + 0.25 * k * (small[1] - 0.5));
    // Light passes the dark layer, 60 thousandths of a millimetre, going in and coming out.
    let c: V = std::array::from_fn(|i| c[i] * (-2.0 * MELANIN[i] * 60e-6 * dye.max(0.0)).exp() + 0.012);
    let scurf = ss(0.2, 0.8, noise(mul(p, 240.0)) + 0.4 * noise(mul(p, 47.0))) * k;
    let c = mix(c, [0.30, 0.27, 0.24], 0.16 * scurf);
    Raw { c: mul(c, 1.0 - 0.45 * stub - 0.20 * ss(0.12, 0.0, big[0])), r: 0.40 + 0.10 * scurf - 0.05 * vein, h }
}

fn pipe(a: &At, p: V, c: V) -> Raw {
    let fine = noise(mul(p, 700.0)) * keep(0.0014, a.px);
    let (v, _) = vessels(p, 0.012, a.px);
    Raw { c: mul(mix(c, colour(20.0, 0.8, 900.0, 60.0), 0.25 * v), 1.0 + 0.08 * fine + 0.10 * noise(mul(p, 90.0))), r: 0.18, h: 0.00005 * fine }
}

fn raw(t: Tissue, a: &At, p: V, f: V) -> Raw {
    let mut w = match t {
        Tissue::Bone => bone(a, p),
        Tissue::SawnBone => sawn_bone(a, p),
        Tissue::Gristle => {
            let n = fbm3(mul(p, 130.0));
            Raw { c: mul(colour(0.25 + 0.5 * ss(0.0, 0.8, n), 0.7, 1900.0, 110.0), 0.70), r: 0.20, h: 0.00010 * n }
        }
        Tissue::Tooth => {
            let n = noise(mul(p, 260.0));
            let stain = ss(-0.2, 0.7, fbm3(mul(p, 70.0)));
            Raw { c: mul(colour(0.05, 0.7, 2600.0, 60.0 + 900.0 * stain * stain), 0.86), r: 0.16 + 0.2 * stain, h: 0.00008 * n }
        }
        Tissue::Muscle => muscle(a, p, f),
        Tissue::CutMuscle => cut_muscle(a, p),
        Tissue::Sinew => sinew(a, p, f),
        Tissue::Fat => fat(a, p),
        Tissue::Gut => gut(a, p, false),
        Tissue::Colon => gut(a, p, true),
        Tissue::Veil => veil(a, p),
        Tissue::Stomach => {
            let g = gut(a, p, true);
            Raw { c: mix(g.c, colour(1.1, 0.7, 1500.0, 260.0), 0.4), ..g }
        }
        Tissue::Liver => liver(a, p, 30.0, 3600.0, 0.0016),
        Tissue::Kidney => liver(a, p, 25.0, 2300.0, 0.0008),
        Tissue::Spleen => liver(a, p, 95.0, 1500.0, 0.0024),
        Tissue::Lung => lung(a, p),
        Tissue::Heart => heart(a, p),
        Tissue::Lining => {
            let (v, hv) = vessels(p, 0.055, a.px);
            let n = fbm3(mul(p, 24.0));
            Raw { c: mix(colour(4.2 + 1.8 * n, 0.72, 1050.0, 560.0), colour(34.0, 0.6, 900.0, 60.0), 0.6 * v), r: 0.15, h: hv + 0.0003 * n }
        }
        Tissue::Artery => pipe(a, p, mul(colour(6.5, 0.9, 1000.0, 1000.0), 0.8)),
        Tissue::Vein => pipe(a, p, mul(colour(30.0, 0.0, 1500.0, 900.0), 0.62)),
        Tissue::Nerve => pipe(a, p, mul(colour(0.25, 0.8, 2600.0, 210.0), 0.85)),
        Tissue::Skin => skin(a, p),
        Tissue::Brain => {
            let (v, hv) = vessels(p, 0.019, a.px);
            Raw { c: mix(colour(1.7, 0.75, 1700.0, 260.0), colour(40.0, 0.5, 800.0, 700.0), 0.8 * v), r: 0.17, h: hv + 0.0002 * noise(mul(p, 180.0)) }
        }
        Tissue::Tongue => {
            // Little pegs stand on it.
            let (d, _) = nearest(mul(p, 1.0 / 0.0011), 5.0);
            let k = keep(0.0011, a.px);
            Raw { c: mul(colour(4.6, 0.75, 1000.0, 520.0), 1.0 + 0.16 * k * (0.5 - d)), r: 0.28, h: 0.00022 * k * ss(0.55, 0.15, d) }
        }
        Tissue::Gullet => {
            let n = noise(mul(p, 260.0)) * keep(0.004, a.px);
            let (v, _) = vessels(p, 0.018, a.px);
            Raw { c: mix(mul(colour(5.2, 0.75, 900.0, 520.0), 1.0 + 0.10 * n), colour(36.0, 0.6, 800.0, 700.0), 0.5 * v), r: 0.19, h: 0.00012 * n }
        }
    };
    if a.bloody > 0.0 {
        // It runs down, gathers, and is nearly black where it is thick.
        let run = 0.8 * noise([p[0] * 11.0, p[1] * 3.0, p[2] * 11.0]) + 0.7 * noise([p[0] * 41.0, p[1] * 6.0, p[2] * 41.0]) + 0.35 * noise([p[0] * 130.0, p[1] * 21.0, p[2] * 130.0]);
        let thin = ss(0.9 - 1.5 * a.bloody, 1.5 - 1.5 * a.bloody, run);
        let thick = ss(1.35 - 1.2 * a.bloody, 1.65 - 1.2 * a.bloody, run);
        let blood = colour(150.0, 0.8, 2200.0, 0.0);
        w.c = std::array::from_fn(|k| w.c[k] * lerp(1.0, [0.80, 0.16, 0.14][k], thin));
        w.c = mix(w.c, blood, 0.92 * thick);
        w.r = lerp(w.r, 0.09, 0.8 * thin);
        w.h = lerp(w.h, 0.0004, 0.8 * thick);
    }
    w
}

/// What it looks like at a point.
#[must_use]
pub fn look(t: Tissue, a: &At) -> Look {
    let w = raw(t, a, a.p, a.fibre);
    let s = (0.7 * a.px).max(0.000_08);
    let way = if t == Tissue::Muscle || t == Tissue::Sinew { a.along } else if a.n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let v = unit3(add(way, mul(a.n, -dot(way, a.n))));
    let u = [v[1] * a.n[2] - v[2] * a.n[1], v[2] * a.n[0] - v[0] * a.n[2], v[0] * a.n[1] - v[1] * a.n[0]];
    let hu = (raw(t, a, add(a.p, mul(u, s)), add(a.fibre, [s, 0.0, 0.0])).h - w.h) / s;
    let hv = (raw(t, a, add(a.p, mul(v, s)), add(a.fibre, [0.0, s, 0.0])).h - w.h) / s;
    let lean = 0.9 / (1.0 + (hu * hu + hv * hv).sqrt());
    Look { albedo: w.c.map(|c| c.clamp(0.002, 0.95)), normal: unit3(add(a.n, add(mul(u, -hu * lean), mul(v, -hv * lean)))), rough: w.r.clamp(0.06, 1.0), height: w.h }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn mean(t: Tissue) -> V {
        let mut s = [0.0; 3];
        for i in 0..1600 {
            let q = [(i % 40) as f32 * 0.0011, (i / 40) as f32 * 0.0011, 0.3];
            let l = look(t, &At { p: q, fibre: [q[0], q[1], (i % 7) as f32 / 7.0], px: 0.0005, ..At::default() });
            assert!(l.albedo.iter().all(|c| (0.0..=1.0).contains(c)), "{t:?} {l:?}");
            assert!((dot(l.normal, l.normal) - 1.0).abs() < 1e-3 && l.rough > 0.0);
            for k in 0..3 {
                s[k] += l.albedo[k] / 1600.0;
            }
        }
        s
    }

    /// Fresh meat, fat and bone as colour meters read them (CIELAB of horse and beef), to within
    /// what one animal differs from the next.
    #[test]
    fn colours_are_those_of_meat() {
        for (t, want, off) in [(Tissue::Muscle, [0.20, 0.076, 0.077], 0.06), (Tissue::Fat, [0.60, 0.45, 0.31], 0.12), (Tissue::Bone, [0.58, 0.45, 0.33], 0.12)] {
            let got = mean(t);
            for k in 0..3 {
                assert!((got[k] - want[k]).abs() < off, "{t:?}: {got:?}, not {want:?}");
            }
        }
        // Blood makes all of them warm, and the liver darker than the muscle beside it.
        for t in [Tissue::Muscle, Tissue::Liver, Tissue::Lung, Tissue::Gut, Tissue::Heart] {
            let c = mean(t);
            assert!(c[0] > c[1] && c[1] >= c[2] * 0.8, "{t:?} {c:?}");
        }
    }

    #[test]
    fn a_place_looks_the_same_every_time() {
        let at = At { p: [0.12, 0.7, -0.3], fibre: [0.01, 0.2, 0.4], ..At::default() };
        assert_eq!(look(Tissue::Muscle, &at), look(Tissue::Muscle, &at));
    }
}
