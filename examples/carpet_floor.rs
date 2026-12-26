//! A carpet on old boards in the light of a window: `carpet_floor OUT.png [--view near] [--size WxH] [--seed N] [DESIGN]`.
use mapsynth::carpet::{Carpet, Design, weave};
use mapsynth::field::par_rows;
use mapsynth::material::to_srgb;
use mapsynth::solid::{At, Matter, look};

type V = [f32; 3];

fn norm(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|v| v / l)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn chance(k: u32) -> f32 {
    let mut h = k.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (((h >> 22) ^ h) >> 8) as f32 / 16_777_216.0
}

/// How far the cloth stands off the boards: it never lies quite flat.
fn lies(c: &Carpet, x: f32, y: f32) -> f32 {
    let hump = |cx: f32, cy: f32, a: f32, w: f32, h: f32| {
        let d = (x - cx) * a.cos() + (y - cy) * a.sin();
        let e = (y - cy) * a.cos() - (x - cx) * a.sin();
        h * (-(d / w).powi(2) - (e / (6.0 * w)).powi(2)).exp()
    };
    let edge = (0.5 * c.size[0] - x.abs()).min(0.5 * c.size[1] - y.abs()).clamp(0.0, 0.05) / 0.05;
    0.0008 + edge * (0.0012 * (1.0 + (x * 5.1 + 1.3 * (y * 2.3).sin()).sin()) + hump(-0.38, -0.62, 0.55, 0.055, 0.016) + hump(0.42, 0.35, 2.2, 0.075, 0.013))
}

/// Height of the carpet over the boards, or 0 where the boards are bare.
fn top(c: &Carpet, x: f32, y: f32, px: f32) -> f32 {
    let d = c.look([x, y], px);
    if d.cover > 0.0 { lies(c, x, y) + d.height } else { 0.0 }
}

/// Oak boards 13 cm wide, their joints out of step.
fn boards(x: f32, y: f32, px: f32) -> (V, V, f32) {
    let (wide, long) = (0.13f32, 1.9f32);
    let row = (y / wide).floor();
    let shift = chance(row as i32 as u32 ^ 0x51) * long;
    let piece = ((x + shift) / long).floor();
    let p = [(x + shift) - (piece + 0.5) * long, y - (row + 0.5) * wide, 0.011];
    let seed = (chance((row as i32 as u32).wrapping_mul(7919) ^ piece as i32 as u32) * 1e6) as u32;
    let l = look(Matter::Floorboard, &At { p, n: [0.0, 0.0, 1.0], half: [0.5 * long, 0.5 * wide, 0.011], seed, px, wear: 0.45, ..At::default() });
    let gap = (0.5 * wide - p[1].abs()).min(0.5 * long - p[0].abs());
    let k = (gap / 0.0012).clamp(0.12, 1.0);
    (l.albedo.map(|c| c * k * 0.55), l.normal, l.rough)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("carpet_floor OUT.png [--view near] [--size WxH] [--seed N] [DESIGN]");
    let (mut size, mut seed, mut near, mut design) = ((1500usize, 1000usize), 0u32, false, Design::Medallion);
    while let Some(k) = args.next() {
        let mut value = || args.next().expect("a value");
        match k.as_str() {
            "--size" => size = value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).expect("WxH"),
            "--seed" => seed = value().parse().expect("a number"),
            "--view" => near = value() == "near",
            name => design = Design::ALL.into_iter().find(|d| d.name() == name).expect("medallion, blossom, star or prayer"),
        }
    }
    let c = weave(design, [1.7, 2.6], seed);
    // from where one stands, or kneels at the corner
    let (eye, to, field): (V, V, f32) = if near { ([-1.02, -1.62, 0.20], [-0.58, -1.12, 0.0], 0.80) } else { ([-1.45, -2.55, 1.45], [0.02, -0.12, 0.0], 0.98) };
    let ahead = norm([to[0] - eye[0], to[1] - eye[1], to[2] - eye[2]]);
    let right = norm(cross(ahead, [0.0, 0.0, 1.0]));
    let up = cross(right, ahead);
    let sun = norm(if near { [0.75, 0.52, 0.36] } else { [0.62, 0.66, 0.48] });
    let (w, h) = size;
    let mut img = vec![[0u8; 3]; w * h];
    par_rows(&mut img, w, |py, row| {
        for (px, o) in row.iter_mut().enumerate() {
            let mut sum = [0.0f32; 3];
            const AA: u32 = 3;
            for s in 0..AA * AA {
                let id = (py * w + px) as u32 * 131 + s;
                let sx = ((px as f32 + ((s % AA) as f32 + 0.5) / AA as f32) / w as f32 - 0.5) * field;
                let sy = (0.5 * h as f32 - py as f32 - ((s / AA) as f32 + 0.5) / AA as f32) / w as f32 * field;
                let d = norm(std::array::from_fn(|k| ahead[k] + right[k] * sx + up[k] * sy));
                if d[2] > -0.02 {
                    continue;
                }
                let at = |t: f32| [eye[0] + d[0] * t, eye[1] + d[1] * t, eye[2] + d[2] * t];
                // through the wool, from just over its highest point
                let mut t = (eye[2] - 0.030) / -d[2];
                let foot = field * t / w as f32 / AA as f32;
                let bare = |p: V| p[0].abs() > 0.5 * c.size[0] + 0.01 || p[1].abs() > 0.5 * c.size[1] + mapsynth::carpet::FRINGE + 0.005;
                let mut last = t;
                let mut wool = false;
                while at(t)[2] > 0.0 {
                    let p = at(t);
                    let over = if bare(p) { p[2] } else { p[2] - top(&c, p[0], p[1], foot) };
                    if over < 0.0 {
                        wool = true;
                        break;
                    }
                    last = t;
                    t += (0.55 * over / -d[2]).clamp(0.25 * foot.max(0.0004), 0.02);
                }
                if wool {
                    for _ in 0..5 {
                        let m = 0.5 * (last + t);
                        let p = at(m);
                        if p[2] > top(&c, p[0], p[1], foot) { last = m } else { t = m }
                    }
                } else {
                    t = eye[2] / -d[2];
                }
                let p = at(t);
                let (base, n, rough) = if wool {
                    let e = foot.max(0.0005);
                    let z = |a: f32, b: f32| top(&c, p[0] + a, p[1] + b, foot);
                    let g = [(z(e, 0.0) - z(-e, 0.0)) / (2.0 * e), (z(0.0, e) - z(0.0, -e)) / (2.0 * e)];
                    // cut ends scatter: their slopes count for less than they measure
                    (c.look([p[0], p[1]], foot).albedo, norm([-0.45 * g[0], -0.45 * g[1], 1.0]), 1.0)
                } else {
                    boards(p[0], p[1], foot)
                };
                // the sun through a window with bars, soft at its edges
                let j = [chance(id) - 0.5, chance(id ^ 0x9e37) - 0.5, chance(id ^ 0x79b9) - 0.5];
                let l = norm(std::array::from_fn(|k| sun[k] + 0.02 * j[k]));
                let q = [p[0] + 1.5 * sun[0] / sun[2], p[1] + 1.5 * sun[1] / sun[2]];
                let run = sun[0].hypot(sun[1]);
                let (a, b) = ((q[0] * sun[1] - q[1] * sun[0]) / run, (q[0] * sun[0] + q[1] * sun[1]) / run);
                let soft = |d: f32| {
                    let t = (d / 0.05 + 0.5).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                };
                let pane = |v: f32, s: f32| soft((0.5 - ((v / s).rem_euclid(1.0) - 0.5).abs()) * s - 0.022);
                let mut lit = if near { 1.0 } else { soft(1.0 - (a + 0.12).abs()) * pane(a + 0.12, 0.50) * pane(b, 0.95) };
                if lit > 0.0 {
                    let mut s = 0.0008;
                    while s < 0.09 {
                        let q = [p[0] + l[0] * s, p[1] + l[1] * s, p[2] + 0.0004 + l[2] * s];
                        if q[2] > 0.034 {
                            break;
                        }
                        let over = if bare(q) { 0.01 } else { q[2] - top(&c, q[0], q[1], foot) };
                        if over < 0.0 {
                            lit *= 0.25;
                            break;
                        }
                        s += (0.6 * over).max(0.0009);
                    }
                }
                let face = dot(n, l).max(0.0);
                // beside the thick edge less of the room is seen
                let mut open = 1.0f32;
                if !wool {
                    for k in 0..6 {
                        let (s, co) = (k as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                        let q = [p[0] + 0.012 * co, p[1] + 0.012 * s];
                        if !bare([q[0], q[1], 0.0]) && top(&c, q[0], q[1], 0.002) > 0.002 {
                            open -= 0.11;
                        }
                    }
                }
                // wool shines along its lean: one end of a carpet is always the lighter
                let sheen = if wool { 1.0 + 0.30 * d[1] + 0.55 * (1.0 + dot(d, n)).powi(3) } else { 1.0 };
                let half = norm([l[0] - d[0], l[1] - d[1], l[2] - d[2]]);
                let gloss = if wool {
                    0.0
                } else {
                    let a = (rough * rough).max(0.02);
                    let k = dot(n, half).max(0.0);
                    let q = k * k * (a * a - 1.0) + 1.0;
                    0.04 * a * a / (std::f32::consts::PI * q * q) * face
                };
                let sky = open * (0.72 + 0.28 * n[2]) * (0.85 + 0.25 * (p[1] * 0.35).tanh());
                for k in 0..3 {
                    let day = [0.42, 0.45, 0.50][k] * sky;
                    let beam = [2.9, 2.4, 1.75][k] * lit;
                    let sheer = if wool { 0.0 } else { 0.05 * (1.0 + dot(d, n)).powi(4) };
                    sum[k] += (base[k] * sheen * (day + beam * face) + beam * gloss + day * sheer * 2.0).min(3.0);
                }
            }
            *o = sum.map(|v| {
                let v = v / 9.0 * 1.5;
                (to_srgb(v * (1.0 + v * 0.12) / (1.0 + v * 0.55)) * 255.0 + 0.5) as u8
            });
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(img[y as usize * w + x as usize])).save(&out).expect("save");
}
