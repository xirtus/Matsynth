//! A painted vault seen from the floor: `vault OUT.png [--style NAME] [--view wall] [--size WxH] [--step MM]`.
//! Two pointed tunnels cross in every bay, and each of the eight panels has a painting of its own.
use mapsynth::carve::Relief;
use mapsynth::field::par_rows;
use mapsynth::material::to_srgb;
use mapsynth::mural::{Page, Style, Web, grow};

mod church;

type V = [f32; 3];
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
const SPAN: f32 = 6.0; // half the width of the nave
const BAY: f32 = 3.6; // half the length of a bay
const RISE: f32 = 7.4;
/// Half width, sill, springing and tip of the windows.
const WINDOW: [f32; 4] = [1.75, -6.2, 0.9, 4.1];

/// A pointed arch over half a span: its radius.
fn radius(a: f32) -> f32 {
    (a * a + RISE * RISE) / (2.0 * a)
}
/// Height of the arch `d` from the middle.
fn arch(d: f32, a: f32) -> f32 {
    let r = radius(a);
    let u = d.abs() + r - a;
    (r * r - u * u).max(0.0).sqrt()
}
/// Length along the arch from its foot.
fn along(d: f32, a: f32) -> f32 {
    let r = radius(a);
    r * ((d.abs() + r - a) / r).clamp(-1.0, 1.0).acos()
}

/// The panel of the tunnel of half span `a`, crossed by one of half span `b`, laid flat.
fn panel(a: f32, b: f32, seed: u32, note: u32) -> Web {
    let r = radius(a);
    let full = along(0.0, a);
    let mut edge = vec![[0.0, 0.0]];
    for k in 0..=80 {
        let s = full * k as f32 / 80.0;
        let z = r * (s / r).sin();
        // where the other tunnel is as high
        let q = radius(b);
        let d = ((q * q - z * z).max(0.0).sqrt() - q + b).clamp(0.0, b);
        edge.push([b - d, s]);
    }
    edge.push([0.0, full]);
    Web { edge, root: [0.0, 0.0], heart: [b, full], seed, note }
}

struct Hall {
    long: Vec<Page>,
    side: Vec<Page>,
    /// Two bays of wall, cut in turn.
    walls: Vec<Relief>,
}

/// Ceiling height, and which tunnel it belongs to.
fn roof(x: f32, y: f32) -> (f32, bool) {
    let u = (x / (2.0 * BAY)).round() * 2.0 * BAY;
    let (a, b) = (arch(y, SPAN), arch(x - u, BAY));
    if a > b { (a, true) } else { (b, false) }
}
/// Distance in plan to the nearest diagonal and to the arch between bays.
fn ribs(x: f32, y: f32) -> (f32, f32) {
    let u = x - (x / (2.0 * BAY)).round() * 2.0 * BAY;
    let g = |x: f32, y: f32| arch(y, SPAN) - arch(x, BAY);
    let e = 0.01;
    let (dx, dy) = ((g(u + e, y) - g(u - e, y)) / (2.0 * e), (g(u, y + e) - g(u, y - e)) / (2.0 * e));
    (g(u, y).abs() / dx.hypot(dy).max(0.3), BAY - u.abs())
}
fn rib(d: f32, w: f32, h: f32) -> f32 {
    let t = (d / w).min(1.0);
    h * (1.0 - t.powi(4)).sqrt() * (0.80 + 0.20 * (t * 7.0).cos().abs())
}
fn boss(x: f32, y: f32) -> f32 {
    let u = x - (x / (2.0 * BAY)).round() * 2.0 * BAY;
    u.hypot(y)
}
/// How low the stone hangs here.
fn ceiling(x: f32, y: f32) -> f32 {
    let (z, _) = roof(x, y);
    let (d, t) = ribs(x, y);
    let b = boss(x, y);
    let mut low = if d < 0.17 { rib(d, 0.17, 0.24) } else { 0.0 };
    if t < 0.24 {
        low = low.max(rib(t, 0.24, 0.32));
    }
    if b < 0.46 {
        low = low.max(0.42 * (1.0 - (b / 0.46).powi(6)).sqrt() - 0.03 * (b * 28.0).cos());
    }
    z - low
}

/// Where a ray meets the plane of a wall: along the nave, height, and distance.
fn to_wall(p: V, d: V) -> (f32, f32, f32) {
    let y = if d[1] > 0.0 { SPAN } else { -SPAN };
    let t = (y - p[1]) / if d[1].abs() < 1e-4 { 1e-4 } else { d[1] };
    (p[0] + d[0] * t, p[2] + d[2] * t, t)
}
/// The carving at a place on either wall: which bay it is cut for, and where in it.
fn bay(hall: &Hall, x: f32, z: f32, north: bool) -> (&Relief, [f32; 2], f32) {
    let k = (x / (2.0 * BAY)).round();
    let side = if north { 1.0 } else { -1.0 };
    (&hall.walls[(k as i32 + i32::from(north)).rem_euclid(2) as usize], [(x - k * 2.0 * BAY) * side, z], side)
}
/// How far the wall stands into the nave.
fn stands(hall: &Hall, x: f32, z: f32, north: bool) -> f32 {
    let (r, q, _) = bay(hall, x, z, north);
    r.height(q)
}
/// Old glass in small panes. Six waves cross in every light; where they stand still the glass is
/// red and gold, between them blue.
fn glass(x: f32, z: f32) -> V {
    let u = x - (x / (2.0 * BAY)).round() * 2.0 * BAY;
    let (a, b) = ((u + z * 0.7) / 0.105, (u - z * 0.7) / 0.105);
    let lead = (a.rem_euclid(1.0) - 0.5).abs().max((b.rem_euclid(1.0) - 0.5).abs()) > 0.43;
    if lead {
        return [0.012; 3];
    }
    let (a, b) = (a.floor() + 0.5, b.floor() + 0.5);
    let (u, v) = (0.0525 * (a + b), 0.075 * (a - b));
    let rose = v > 1.15;
    let c = if rose { [u, v - 2.4] } else { [u.abs() - 0.875, (v / 1.5 - (v / 1.5).round()) * 1.5] };
    let still = (0..6).map(|k| (std::f32::consts::FRAC_PI_6 * k as f32).sin_cos()).map(|(s, o)| (7.4 * (c[0] * o + c[1] * s)).cos()).sum::<f32>() / 6.0;
    let k = chance((a as i32 * 7919 + b as i32 * 104_729) as u32);
    let tone = 0.65 + 0.6 * k;
    let c = if still > 0.52 {
        [1.0, 0.72, 0.22]
    } else if still > 0.14 {
        [0.80, 0.06, 0.03]
    } else if still > -0.10 {
        [0.70, 0.78, 0.74]
    } else if still > -0.22 {
        [0.07, 0.42, 0.30]
    } else {
        [0.05, 0.13, 0.72]
    };
    c.map(|v| v * tone)
}

/// What a point sees that way: tall windows in both walls, stone between, dim floor.
fn sees(p: V, d: V) -> V {
    let (x, z, _) = to_wall(p, d);
    let u = x - (x / (2.0 * BAY)).round() * 2.0 * BAY;
    if z < -14.0 {
        return [0.10, 0.075, 0.055];
    }
    if z < 0.0 || z < arch(u, BAY) - 0.9 {
        let [a, sill, spring, tip] = WINDOW;
        let half = if z < spring { a } else { a * (1.0 - ((z - spring) / (tip - spring)).min(1.0).powi(2)) };
        let pane = z > sill && u.abs() < half && u.abs() > 0.05;
        let glow = if d[1] > 0.0 { [3.6, 3.2, 2.6] } else { [2.0, 2.3, 2.9] };
        return if pane { glow } else { [0.26, 0.225, 0.18] };
    }
    [0.24, 0.20, 0.16]
}

/// The way to the sun, which stands behind the windows of the north wall.
const SUN: V = [-0.66, 0.73, 0.17];

/// Follows a ray into the carving of the wall it is heading for. `None` if it passes above it.
fn wall(hall: &Hall, eye: V, d: V, pixel: u32, nth: u32) -> Option<V> {
    let north = d[1] > 0.0;
    let out = if north { -1.0f32 } else { 1.0 };
    let slope = d[1].abs().max(1e-4);
    let mut t = (SPAN - 0.34 - out * -eye[1]) / slope;
    let at = |t: f32| [eye[0] + d[0] * t, eye[1] + d[1] * t, eye[2] + d[2] * t];
    // how far in front of the stone
    let gap = |p: V| SPAN - p[1].abs() - stands(hall, p[0], p[2], north);
    let mut last = t;
    loop {
        let g = gap(at(t));
        if g <= 0.0 {
            break;
        }
        last = t;
        t += (0.35 * g / slope).min(0.45 * g).max(0.0015);
    }
    for _ in 0..8 {
        let m = 0.5 * (last + t);
        if gap(at(m)) > 0.0 { last = m } else { t = m }
    }
    let p = at(last);
    if p[2] > arch(p[0] - (p[0] / (2.0 * BAY)).round() * 2.0 * BAY, BAY) + 0.3 {
        return None;
    }
    let (r, q, side) = bay(hall, p[0], p[2], north);
    if r.height(q) < church::GLASS + 0.004 {
        let c = glass(p[0], p[2]);
        let glow = if north { [1.25, 1.12, 0.92] } else { [0.72, 0.84, 1.05] };
        return Some(std::array::from_fn(|k| c[k] * glow[k]));
    }
    let stone = r.at(q);
    let e = 0.004;
    let g = [(r.height([q[0] + e, q[1]]) - r.height([q[0] - e, q[1]])) / (2.0 * e) * side, (r.height([q[0], q[1] + e]) - r.height([q[0], q[1] - e])) / (2.0 * e)];
    let n = norm([-g[0], out, -g[1]]);
    // does the carving itself stand in the way
    let clear = |l: V, far: f32| {
        let mut s = 0.006;
        while s < far {
            let h = [p[0] + n[0] * 0.004 + l[0] * s, p[1] + n[1] * 0.004 + l[1] * s, p[2] + n[2] * 0.004 + l[2] * s];
            let g = gap(h);
            if g < 0.0 {
                return false;
            }
            if SPAN - h[1].abs() > 0.30 {
                break;
            }
            s += (0.5 * g).max(0.009);
        }
        true
    };
    let mut light = [0.0f32; 3];
    // the sun, if it comes in by a window over there
    if !north {
        let (a, b) = pair(pixel ^ 0x9e37, nth);
        let j = [a - 0.5, 0.0, b - 0.5];
        let l = norm(std::array::from_fn(|k| SUN[k] + 0.02 * j[k]));
        let (x, z, _) = to_wall(p, l);
        let face = dot(n, l);
        if face > 0.0 && z < 6.0 {
            let (r, q, _) = bay(hall, x, z, true);
            if r.height(q) < church::GLASS + 0.004 && clear(l, 1.0) {
                let c = glass(x, z);
                light = std::array::from_fn(|k| [4.9, 3.6, 2.1][k] * face * (0.45 + 0.35 * c[k]));
            }
        }
    }
    // the windows of the other wall, three bays of them
    let [a, sill, _, tip] = WINDOW;
    const N: u32 = 2;
    for k in 0..N {
        let (r1, r2) = pair(pixel, nth * N + k);
        let bay = (p[0] / (2.0 * BAY)).round() + ((nth * N + k) % 3) as f32 - 1.0;
        let q = [bay * 2.0 * BAY + a * (2.0 * r1 - 1.0), out * SPAN, lerp(sill, tip, r2)];
        let l: V = std::array::from_fn(|k| q[k] - p[k]);
        let far2 = dot(l, l);
        let l = norm(l);
        let face = dot(n, l);
        if face > 0.0 && clear(l, 0.5) {
            let i = sees(p, l);
            let much = 3.0 * 2.0 * a * (tip - sill) * face * l[1].abs() / (far2 * std::f32::consts::PI * N as f32);
            for c in 0..3 {
                light[c] += if i[0] > 1.0 { i[c] * much } else { 0.0 };
            }
        }
    }
    // and stone lights stone, less of it deep in the carving, more from below
    let low = 0.85 - 0.35 * n[2];
    for c in 0..3 {
        light[c] += [0.24, 0.19, 0.135][c] * low * stone.open;
    }
    Some(std::array::from_fn(|k| stone.albedo[k] * light[k]))
}

fn norm(a: V) -> V {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|v| v / l)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// Two numbers for the `n`th ray of a pixel; the rays of one pixel spread out evenly.
fn pair(pixel: u32, n: u32) -> (f32, f32) {
    let n = n as f32;
    ((chance(pixel) + n * 0.754_877_7).fract(), (chance(pixel ^ 0x5bd1_e995) + n * 0.569_840_3).fract())
}
fn chance(k: u32) -> f32 {
    let mut h = k.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (((h >> 22) ^ h) >> 8) as f32 / 16_777_216.0
}

/// Colour, gold and roughness of the stone and paint at a point of the ceiling.
fn paint(hall: &Hall, x: f32, y: f32) -> (V, f32, [f32; 2]) {
    let gold = ([0.95, 0.66, 0.28], 1.0, [0.0; 2]);
    let (red, blue, bone) = ([0.36, 0.05, 0.025], [0.025, 0.075, 0.26], [0.60, 0.53, 0.41]);
    let b = boss(x, y);
    if b < 0.46 {
        let a = y.atan2(x - (x / (2.0 * BAY)).round() * 2.0 * BAY);
        return if !(0.11..=0.40).contains(&b) {
            gold
        } else if b > 0.36 {
            (red, 0.0, [0.0; 2])
        } else if b < 0.15 + 0.17 * (4.0 * a).cos().abs() {
            gold
        } else {
            (blue, 0.0, [0.0; 2])
        };
    }
    let (d, t) = ribs(x, y);
    let (z, of_long) = roof(x, y);
    let (w, e) = if t < 0.24 { (0.24, t) } else { (0.17, d) };
    if e < w {
        // bands wind round the rib; its edges are gilt
        let k = e / w;
        let run = if t < 0.24 { along(y, SPAN) } else { 1.25 * z };
        if k > 0.80 {
            return gold;
        }
        let s = (run * 1.9 + 0.35 * k).rem_euclid(1.0);
        return if (s % 0.5) < 0.05 {
            gold
        } else if s < 0.5 {
            (red, 0.0, [0.0; 2])
        } else {
            (blue, 0.0, [0.0; 2])
        };
    }
    let bay = (x / (2.0 * BAY)).round() as i32;
    let u = x - bay as f32 * 2.0 * BAY;
    let which = (bay.rem_euclid(2) * 4 + i32::from(u > 0.0) * 2 + i32::from(y > 0.0)) as usize;
    let (page, q) = if of_long { (&hall.long[which], [BAY - u.abs(), along(y, SPAN)]) } else { (&hall.side[which], [SPAN - y.abs(), along(u, BAY)]) };
    let (i, j) = ((q[0] - page.from[0]) / page.step, (q[1] - page.from[1]) / page.step);
    let dot = |i: usize, j: usize| page.dots[j.min(page.size[1] - 1) * page.size[0] + i.min(page.size[0] - 1)];
    let (i, j) = (i.max(0.0) as usize, j.max(0.0) as usize);
    let o = dot(i, j);
    if o.cover == 0.0 {
        return (bone, 0.0, [0.0; 2]);
    }
    let flip = [if u > 0.0 { -1.0 } else { 1.0 }, if y > 0.0 { -1.0 } else { 1.0 }];
    let (hx, hy) = ((dot(i + 1, j).height - o.height) / page.step, (dot(i, j + 1).height - o.height) / page.step);
    (o.albedo, o.metal, if of_long { [hx * flip[0], hy * flip[1]] } else { [hy * flip[0], hx * flip[1]] })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("vault OUT.png [--style NAME] [--view wall] [--size WxH] [--step MM]");
    let (mut style, mut size, mut step, mut near) = (Style::Gilded, (1600usize, 1000usize), 0.005f32, false);
    while let Some(k) = args.next() {
        let v = args.next().expect("a value");
        match k.as_str() {
            "--style" => style = Style::ALL.into_iter().find(|s| s.name() == v).expect("vine, gilded or night"),
            "--size" => size = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).expect("WxH"),
            "--view" => near = v == "wall",
            "--step" => step = v.parse::<f32>().expect("millimetres") / 1000.0,
            _ => panic!("unknown option {k}"),
        }
    }
    let walls = [1, 2].map(|seed| church::Wall { half: BAY, foot: -12.0, top: 7.6, window: WINDOW, seed }.cut(step.max(0.004))).into();
    let pages = |a: f32, b: f32, s: u32| (0..8).map(|k| grow(&panel(a, b, s + k, 3 + k / 4), style).paint(step)).collect::<Vec<_>>();
    let hall = Hall { long: pages(SPAN, BAY, 1), side: pages(BAY, SPAN, 21), walls };
    // up into the vault, or straight at the wall beside a window
    let (eye, look, field) = if near { ([1.2f32, 0.6, -5.6], norm([0.40, -0.86, 0.62]), 1.05f32) } else { ([0.0, -0.35, -9.5], norm([0.50, 0.0, 0.80]), 1.55) };
    let right = norm([look[1], -look[0], 0.0]);
    let up = [right[1] * look[2] - right[2] * look[1], right[2] * look[0] - right[0] * look[2], right[0] * look[1] - right[1] * look[0]];
    let (w, h) = size;
    let mut img = vec![[0u8; 3]; w * h];
    par_rows(&mut img, w, |py, row| {
        for (px, o) in row.iter_mut().enumerate() {
            let mut sum = [0.0f32; 3];
            const AA: u32 = 4;
            for s in 0..AA * AA {
                let sx = (px as f32 + ((s % AA) as f32 + 0.5) / AA as f32) / w as f32 - 0.5;
                let sy = 0.5 - (py as f32 + ((s / AA) as f32 + 0.5) / AA as f32) / h as f32;
                let (fx, fy) = (sx * field, sy * field * h as f32 / w as f32);
                let d = norm(std::array::from_fn(|k| look[k] + right[k] * fx + up[k] * fy));
                let mut t = if d[2] > 0.02 { -eye[2] / d[2] * 0.72 } else { f32::MAX };
                let at = |t: f32| [eye[0] + d[0] * t, eye[1] + d[1] * t, eye[2] + d[2] * t];
                let far = (if d[1] > 0.0 { SPAN - eye[1] } else { -SPAN - eye[1] }) / d[1];
                let mut hit = false;
                while t < far.min(90.0) {
                    let p = at(t);
                    let gap = ceiling(p[0], p[1]) - p[2];
                    if gap <= 0.0 {
                        hit = true;
                        break;
                    }
                    t += (gap * 0.35).clamp(0.02, 0.6);
                }
                if !hit {
                    let c = wall(&hall, eye, d, (py * w + px) as u32, s).unwrap_or([0.1; 3]);
                    for k in 0..3 {
                        sum[k] += c[k].min(1.4);
                    }
                    continue;
                }
                let (mut a, mut b) = (t - 0.6, t);
                for _ in 0..16 {
                    let m = 0.5 * (a + b);
                    let p = at(m);
                    if ceiling(p[0], p[1]) > p[2] { a = m } else { b = m }
                }
                let p = at(b);
                let e = 0.012;
                let g = [(ceiling(p[0] + e, p[1]) - ceiling(p[0] - e, p[1])) / (2.0 * e), (ceiling(p[0], p[1] + e) - ceiling(p[0], p[1] - e)) / (2.0 * e)];
                let (c, metal, tilt) = paint(&hall, p[0], p[1]);
                let n = norm([g[0] + tilt[0], g[1] + tilt[1], -1.0]);
                let q = [p[0], p[1], p[2] - 0.02];
                let mut light = [0.0f32; 3];
                const N: u32 = 6;
                for k in 0..N {
                    let id = (py * w + px) as u32 * 997 + s * 31 + k;
                    let (r1, r2) = pair((py * w + px) as u32, s * N + k);
                    let (ph, r) = (r1 * std::f32::consts::TAU, r2.sqrt());
                    let v = [r * ph.cos(), r * ph.sin(), (1.0 - r2).sqrt()];
                    let tx = norm(if n[0].abs() < 0.8 { [1.0 - n[0] * n[0], -n[0] * n[1], -n[0] * n[2]] } else { [-n[1] * n[0], 1.0 - n[1] * n[1], -n[1] * n[2]] });
                    let ty = [n[1] * tx[2] - n[2] * tx[1], n[2] * tx[0] - n[0] * tx[2], n[0] * tx[1] - n[1] * tx[0]];
                    let l = if metal > 0.5 {
                        let m = dot(d, n);
                        let b = [chance(id ^ 77) - 0.5, chance(id ^ 7_777) - 0.5, chance(id ^ 777) - 0.5];
                        norm(std::array::from_fn(|k| d[k] - 2.0 * m * n[k] + 0.35 * b[k]))
                    } else {
                        std::array::from_fn(|k| tx[k] * v[0] + ty[k] * v[1] + n[k] * v[2])
                    };
                    let i = sees(q, l);
                    for c in 0..3 {
                        light[c] += i[c] / N as f32;
                    }
                }
                // the ribs shade the panels beside them
                let (dr, tr) = ribs(p[0], p[1]);
                let near = (dr - 0.17).min(tr - 0.24).max(0.0);
                let shade = 1.0 - 0.45 * (-near / 0.16).exp() * f32::from(near > 0.0);
                for k in 0..3 {
                    sum[k] += c[k] * light[k] * shade;
                }
            }
            *o = sum.map(|v| {
                let v = v / 16.0 * 1.55;
                (to_srgb(v * (1.0 + v * 0.10) / (1.0 + v * 0.62)) * 255.0 + 0.5) as u8
            });
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(img[y as usize * w + x as usize])).save(&out).expect("save");
}
