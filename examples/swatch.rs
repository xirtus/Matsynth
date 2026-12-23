// SPDX-License-Identifier: MPL-2.0
//! Swatches of cloth from above in slanting light: quick, for judging a pattern, or with `--fold`
//! pushed into soft folds, for judging how it takes the light.
//!
//! `cargo run --release --example swatch -- OUT.png [--wide 0.04] [--size 400] [--row 4] [--fold] NAME...`
use matsynth::cloth::{Knit, Spot, cloth, look};
use matsynth::field::par_rows;
use matsynth::material::to_srgb;
use matsynth::pile::{glance, pile, stand};

type V = [f32; 3];
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|v| v / l)
}
/// Soft folds over a swatch one wide: ridges that bend, fade and run into each other.
fn fold(x: f32, y: f32) -> f32 {
    let ridge = |a: f32, at: f32, w: f32, bow: f32| {
        let (s, c) = a.sin_cos();
        let (p, q) = (x * c + y * s, y * c - x * s);
        let d = (p - at - bow * (q * 2.6).sin()) / (w * (1.0 + 0.45 * q));
        (-d * d).exp()
    };
    0.075 * ridge(0.62, 0.42, 0.095, 0.05) + 0.060 * ridge(0.95, 0.86, 0.085, -0.06) + 0.045 * ridge(0.35, 0.80, 0.060, 0.04) * (1.0 - y) + 0.030 * ridge(1.25, 0.50, 0.05, 0.05) * y + 0.02 * ((x * 3.1 + y * 1.7).sin() * (y * 2.3 - x).cos())
}

fn main() {
    let (mut wide, mut size, mut row, mut folds) = (0.04f32, 400usize, 4usize, false);
    let mut words = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--wide" => wide = it.next().unwrap().parse().unwrap(),
            "--size" => size = it.next().unwrap().parse().unwrap(),
            "--row" => row = it.next().unwrap().parse().unwrap(),
            "--fold" => folds = true,
            _ => words.push(a),
        }
    }
    let out = words.remove(0);
    let row = row.min(words.len());
    let mut sheet = image::RgbImage::new((size * row) as u32, (size * words.len().div_ceil(row)) as u32);
    // key from the upper left, a cooler window at the right, the room
    let lamps = [(norm([-0.62, 0.58, 0.60]), [2.5f32, 2.35, 2.1]), (norm([0.85, 0.10, 0.45]), [0.50, 0.58, 0.72])];
    let eye = [0.0, 0.0, 1.0];
    for (k, name) in words.iter().enumerate() {
        let c = cloth(name).unwrap_or_else(|| panic!("no cloth called {name}"));
        let px = wide / size as f32;
        let plush = (c.pile > 0.0).then(|| pile(if c.gloss > 0.0 || name == "velvet" { "silk velvet" } else { "velour" }).unwrap());
        // show a hole where there are holes
        let from = if c.torn > 0.0 { [0.125 - 0.5 * wide, 0.084 - 0.5 * wide] } else { [0.0; 2] };
        let mut img = vec![[0.0f32; 3]; size * size];
        par_rows(&mut img, size, |y, line| {
            for (x, o) in line.iter_mut().enumerate() {
                let mut sum = [0.0f32; 3];
                for m in 0..4 {
                    let (fx, fy) = (x as f32 + 0.25 + 0.5 * (m % 2) as f32, (size - y) as f32 - 0.25 - 0.5 * (m / 2) as f32);
                    let (qx, qy) = (fx / size as f32, fy / size as f32);
                    let at = |a: f32, b: f32| look(&c, &Spot { uv: [from[0] + (fx + a) * px, from[1] + (fy + b) * px], px: 0.6 * px, seed: 1, ..Default::default() });
                    let l = at(0.0, 0.0);
                    let e = 0.004;
                    let (big, f0) = if folds { ([(fold(qx + e, qy) - fold(qx - e, qy)) / (2.0 * e), (fold(qx, qy + e) - fold(qx, qy - e)) / (2.0 * e)], fold(qx, qy)) } else { ([0.0; 2], 0.08) };
                    let near = 1.0 - 0.5 * folds as u32 as f32 * (0.06 - f0).max(0.0) / 0.06;
                    let g = [(at(0.4, 0.0).height - at(-0.4, 0.0).height) / (0.8 * px), (at(0.0, 0.4).height - at(0.0, -0.4).height) / (0.8 * px)];
                    let soft = 1.0 / (1.0 + 0.25 * (g[0] * g[0] + g[1] * g[1])).sqrt();
                    let n = norm([-big[0] * 1.5 - g[0] * soft, -big[1] * 1.5 - g[1] * soft, 1.0]);
                    let smooth = norm([-big[0] * 1.5, -big[1] * 1.5, 1.0]);
                    let up = 0.5 + 0.5 * n[1];
                    let mut lit: V = std::array::from_fn(|i| l.albedo[i] * near * l.open * [0.50, 0.53, 0.58][i] * (0.55 + 0.7 * up));
                    for (d, power) in lamps {
                        if let Some(p) = plush {
                            let s = stand(&p, [qx * wide, qy * wide, 0.0], if c.wale > 0.0 { n } else { smooth }, [0.0, -1.0, 0.0], 3, px);
                            let b = glance(&p, l.albedo, s.way, smooth, eye, d);
                            (0..3).for_each(|i| lit[i] += b[i] * 3.14 * power[i] * near * if c.wale > 0.0 { 1.25 * l.open * (0.45 + 0.9 * dot(n, d).max(0.0)) } else { 0.35 + 0.65 * l.open });
                            continue;
                        }
                        let nl = dot(n, d).max(0.0);
                        let h = norm([d[0], d[1], d[2] + 1.0]);
                        // smooth fibres shine in a line across themselves
                        let t = norm([l.along[0], l.along[1], -(n[0] * l.along[0] + n[1] * l.along[1]) / n[2].max(0.2)]);
                        let th = dot(t, h);
                        let line = (1.0 - th * th).max(0.0).powf(26.0) * dot(smooth, h).max(0.0).powf(7.0);
                        // wool and brushed cotton: a pale rim
                        let rim = c.sheen * (1.0 - smooth[2]).powi(2) * 1.6;
                        (0..3).for_each(|i| lit[i] += power[i] * near * l.open * (l.albedo[i] * nl * 0.75 + c.gloss * line * nl.sqrt() * (0.10 + 0.55 * l.albedo[i].sqrt()) + rim * nl * l.albedo[i].sqrt() * 0.4));
                    }
                    if l.metal > 0.0 {
                        // silver throws back two bright windows, a dark room and a warm floor
                        let r = [2.0 * n[2] * n[0], 2.0 * n[2] * n[1], 2.0 * n[2] * n[2] - 1.0];
                        let w: f32 = lamps.iter().map(|(d, p)| p[1] * 1.9 * dot(*d, r).max(0.0).powf(9.0)).sum();
                        let room = 0.14 + 0.45 * (0.5 + 0.5 * r[1]).powi(2) + w;
                        lit = std::array::from_fn(|i| lit[i] * (1.0 - l.metal) + l.albedo[i] * room * l.open * near * l.metal);
                    }
                    let bed = if c.knit != Knit::No { [0.10, 0.075, 0.065] } else if c.silver > 1.5 { [0.06, 0.02, 0.05] } else { [0.62, 0.40, 0.31] };
                    let floor = 1.25 * near * smooth[2] * (0.5 + 0.5 * dot(smooth, lamps[0].0).max(0.0));
                    (0..3).for_each(|i| sum[i] += 0.25 * (lit[i] * l.cover + bed[i] * floor * (1.0 - l.cover)));
                }
                *o = sum;
            }
        });
        for (i, p) in img.iter().enumerate() {
            let c = p.map(|v| (to_srgb((v / (1.0 + 0.28 * v)).min(1.0)) * 255.0 + 0.5) as u8);
            sheet.put_pixel((k % row * size + i % size) as u32, (k / row * size + i / size) as u32, image::Rgb(c));
        }
    }
    sheet.save(out).unwrap();
}
