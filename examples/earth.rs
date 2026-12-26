//! Swatches of the ground: `earth OUT.png [--wide M] [SOIL ...]`. A row for each, 70 cm wide unless told: overgrown on
//! the left to trodden bare on the right; the same drying from a puddle to dust; a trench wall
//! 70 cm deep; loose spoil.
use mapsynth::earth::{Earth, Here, look};
use mapsynth::field::par_rows;

const N: usize = 480;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("earth OUT.png [--wide M] [SOIL ...]");
    let (mut wide, mut names) = (0.7f32, Vec::new());
    while let Some(a) = args.next() {
        if a == "--wide" {
            wide = args.next().and_then(|v| v.parse().ok()).expect("a number");
        } else {
            names.push(a);
        }
    }
    let list: Vec<Earth> = Earth::ALL.iter().copied().filter(|e| names.is_empty() || names.iter().any(|n| n == e.name())).collect();
    let (w, h) = (N * 4, N * list.len());
    let mut px = vec![[0u8; 3]; w * h];
    par_rows(&mut px, w, |y, row| {
        let e = list[y / N];
        for (x, o) in row.iter_mut().enumerate() {
            let (view, step) = (x / N, wide / N as f32);
            let mut sum = [0.0f32; 3];
            for s in 0..4 {
                let (u, v) = (((x % N) as f32 + (s % 2) as f32 * 0.5) / N as f32, ((y % N) as f32 + (s / 2) as f32 * 0.5) / N as f32);
                let flat = Here { p: [u * wide, 0.0, v * wide], px: step * 0.5, ..Here::default() };
                let a = match view {
                    0 => Here { cover: 1.0 - 0.9 * u, wear: ((u - 0.55) * 3.0).clamp(0.0, 1.0), deep: 0.012 * ((u - 0.55) * 3.0).clamp(0.0, 1.0), ..flat },
                    1 => Here { sat: (1.25 - 1.4 * u).clamp(0.0, 1.0), film: (0.009 - 0.028 * u).max(0.0), wear: 0.25, deep: 0.012, ..flat },
                    2 => Here { p: [u * wide, -v * wide, 0.3], n: [0.0, 0.0, 1.0], deep: v * wide, sat: 0.25, ..flat },
                    _ => Here { loose: 40.0, deep: -0.03, ..flat },
                };
                let l = look(e, &a);
                // light from the upper left, the wall lit from the same side
                let sun = if view == 2 { [-0.50, 0.45, 0.74] } else { [-0.55, 0.70, -0.46] };
                let nl = (l.normal[0] * sun[0] + l.normal[1] * sun[1] + l.normal[2] * sun[2]).max(0.0);
                let shine = if view == 1 { 0.10 * (1.0 - l.rough).powi(6) } else { 0.0 };
                for k in 0..3 {
                    sum[k] += 0.25 * (l.albedo[k] * (2.6 * nl + 0.75) + shine * [0.8, 0.9, 1.0][k]);
                }
            }
            *o = sum.map(|v| (mapsynth::material::to_srgb(v) * 255.0 + 0.5) as u8);
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize])).save(&out).expect("save");
}
