//! Carpets flat on: `carpet OUT.png [--size WxL] [--step MM] [--seed N] [DESIGN ...]`.
use mapsynth::carpet::{Design, weave};
use mapsynth::material::to_srgb;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("carpet OUT.png [--size WxL] [--step MM] [--seed N] [DESIGN ...]");
    let (mut size, mut step, mut seed, mut which) = ([1.7f32, 2.6], 0.004f32, 0u32, Vec::new());
    while let Some(k) = args.next() {
        let mut value = || args.next().expect("a value");
        match k.as_str() {
            "--size" => size = value().split_once('x').and_then(|(w, l)| Some([w.parse().ok()?, l.parse().ok()?])).expect("WxL in metres"),
            "--step" => step = value().parse::<f32>().expect("millimetres") / 1000.0,
            "--seed" => seed = value().parse().expect("a number"),
            name => which.push(Design::ALL.into_iter().find(|d| d.name() == name).expect("medallion, blossom, star or prayer")),
        }
    }
    if which.is_empty() {
        which = Design::ALL.to_vec();
    }
    let pages: Vec<_> = which
        .iter()
        .zip(seed..)
        .map(|(d, seed)| {
            let t = std::time::Instant::now();
            let c = weave(*d, size, seed);
            let tied = t.elapsed();
            let p = c.page(step);
            println!("{}: {} knots tied in {tied:.2?}, {}x{} texels in {:.2?}", d.name(), c.dyes.len(), p.size[0], p.size[1], t.elapsed() - tied);
            p
        })
        .collect();
    let gap = (0.05 / step) as usize;
    let (w, h) = (pages.iter().map(|p| p.size[0] + gap).sum::<usize>() + gap, pages[0].size[1] + 2 * gap);
    let mut img = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([44, 40, 37]));
    let mut x0 = gap;
    for p in &pages {
        for (n, d) in p.dots.iter().enumerate().filter(|(_, d)| d.cover > 0.0) {
            let (i, j) = (n % p.size[0], n / p.size[0]);
            img.put_pixel((x0 + i) as u32, (h - 1 - gap - j) as u32, image::Rgb(d.albedo.map(|c| (to_srgb(c * 1.25) * 255.0 + 0.5) as u8)));
        }
        x0 += p.size[0] + gap;
    }
    img.save(&out).expect("save");
}
