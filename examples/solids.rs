//! Swatches of the solid materials: `solids OUT.png [--burn B] [--wet W] [--wear W] [--wide M] [--flat] [MATTER ...]`.
//! `--flat` draws the plain colour, without light, to hold against a scan.
//! A row for each: 30 cm (or `--wide` metres) of its good side, 5 cm close up, the end sawn off, the end snapped off.
use matsynth::field::par_rows;
use matsynth::solid::{At, Face, Look, Matter, look};

const N: usize = 360;

/// Half the size of a usual piece (m).
fn half(m: Matter) -> [f32; 3] {
    match m {
        Matter::Pine => [1.2, 0.070, 0.019],
        Matter::Oak => [0.6, 0.041, 0.0095],
        Matter::Maple | Matter::PaintedWood => [0.6, 0.060, 0.0095],
        Matter::FibreCement => [1.8, 0.105, 0.004],
        Matter::Osb => [1.2, 0.6, 0.0055],
        Matter::Drywall => [1.2, 0.6, 0.00635],
        Matter::Brick => [0.097, 0.046, 0.0285],
        Matter::Mortar => [0.1, 0.05, 0.005],
        Matter::Concrete => [1.5, 0.6, 0.05],
        Matter::Shingle => [0.5, 0.07, 0.0022],
        Matter::Tile => [0.076, 0.0381, 0.004],
        Matter::Batt => [0.6, 0.19, 0.045],
        Matter::Carpet => [1.8, 1.2, 0.007],
        Matter::Linen => [0.7, 1.0, 0.0004],
        Matter::Leather => [0.5, 0.4, 0.0009],
        Matter::Granite | Matter::Quartz => [1.2, 0.32, 0.015],
        Matter::Porcelain => [0.25, 0.2, 0.006],
        Matter::BrushedSteel => [0.45, 0.3, 0.0006],
        Matter::Chrome => [0.1, 0.012, 0.004],
        Matter::Aluminium => [0.6, 0.025, 0.0015],
        Matter::MillSteel => [1.5, 0.075, 0.005],
        Matter::Felt => [1.0, 0.45, 0.0008],
        Matter::Housewrap => [1.4, 1.35, 0.0003],
        Matter::Stone => [0.14, 0.055, 0.02],
        Matter::Floorboard => [1.22, 0.066, 0.011],
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("solids OUT.png [--burn B] [--wet W] [--wear W] [--wide M] [--flat] [MATTER ...]");
    let (mut burn, mut wet, mut wear, mut first, mut flat, mut names) = (0.0f32, 0.0f32, 0.0f32, 0.30f32, false, Vec::new());
    while let Some(a) = args.next() {
        let mut num = || args.next().and_then(|v| v.parse().ok()).expect("a number");
        match a.as_str() {
            "--burn" => burn = num(),
            "--wet" => wet = num(),
            "--wear" => wear = num(),
            "--wide" => first = num(),
            "--flat" => flat = true,
            _ => names.push(a),
        }
    }
    let list: Vec<Matter> = Matter::ALL.iter().copied().filter(|m| names.is_empty() || names.iter().any(|n| n == m.name())).collect();
    let lit = |l: Look, n| if flat { l.albedo } else { shade(&l, n, [-0.50, 0.42, 0.757], [0.0, 0.0, 1.0]) };
    let (w, h) = (N * 4, N * list.len());
    let mut px = vec![[0u8; 3]; w * h];
    par_rows(&mut px, w, |y, row| {
        let m = list[y / N];
        let half = half(m);
        for (x, o) in row.iter_mut().enumerate() {
            let view = x / N;
            let (u, v) = ((x % N) as f32 / N as f32 - 0.5, 0.5 - (y % N) as f32 / N as f32);
            // end views fit the piece
            let wide = [first, 0.05, (2.1 * half[1]).min(0.10), (2.1 * half[1]).min(0.10)][view];
            let step = wide / N as f32;
            let mut sum = [0.0f32; 3];
            for s in 0..4 {
                let (a, b) = (u * wide + (s % 2) as f32 * 0.5 * step, v * wide + (s / 2) as f32 * 0.5 * step);
                let c = if view < 2 {
                    // several pieces side by side, butted like boards or tiles
                    let cell = [((a + half[0] * 0.3) / (2.0 * half[0])).round(), (b / (2.0 * half[1])).round()];
                    let p = [a + half[0] * 0.3 - cell[0] * 2.0 * half[0], b - cell[1] * 2.0 * half[1], half[2]];
                    let gap = (half[0] - p[0].abs()).min(half[1] - p[1].abs()) < 0.0006;
                    let seed = 11 + (cell[0] * 31.0 + cell[1] * 7.0) as i32 as u32;
                    let l = look(m, &At { p, half, seed, px: step * 0.5, burn, wet, wear, ..At::default() });
                    if gap { [0.02; 3] } else { lit(l, l.normal) }
                } else if b.abs() > half[2] || a.abs() > half[1] {
                    [0.10, 0.11, 0.12]
                } else {
                    let face = if view == 2 { Face::Sawn } else { Face::Broken };
                    let l = look(m, &At { p: [half[0] * 0.8, a, b], n: [1.0, 0.0, 0.0], half, seed: 11, px: step * 0.5, face, burn, wet, wear, ..At::default() });
                    lit(l, [l.normal[1], l.normal[2], l.normal[0]])
                };
                for k in 0..3 {
                    sum[k] += c[k] * 0.25;
                }
            }
            *o = sum.map(|v| (matsynth::material::to_srgb(v) * 255.0 + 0.5) as u8);
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize])).save(&out).expect("save");
    println!("{out}: {}", list.iter().map(|m| m.name()).collect::<Vec<_>>().join(", "));
}

fn shade(l: &Look, n: [f32; 3], sun: [f32; 3], eye: [f32; 3]) -> [f32; 3] {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let h: [f32; 3] = std::array::from_fn(|i| sun[i] + eye[i]);
    let nh = (dot(n, h) / dot(h, h).sqrt()).max(0.0);
    let a2 = l.rough.powi(4);
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let spec = a2 / (4.0 * d * d).max(1e-6);
    let nl = dot(n, sun).max(0.0);
    let sky = 0.30 + 0.12 * n[2] + 0.10 * n[1];
    // a metal mirrors a room: bright above, dark below, blurred by its roughness
    let r = 2.0 * n[2] * n[1];
    let t = ((r / (0.05 + l.rough) + 1.0) * 0.5).clamp(0.0, 1.0);
    let room = 0.16 + 0.75 * t * t * (3.0 - 2.0 * t);
    std::array::from_fn(|k| {
        let c = l.albedo[k];
        let (body, f0) = (c * (1.0 - l.metal), 0.04 + (c - 0.04) * l.metal);
        nl * 0.95 * (body + (f0 * spec).min(4.0)) + sky * body + room * c * l.metal
    })
}
