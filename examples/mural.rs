//! Flat sheets of the painted vault panels: `mural OUT.png [--step MM] [--seed N] [STYLE ...]`.
use mapsynth::ceiling::{Ground, compose};
use mapsynth::material::to_srgb;
use mapsynth::mural::{Style, Web, grow};

/// A quarter-bay panel of a pointed vault laid flat: the wall arch on the left, the diagonal rib
/// on the right, the ridge on top.
fn panel(seed: u32) -> Web {
    let (wide, tall) = (3.4f32, 6.6f32);
    let mut edge = vec![[0.0, 0.0]];
    // the diagonal rib in a developed pointed barrel
    for k in 0..=40 {
        let t = k as f32 / 40.0;
        edge.push([wide * (1.0 - (t * 1.25).cos()) / (1.0 - 1.25f32.cos()) * 0.93 + 0.24, tall * t]);
    }
    edge.push([0.0, tall]);
    Web { edge, root: [0.12, 0.0], heart: [wide * 0.93 + 0.24, tall], seed, note: seed }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("mural OUT.png [--step MM] [--seed N] [STYLE ...]");
    let (mut step, mut seed, mut names) = (0.005f32, 1u32, Vec::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--step" => step = args.next().and_then(|v| v.parse::<f32>().ok()).expect("millimetres") / 1000.0,
            "--seed" => seed = args.next().and_then(|v| v.parse().ok()).expect("a number"),
            _ => names.push(a),
        }
    }
    let mut pages: Vec<_> = Style::ALL
        .iter()
        .filter(|s| names.is_empty() || names.iter().any(|n| n == s.name()))
        .map(|&s| {
            let t = std::time::Instant::now();
            let m = grow(&panel(seed), s);
            let g = t.elapsed();
            let p = m.paint(step);
            println!("{}: {} strokes grown in {:.2?}, {}x{} painted in {:.2?}", s.name(), m.strokes(), g, p.size[0], p.size[1], t.elapsed() - g);
            p
        })
        .collect();
    for (name, ground) in [("angels", Ground::Night), ("day", Ground::Day)] {
        if names.is_empty() || names.iter().any(|n| n == name) {
            let t = std::time::Instant::now();
            let m = compose(&panel(seed), ground);
            pages.push(m.paint(step));
            println!("{name}: {} shapes and lines in {:.2?}", m.strokes(), t.elapsed());
        }
    }
    let (w, h) = (pages[0].size[0], pages[0].size[1]);
    let img = image::RgbImage::from_fn((w * pages.len()) as u32, h as u32, |x, y| {
        let p = &pages[x as usize / w];
        let (i, j) = (x as usize % w, h - 1 - y as usize);
        let d = p.dots[j * w + i];
        let near = |a: usize, b: usize| p.dots[b.min(h - 1) * w + a.min(w - 1)].height;
        let (sx, sy) = ((near(i + 1, j) - d.height) / p.step, (near(i, j + 1) - d.height) / p.step);
        let l = (0.62 * sx - 0.78 * sy + 1.0) / (1.0 + sx * sx + sy * sy).sqrt();
        // gold shows the dim room rather than the lamp
        let lit = d.metal * (0.55 + 2.2 * (l - 1.0) + 0.25 * (3.0 * (x as f32 + y as f32) / h as f32).sin()) + (1.0 - d.metal) * l;
        if d.cover == 0.0 {
            return image::Rgb([24, 24, 27]);
        }
        image::Rgb(d.albedo.map(|c| (to_srgb(c * lit.max(0.0) * 1.1) * 255.0 + 0.5) as u8))
    });
    img.save(&out).expect("save");
}
