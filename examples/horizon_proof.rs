//! Baked horizon maps against traced shadows on a grown tile: error, cost, and a sheet that
//! shows what the bake holds and what it cannot (a moving ball).
//! `cargo run --release --example horizon_proof -- NAME OUTDIR`
use matsynth::horizon::*;
use matsynth::*;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("cobblestone_square");
    let out = std::path::PathBuf::from(a.get(2).map(String::as_str).unwrap_or("horizon-out"));
    std::fs::create_dir_all(&out).unwrap();
    let n = 1024;
    let m = presets::get(name).expect("preset").grow(n);
    let (lo, top) = m.height.range();
    println!("{name}: {:.1} mm relief over {} m, {n}x{n}", (top - lo) * 1000.0, m.size_m);
    println!("| azimuths | bytes/texel | bake ms (CPU, all cores) | wrong at 10 deg | 20 deg | 45 deg | mean shaded area at 10/20/45 |");
    println!("|---|---|---|---|---|---|---|");
    // Truth on a 256x256 subset, 12 azimuths that fall between baked ones.
    let elevs = [10.0f32, 20.0, 45.0];
    let azims: Vec<f32> = (0..12).map(|k| (k as f32 + 0.37) / 12.0 * std::f32::consts::TAU).collect();
    let g = 256;
    let mut truth = vec![0u8; g * g * 36];
    field::par_rows(&mut truth, g * 36, |j, row| {
        for i in 0..g {
            for (e, el) in elevs.iter().enumerate() {
                for (k, az) in azims.iter().enumerate() {
                    let s = Sun { azim: *az, sin: el.to_radians().sin() };
                    row[i * 36 + e * 12 + k] = traced(&m.height, m.size_m, top, i * 4 + 1, j * 4 + 1, s) as u8;
                }
            }
        }
    });
    for dirs in [4, 8, 16, 32] {
        let t = Instant::now();
        let hz = bake(&m.height, m.size_m, dirs);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let mut wrong = [0usize; 3];
        let mut dark = [0usize; 3];
        for j in 0..g {
            for i in 0..g {
                for (e, el) in elevs.iter().enumerate() {
                    for (k, az) in azims.iter().enumerate() {
                        let s = Sun { azim: *az, sin: el.to_radians().sin() };
                        let lit = truth[(j * g + i) * 36 + e * 12 + k] == 1;
                        dark[e] += !lit as usize;
                        wrong[e] += (lit != (hz.sun(i * 4 + 1, j * 4 + 1, s, 1e-4) > 0.5)) as usize;
                    }
                }
            }
        }
        let pc = |v: usize| 100.0 * v as f64 / (g * g * 12) as f64;
        println!("| {dirs} | {dirs} | {ms:.0} | {:.2}% | {:.2}% | {:.2}% | {:.0}/{:.0}/{:.0}% |", pc(wrong[0]), pc(wrong[1]), pc(wrong[2]), pc(dark[0]), pc(dark[1]), pc(dark[2]));
    }
    let mut hz = bake(&m.height, m.size_m, 16);
    // Relight cost: one full 1024x1024 tile, one core, soft sun.
    let t = Instant::now();
    let mut acc = 0.0f64;
    for k in 0..8 {
        let s = Sun { azim: k as f32, sin: 0.3 };
        for y in 0..n {
            for x in 0..n {
                acc += hz.sun(x, y, s, 0.02) as f64;
            }
        }
    }
    println!("relight: {:.1} ns per texel on one core (mean lit {:.2})", t.elapsed().as_secs_f64() * 1e9 / (8 * n * n) as f64, acc / (8 * n * n) as f64);
    // Trace cost for the same question.
    let t = Instant::now();
    let mut c = 0usize;
    for y in (0..n).step_by(8) {
        for x in (0..n).step_by(8) {
            c += traced(&m.height, m.size_m, top, x, y, Sun { azim: 1.0, sin: 0.3 }) as usize;
        }
    }
    println!("trace:   {:.0} ns per texel on one core ({c} lit)", t.elapsed().as_secs_f64() * 1e9 / (n * n / 64) as f64);
    // A 6 cm hole dug into the tile, then baked again only where it can matter.
    let mut h2 = m.height.clone();
    let r = (0.03 / m.size_m * n as f32) as i32;
    let (cx, cy) = (n as i32 / 2, n as i32 / 2);
    for y in -r..=r {
        for x in -r..=r {
            let d = ((x * x + y * y) as f32).sqrt() / r as f32;
            if d < 1.0 {
                *h2.at_mut(cx + x, cy + y) -= 0.012 * (1.0 - d * d);
            }
        }
    }
    let t = Instant::now();
    let count = rebake(&mut hz, &h2, m.size_m, (cx - r, cy - r), (cx + r, cy + r), 64);
    println!("dig a 6 cm hole: {count} texels baked again in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);

    // Sheet: traced | baked | baked + ball missing | baked + analytic ball, top row 12 deg;
    // second row the baked tile at four more suns.
    let hz = bake(&m.height, m.size_m, 16);
    let nor = m.normals();
    let cav = stack::cavity(&m);
    let w = 480usize;
    let gap = 8usize;
    let br = 0.045f32;
    let bc = [w as f32 * 0.5 * m.size_m / n as f32, w as f32 * 0.5 * m.size_m / n as f32, top + br];
    let mut sheet = image::RgbImage::from_pixel((4 * w + 3 * gap) as u32, (2 * w + gap) as u32, image::Rgb([255; 3]));
    let suns = [(200.0f32, 12.0f32), (200.0, 12.0), (200.0, 24.0), (200.0, 24.0), (20.0, 8.0), (80.0, 20.0), (150.0, 45.0), (300.0, 14.0)];
    for (p, (az, el)) in suns.iter().enumerate() {
        let s = Sun { azim: az.to_radians(), sin: el.to_radians().sin() };
        let c = el.to_radians().cos();
        let l = [s.azim.cos() * c, s.azim.sin() * c, s.sin];
        for y in 0..w {
            for x in 0..w {
                let i = y * n + x;
                let pt = [x as f32 * m.size_m / n as f32, y as f32 * m.size_m / n as f32, m.height.d[i]];
                let ball_panel = p == 2 || p == 3;
                let (dx, dy) = (pt[0] - bc[0], pt[1] - bc[1]);
                let in_ball = ball_panel && dx * dx + dy * dy < br * br;
                let mut lit = if p == 0 { traced(&m.height, m.size_m, top, x, y, s) as u8 as f32 } else { hz.sun(x, y, s, 0.012) };
                if p == 3 && ball_blocks(pt, bc, br, s) {
                    lit = 0.0;
                }
                let col = if in_ball {
                    let z = (br * br - dx * dx - dy * dy).sqrt();
                    let k = 1.7 * ((dx * l[0] + dy * l[1] + z * l[2]) / br).max(0.0) + 0.2;
                    [0.55 * k, 0.16 * k, 0.08 * k]
                } else {
                    let nn = nor[i];
                    let k = 1.7 * (nn[0] * l[0] - nn[1] * l[1] + nn[2] * l[2]).max(0.0) * lit + 0.24 * cav.d[i];
                    let al = m.albedo[i];
                    [al[0] * k * 1.05, al[1] * k, al[2] * k * 0.95]
                };
                let (ox, oy) = ((p % 4) * (w + gap), (p / 4) * (w + gap));
                sheet.put_pixel((ox + x) as u32, (oy + y) as u32, image::Rgb([0, 1, 2].map(|q| (material::to_srgb((col[q] * 1.7).min(1.0)) * 255.0 + 0.5) as u8)));
            }
        }
    }
    sheet.save(out.join(format!("horizon_{name}.png"))).unwrap();
}
