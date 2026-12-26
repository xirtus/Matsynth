//! Swatches of what lies under a skin, lit from the side: `tissue OUT.png [--wide M] [--blood 0..1]`.
//! Row by row in the order of [`KINDS`].
use matsynth::field::par_rows;
use matsynth::tissue::{At, Tissue, look};

const N: usize = 440;
const KINDS: [Tissue; 20] = [
    Tissue::Bone, Tissue::SawnBone, Tissue::Gristle, Tissue::Tooth, Tissue::Muscle,
    Tissue::CutMuscle, Tissue::Sinew, Tissue::Fat, Tissue::Gut, Tissue::Colon,
    Tissue::Veil, Tissue::Stomach, Tissue::Liver, Tissue::Lung, Tissue::Kidney,
    Tissue::Spleen, Tissue::Heart, Tissue::Lining, Tissue::Skin, Tissue::Vein,
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("tissue OUT.png [--wide M]").clone();
    let said = |k: &str, or: f32| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(or);
    let (wide, blood) = (said("--wide", 0.08), said("--blood", 0.0));
    let (w, h) = (N * 5, N * 4);
    let mut px = vec![[0u8; 3]; w * h];
    par_rows(&mut px, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let t = KINDS[x / N + 5 * (y / N)];
            let mut sum = [0.0f32; 3];
            for s in 0..4 {
                let (u, v) = (((x % N) as f32 + (s % 2) as f32 * 0.5) / N as f32 - 0.5, ((y % N) as f32 + (s / 2) as f32 * 0.5) / N as f32 - 0.5);
                // A low mound, so that its gleam is seen.
                let n = [0.9 * u, -0.9 * v, 1.0];
                let l = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
                let at = At { p: [u * wide, -v * wide, 0.37], n: n.map(|c| c / l), along: [0.0, 1.0, 0.0], fibre: [u * wide, -v * wide, 0.4], bloody: blood, px: wide / N as f32 * 0.7, ..At::default() };
                let k = look(t, &at);
                let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                let sun = [-0.58f32, 0.52, 0.63];
                let half = [-0.32f32, 0.29, 0.90];
                let m = (k.rough * k.rough).powi(2);
                let hn = dot(k.normal, half).max(0.0);
                let shine = 0.035 * m / (3.14 * (hn * hn * (m - 1.0) + 1.0).powi(2)) * 0.25;
                for c in 0..3 {
                    let soft = ((dot(k.normal, sun) + 0.12) / 1.12).max(0.0);
                    sum[c] += 0.25 * (k.albedo[c] * (1.9 * soft + 0.45 * (0.7 + 0.3 * k.normal[1])) + 3.0 * shine.min(3.0) + 0.02 * (1.0 - k.rough));
                }
            }
            *o = sum.map(|v| (matsynth::material::to_srgb((0.72 * v).min(1.0)) * 255.0 + 0.5) as u8);
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize])).save(&out).expect("save");
}
