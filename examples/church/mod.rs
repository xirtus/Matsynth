//! One bay of a church wall in the manner of Toledo and Valladolid, put together from
//! [`matsynth::carve`]: a window under balls, rope and leaves, blind arches, panels of vine and
//! net, and clustered shafts that carry the ribs. The large shapes here belong to the example.
use matsynth::carve::{Band, Field, Ornament, Relief, balls, crocket, flower, net, pomegranate, relief, roll, rope, shell};
use matsynth::mural::Web;

type P = [f32; 2];
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `x` runs from the middle of the window, `y` up from the springing of the vault.
pub struct Wall {
    /// Half the bay: the middle of the pier.
    pub half: f32,
    pub foot: f32,
    pub top: f32,
    /// Half its width, its sill, where its arch springs, and its tip.
    pub window: [f32; 4],
    pub seed: u32,
}

/// How far back the glass is.
pub const GLASS: f32 = -0.42;
const GAP: f32 = 0.34; // a string course
const FRAME: f32 = 0.52; // the window's mouldings
const HALO: f32 = 0.30; // bare stone round them, for the leaves
const SHAFTS: f32 = 0.43; // half the pier's shafts

/// Half width of an ogee arch, `t` of the way up: full, then hollow, to a point.
fn ogee(a: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // a round shoulder, then the counter curve
    a * (1.0 - t.powf(1.7)).max(0.0) * (1.0 - 0.62 * ss(0.25, 0.95, t))
}

/// Blind tracery: a niche `2a` wide under an ogee arch that springs at `spring` and rises `rise`.
/// `p` is from the middle of its foot. Negative inside the niche.
fn niche(p: P, a: f32, spring: f32, rise: f32, seed: u32) -> f32 {
    let t = (p[1] - spring) / rise;
    let half = ogee(a, t);
    let slope = (ogee(a, t + 0.02) - ogee(a, t - 0.02)) / (0.04 * rise);
    let d = (p[0].abs() - half) / (1.0 + slope * slope).sqrt();
    let d = if t > 1.0 { p[0].hypot(p[1] - spring - rise) } else { d };
    let along = p[1];
    let mut h = 0.0f32;
    if d < 0.0 {
        // the back of it, two lights and a circle over them
        h = -0.075 + 0.055 * ss(-0.030, 0.0, d);
        let bar = |d: f32| roll(d, 0.017) * 1.3 - 0.070;
        let b = 0.5 * a;
        let q = [p[0].abs() - b, p[1] - spring + 0.05];
        // each light is a small pointed arch, with three lobes in it
        let b = 0.88 * b;
        let light = if q[1] < 0.0 { q[0].abs() - b } else { (q[0].abs() + 0.55 * b).hypot(q[1]) - 1.55 * b };
        let lobes = (q[0].hypot(q[1] - 0.62 * b) - 0.40 * b).min((q[0].abs() - 0.42 * b).hypot(q[1] - 0.05 * b) - 0.46 * b).min((q[0].abs() - 0.45 * b).max(q[1] - 0.45 * b));
        if light < 0.0 && q[1] > -0.05 * b && lobes > 0.0 {
            h = h.max(-0.060);
        }
        h = h.max(bar(light));
        if light > 0.0 {
            h = h.max(-0.052);
            let c = [p[0], p[1] - spring - 0.80 * a];
            // the circle holds four lobes
            let (cx, cy) = (c[0].abs(), c[1].abs());
            let four = ((cx - 0.17 * a).hypot(cy)).min(cx.hypot(cy - 0.17 * a)) - 0.17 * a;
            if four < 0.0 {
                h = -0.075;
            }
            h = h.max(bar(four)).max(bar(c[0].hypot(c[1]) - 0.41 * a));
        }
        if p[1] < 0.42 * spring {
            // below the lights a panel with a shell
            let foot = p[1] / (0.42 * spring);
            h = if foot > 0.93 { -0.030 + roll((foot - 0.965) * 0.42 * spring, 0.02) } else { -0.050 };
            h = h.max(-0.050 + shell([p[0], p[1] - 0.21 * spring], (0.62 * a).min(0.17 * spring)));
        }
    }
    // the arch itself: roll, hollow, roll, and leaves climbing its back
    if d > -0.012 {
        let ring = |at: f32, r: f32, base: f32| {
            if (d - at).abs() < r { base + roll(d - at, r) } else { 0.0 }
        };
        h = h.max(ring(0.018, 0.026, 0.030)).max(if d < 0.075 { 0.012 } else { 0.0 }).max(if t < 1.05 { ring(0.072, 0.017, 0.022) } else { 0.0 });
        if t > 0.02 && t < 0.97 {
            h = h.max(crocket(d - 0.085, along + 0.02 * p[0].signum(), 0.085, 0.125) * 1.1);
        }
        if t <= 0.02 && d > 0.09 {
            h *= ss(0.12, 0.09, d);
        }
    }
    // a bunch of leaves on the tip
    let top = [p[0], p[1] - spring - rise - 0.085];
    let over = d > -0.012 || top[1] > -0.02;
    let stem = if top[1] < 0.02 && top[1] > -0.14 && p[0].abs() < 0.026 { 0.02 + roll(p[0], 0.026) } else { 0.0 };
    let tuft = flower([top[0], top[1] * 0.85], 0.095, 5.0 + (seed % 2) as f32) * 1.2;
    if over { h.max(stem).max(tuft) } else { h }
}

impl Wall {
    /// Outline of the opening, for its distance.
    fn opening(&self) -> Vec<P> {
        let [a, sill, spring, tip] = self.window;
        let rise = tip - spring;
        let r = (a * a + rise * rise) / (2.0 * a);
        let arc = |k: usize| {
            let y = rise * k as f32 / 24.0;
            [(r * r - y * y).sqrt() - r + a, spring + y]
        };
        let mut e = vec![[-a, sill], [a, sill]];
        e.extend((0..=24).map(arc));
        e.extend((0..24).rev().map(arc).map(|p| [-p[0], p[1]]));
        e
    }

    /// Where the registers of the pier part, from the springing down.
    fn courses(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        let mut y = -0.50;
        for k in 0.. {
            let tall = [2.55, 2.75, 1.70][k % 3];
            if y - 0.9 < self.foot {
                break;
            }
            let end = (y - tall).max(self.foot);
            out.push((end, y));
            y = end - GAP;
        }
        out
    }

    /// Cuts the wall, `step` metres to the texel.
    pub fn cut(&self, step: f32) -> Relief {
        let size = [(2.0 * self.half / step).ceil() as usize, ((self.top - self.foot) / step).ceil() as usize];
        let hole = Web { edge: self.opening(), root: [0.0; 2], heart: [0.0; 2], seed: 0, note: 0 };
        let courses = self.courses();
        let (x0, x1) = (self.window[0] + FRAME, self.half - SHAFTS);
        // every vine panel is grown for its place
        let mut vines = Vec::new();
        for (k, &(lo, hi)) in courses.iter().enumerate().filter(|(k, _)| k % 3 == 0) {
            for (s, (a, b)) in [(-x1, -x0), (x0, x1)].into_iter().enumerate() {
                let (a, b, lo, hi) = (a + 0.04, b - 0.04, lo + 0.04, hi - 0.04);
                let seed = self.seed * 101 + k as u32 * 7 + s as u32;
                vines.push(Field { edge: vec![[a, lo], [b, lo], [b, hi], [a, hi]], seed }.cut(Ornament::Vine, step));
            }
        }
        relief(size, [-self.half, self.foot], step, self.seed, |_, _, p| self.shape(p, &hole, &courses, &vines))
    }

    fn shape(&self, p: P, hole: &Web, courses: &[(f32, f32)], vines: &[Relief]) -> f32 {
        let [a, sill, spring, tip] = self.window;
        let (inside, along) = hole.inside(p);
        let d = -inside;
        if d < 0.0 {
            return self.tracery(p, d);
        }
        let side = self.half - p[0].abs(); // from the middle of the pier
        let mut h = 0.0f32;
        // --- the window's mouldings, stepping back to the glass ---
        if d < if p[1] > spring - 0.4 { FRAME + HALO } else { FRAME } && p[1] > sill - 0.20 {
            let step = -0.16 * ss(0.10, 0.0, d);
            h = step + 0.045 * ss(FRAME, FRAME - 0.02, d);
            h = h.max(step + 0.02 + roll(d - 0.050, 0.045));
            // a hollow with balls in it
            if (0.10..0.31).contains(&d) {
                let k: f32 = (d - 0.205) / 0.105;
                h = 0.040 - 0.055 * (1.0 - k * k).max(0.0).sqrt();
                h = h.max(-0.012 + balls(d - 0.205, along, 0.058, 0.17));
            }
            h = h.max(if (d - 0.365).abs() < 0.05 { 0.035 + rope(d - 0.365, along, 0.045, 0.075) } else { 0.0 });
            h = h.max(if (d - 0.465).abs() < 0.04 { 0.030 + roll(d - 0.465, 0.038) } else { 0.0 });
            if p[1] > spring - 0.4 && d > FRAME - 0.02 {
                h = h.max(1.2 * crocket(d - FRAME + 0.02, along, 0.23, 0.36)).max(roll(d - FRAME - HALO + 0.03, 0.028));
            }
            if d < FRAME {
                return h;
            }
        }
        // the leaves on the tip of the arch
        if p[1] > tip {
            h = h.max(1.2 * flower([p[0], (p[1] - tip - FRAME - 0.30) * 0.8], 0.30, 6.0));
        }
        // --- the shafts that carry the ribs ---
        if side < SHAFTS && p[1] < 0.30 {
            let ring = |y: f32| 0.5 * roll(y, 0.06) + 0.35 * roll(y - 0.10, 0.03) + 0.35 * roll(y + 0.10, 0.03);
            let mut s = 0.03f32;
            // the great shaft is covered in lozenges, a flower in each
            if side < 0.17 {
                let round = 0.17 * (side / 0.17).min(1.0).asin();
                let (f, g) = (round / 0.178 + p[1] / 0.26, round / 0.178 - p[1] / 0.26);
                let line = (f - f.round()).abs().min((g - g.round()).abs());
                let (n, m) = (f.floor() + 0.5, g.floor() + 0.5);
                let q = [0.5 * (f - n + g - m) * 0.178, 0.5 * (f - n - g + m) * 0.26];
                s = s.max(0.07 + roll(side, 0.17) + 0.012 * ss(0.10, 0.06, line) + 0.45 * flower(q, 0.052, 4.0));
            }
            s = s.max(0.05 + rope(side - 0.245, p[1], 0.066, 0.105));
            s = s.max(0.03 + roll(side - 0.355, 0.045));
            for &(lo, hi) in courses {
                if (p[1] - lo + 0.5 * GAP).abs() < 0.14 && side < 0.40 {
                    s += ring(p[1] - lo + 0.5 * GAP) * ss(0.42, 0.36, side);
                }
                let _ = hi;
            }
            if p[1] > -0.62 {
                // capitals: two tiers of leaves under a slab
                let y = p[1] + 0.62;
                let flare = 0.05 + 0.10 * (y / 0.92).powi(2);
                let tier = |off: f32, y0: f32, n: f32| {
                    let c = (side * n + off).rem_euclid(1.0) - 0.5;
                    let k = (y - y0) / 0.34;
                    if !(0.0..1.0).contains(&k) {
                        return 0.0;
                    }
                    let w = 0.46 * (1.0 - k * k * k).sqrt() * (0.85 + 0.15 * (k * 22.0).cos());
                    if c.abs() < w { 0.05 * (1.0 - (c / w).powi(2)).sqrt() * (0.6 + k * k) - 0.014 * ss(0.08, 0.02, c.abs()) } else { 0.0 }
                };
                let top = if y > 0.76 { 0.075 + 0.02 * ((y - 0.76) * 60.0).cos().abs() } else { 0.0 };
                s = s.max(0.10 + flare + tier(0.0, 0.06, 6.5).max(tier(0.5, 0.34, 6.5)).max(top));
                s = s.max(0.12 + roll(y - 0.03, 0.035) + 0.05);
            }
            return s;
        }
        // --- the fields between ---
        let (x0, x1) = (a + FRAME, self.half - SHAFTS);
        if p[1] > -0.16 {
            // over the capitals, net up to the vault, and arms in a wreath on either side
            let c = [p[0].abs() - 2.86, p[1] - 3.35];
            let rho = c[0].hypot(c[1]);
            if rho < 0.60 {
                let turn = c[1].atan2(c[0]) * 0.50;
                let mut s = 0.02 + Band::Vine.height(rho - 0.475, turn, 0.19, std::f32::consts::PI / 9.0);
                s = s.max(0.025 + rope(rho - 0.36, turn, 0.026, std::f32::consts::PI / 72.0)).max(0.01 + roll(rho - 0.578, 0.022));
                // the shield, a fruit on it
                let side = 0.215 * if c[1] > -0.02 { 1.0 } else { (1.0 - ((c[1] + 0.02) / 0.27).powi(2)).max(0.0).sqrt() };
                let edge = (side - c[0].abs()).min(0.22 - c[1]);
                if edge > 0.0 {
                    s = 0.045 * ss(0.0, 0.012, edge) - 0.014 * ss(0.022, 0.030, edge);
                    s = s.max(0.026 + pomegranate([c[0], c[1] + 0.03], 0.105));
                }
                return s;
            }
            let bare = FRAME + if p[1] > spring - 0.4 { HALO } else { 0.02 };
            return h.max(net([p[0], p[1] + 0.16], 0.36, 0.58, self.seed) * ss(bare, bare + 0.02, d) * ss(0.60, 0.62, rho));
        }
        let x = p[0].abs();
        if p[1] > -0.50 {
            let y = p[1] + 0.33;
            let s = Band::Vine.height(y, p[0], 0.24, 0.42).max(roll(y.abs() - 0.145, 0.022) + 0.01);
            return h.max(0.012 + s);
        }
        for (k, &(lo, hi)) in courses.iter().enumerate() {
            if p[1] < lo - GAP || p[1] > hi {
                continue;
            }
            if p[1] < lo {
                // string course: rope, balls, rope
                let y = p[1] - lo + 0.5 * GAP;
                let mut s = 0.022f32;
                s = s.max(0.030 + rope(y.abs() - 0.125, p[0], 0.032, 0.052));
                s = s.max(0.010 + balls(y, p[0], 0.066, 0.17));
                return h.max(s);
            }
            // under the sill the field runs right across
            let open = lo < sill - FRAME && hi < sill;
            let edge = if open { (x1 - x).min(p[1] - lo).min(hi - p[1]) } else { (x1 - x).min(x - x0).min(p[1] - lo).min(hi - p[1]) };
            if edge < 0.045 {
                return h.max(0.012 + roll(edge - 0.022, 0.021));
            }
            let body = match k % 3 {
                0 => {
                    let v = vines.iter().find(|v| (0..2).all(|k| (0.0..v.size[k] as f32 * v.step).contains(&(p[k] - v.from[k]))));
                    v.map_or(-0.020, |v| 1.15 * v.height(p) - 0.020)
                }
                1 => {
                    let mid = 0.5 * (x0 + x1);
                    let q = [if open { (x / 0.9).fract() * 0.9 - 0.45 } else { x - mid }, p[1] - lo - 0.02];
                    let tall = hi - lo;
                    let n = niche(q, 0.285, 0.56 * tall, 0.27 * tall, self.seed + (x / 0.9) as u32);
                    // what is left beside the arch is net, small
                    if n.abs() < 1e-4 && p[1] > lo + 0.60 * tall { net([q[0], p[1]], 0.17, 0.26, self.seed) } else { n }
                }
                _ => net([p[0], p[1] - lo], 0.30, 0.46, self.seed),
            };
            return body;
        }
        h
    }

    /// Stone bars in the window: two lights, a rose above.
    fn tracery(&self, p: P, d: f32) -> f32 {
        let [a, _, spring, tip] = self.window;
        let deep = GLASS;
        let mut h = deep;
        let bar = |d: f32, r: f32| {
            if d.abs() < r { -0.30 + 1.3 * roll(d, r) } else { deep }
        };
        h = h.max(-0.16 - 0.26 * ss(0.0, -0.10, d));
        let b = 0.5 * a;
        let head = spring - 0.15;
        let q = [p[0].abs() - b, p[1] - head];
        // each light is a pointed arch
        let light = if q[1] < 0.0 { q[0].abs() - b } else { (q[0].abs() + 0.55 * b).hypot(q[1]) - 1.55 * b };
        h = h.max(bar(light, 0.055));
        // with three lobes in it
        let lobes = (q[0].hypot(q[1] - 0.62 * b) - 0.40 * b).min((q[0].abs() - 0.42 * b).hypot(q[1] - 0.05) - 0.46 * b).min((q[0].abs() - 0.45 * b).max(q[1] - 0.45 * b));
        if light < 0.0 && q[1] > -0.05 {
            h = h.max(bar(lobes, 0.030));
            if lobes > 0.0 {
                h = h.max(-0.32);
            }
        }
        let c = [p[0], p[1] - (spring + 0.47 * (tip - spring))];
        let (rho, t) = (c[0].hypot(c[1]), c[1].atan2(c[0]));
        let ring = 0.50 * a;
        if light > 0.0 {
            h = h.max(bar(rho - ring, 0.055));
            if rho < ring {
                // eight petals
                let k = std::f32::consts::FRAC_PI_4;
                let s = t - (t / k).round() * k;
                let (x, y) = (rho * s.cos(), rho * s.sin());
                let petal = ((x - 0.60 * ring) / 1.7).hypot(y) - 0.185 * ring;
                h = h.max(bar(petal, 0.026)).max(bar(rho - 0.20 * ring, 0.03));
                if petal > 0.0 && rho > 0.2 * ring {
                    h = h.max(-0.33);
                }
            } else if (rho - ring).min(light) < 0.12 {
                h = h.max(-0.32);
            }
        }
        h
    }
}
