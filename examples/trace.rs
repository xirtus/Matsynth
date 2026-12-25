//! Traces a scan into a drawing: `trace DIR STEM METRES OUT.png` also paints what it found.
use matsynth::trace::{Scan, direction, trace};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let scan = Scan::load(Path::new(&a[0]), &a[1], a[2].parse().expect("metres")).expect("a scan");
    let t = std::time::Instant::now();
    let (d, _) = trace(&scan, 128);
    println!("{} stones in {:.1} s, bed {:.4} m, rugged {:?}, bed rough {} turn {:?}", d.stones.len(), t.elapsed().as_secs_f32(), d.bed_high, d.rugged, d.bed_rough, d.bed_turn);
    for s in d.stones.iter().take(12) {
        println!("{:.3?} high {:.4} lean {:.3?} dome {:.4} turn {:.3?} coarse {:.2} rough {:.2}", s.at, s.high, s.lean, s.dome, s.turn, s.coarse, s.rough);
    }
    let n = 4096;
    let mut img = image::RgbImage::from_fn(n, n, |x, y| image::Rgb(scan.color[(y * 4096 + x) as usize].map(|c| (c * 255.0) as u8)));
    for s in &d.stones {
        for i in 0..64 {
            let (p, q) = (direction(i), direction((i + 1) % 64));
            let (r, u) = (s.rays[i], s.rays[(i + 1) % 64]);
            for k in 0..60 {
                let f = k as f32 / 60.0;
                let at: [f32; 2] = std::array::from_fn(|m| s.at[m] + p[m] * r * (1.0 - f) + q[m] * u * f);
                let c = at.map(|v| (v / d.size * n as f32).rem_euclid(n as f32) as u32 % n);
                img.put_pixel(c[0], c[1], image::Rgb([255, 40, 0]));
            }
        }
    }
    img.save(&a[3]).expect("saved");
    let mesh = |v: &[[u8; 4]]| {
        image::RgbImage::from_fn(256, 256, |x, y| {
            let c = v[(y * 256 + x) as usize];
            image::Rgb([c[0], c[1], c[2]])
        })
    };
    let mut two = image::RgbImage::new(512, 128);
    image::imageops::replace(&mut two, &mesh(&d.face), 0, 0);
    image::imageops::replace(&mut two, &mesh(&d.bed), 256, 0);
    two.save(a[3].replace(".png", "-mesh.png")).expect("saved");
}
