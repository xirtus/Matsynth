//! Egyptian signs and walls, drawn and lit: `cargo run --release --example tomb -- signs out.png`
use mapsynth::bas::{Bas, Wall, Work};
use mapsynth::mural::Page;
use mapsynth::signs::{Look, codes, sign, size};

/// A lamp from the upper left, low over the wall, with the shadows it throws, and light from the room.
fn lit(page: &Page, glow: &[f32]) -> image::RgbImage {
    // light of the wall's own lines on the stone round them
    let (w, h) = (page.size[0], page.size[1]);
    let halo = |r: usize| {
        let mut a = glow.to_vec();
        for _ in 0..3 {
            let mut o = vec![0.0f32; w * h];
            mapsynth::field::par_rows(&mut o, w, |y, row| {
                let line = &a[y * w..(y + 1) * w];
                let mut sum: f32 = line[..r.min(w)].iter().sum();
                for (x, v) in row.iter_mut().enumerate() {
                    sum += if x + r < w { line[x + r] } else { 0.0 } - if x > r { line[x - r - 1] } else { 0.0 };
                    *v = sum / (2 * r + 1) as f32;
                }
            });
            let mut p = vec![0.0f32; w * h];
            mapsynth::field::par_rows(&mut p, w, |y, row| {
                for n in y.saturating_sub(r)..=(y + r).min(h - 1) {
                    for (v, s) in row.iter_mut().zip(&o[n * w..(n + 1) * w]) {
                        *v += s / (2 * r + 1) as f32;
                    }
                }
            });
            a = p;
        }
        a
    };
    let shine = glow.iter().any(|g| *g > 0.0);
    let (near, far) = if shine { (halo((0.006 / page.step) as usize + 1), halo((0.05 / page.step) as usize + 1)) } else { (Vec::new(), Vec::new()) };
    let at = |x: i32, y: i32| page.dots[y.clamp(0, h as i32 - 1) as usize * w + x.clamp(0, w as i32 - 1) as usize];
    let sun = {
        let v = [-0.62f32, 0.52, 0.44];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / l)
    };
    let mut img = image::RgbImage::new(w as u32, h as u32);
    let mut rows = vec![[0u8; 3]; w * h];
    mapsynth::field::par_rows(&mut rows, w, |j, row| {
        for (i, out) in row.iter_mut().enumerate() {
            let (x, y) = (i as i32, j as i32);
            let d = at(x, y);
            let dx = (at(x + 1, y).height - at(x - 1, y).height) / (2.0 * page.step);
            let dy = (at(x, y + 1).height - at(x, y - 1).height) / (2.0 * page.step);
            let l = (1.0 + dx * dx + dy * dy).sqrt();
            let n = [-dx / l, -dy / l, 1.0 / l];
            // shadow and open sky, marched over the relief
            let march = |dir: [f32; 2], rise: f32, soft: f32| {
                let mut open = 1.0f32;
                let mut r = 1.0f32;
                while r * page.step < 0.05 {
                    let q = at(x + (dir[0] * r).round() as i32, y + (dir[1] * r).round() as i32).height;
                    let over = (q - d.height - rise * r * page.step) / (soft * r * page.step + 1e-5);
                    open = open.min(1.0 - over.clamp(0.0, 1.0));
                    r = r * 1.18 + 0.4;
                }
                open
            };
            let flat = sun[0].hypot(sun[1]);
            let lamp = (n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2]).max(0.0) * march([sun[0] / flat, sun[1] / flat], sun[2] / flat, 0.16);
            let mut sky = 0.0;
            for a in 0..8 {
                let (s, c) = (a as f32 * std::f32::consts::FRAC_PI_4 + 0.3).sin_cos();
                sky += march([c, s], 0.25, 0.9) * (0.7 + 0.3 * (n[0] * c + n[1] * s)).max(0.0);
            }
            sky *= n[2] / 8.0;
            for (k, out) in out.iter_mut().enumerate() {
                let light = [0.25, 1.0, 0.92][k];
                let own = if shine {
                    let q = j * w + i;
                    light * (3.0 * glow[q] + 0.55 * near[q] + (d.albedo[k] * 5.0 + 0.05) * far[q])
                } else {
                    0.0
                };
                // a polished face mirrors a dim room and the lamp's glare
                let half = {
                    let v = [sun[0], sun[1], sun[2] + 1.0];
                    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    (n[0] * v[0] + n[1] * v[1] + n[2] * v[2]).max(0.0) / l
                };
                let gloss = (1.0 - d.rough).max(0.0);
                let spot = half.powf(4.0 + 90.0 * gloss * gloss) * gloss * lamp.min(1.0) * 1.6;
                let mirror = lerp3(0.04, d.albedo[k], d.metal) * (spot * [2.3, 1.9, 1.4][k] + gloss * (0.35 + 0.9 * (0.5 + 0.5 * n[1]).powi(3)) * sky);
                let dull = 1.0 - d.metal * 0.85;
                let c = own + mirror + dull * d.albedo[k] * (lamp * [2.30, 1.92, 1.45][k] + sky * [0.42, 0.39, 0.37][k]);
                let c = c * (1.0 + c * 0.12) / (1.0 + c * 0.55);
                *out = (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
            }
        }
    });
    for (n, c) in rows.into_iter().enumerate() {
        img.put_pixel((n % w) as u32, (h - 1 - n / w) as u32, image::Rgb(c));
    }
    img
}

fn lerp3(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The wall as a game loads it: `NAME_color.png` (sRGB, roughness in alpha), `NAME_height.png`
/// (16 bit, see the printed line for metres) and, where something shines, `NAME_glow.png`.
fn files(page: &Page, glow: &[f32], name: &str) {
    let [w, h] = page.size;
    let (low, top) = page.dots.iter().fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d.height), b.max(d.height)));
    let dot = |x: u32, y: u32| (h - 1 - y as usize) * w + x as usize;
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let d = &page.dots[dot(x, y)];
        let [r, g, b] = d.albedo.map(|c| byte(mapsynth::material::to_srgb(c.clamp(0.0, 1.0))));
        image::Rgba([r, g, b, byte(d.rough)])
    })
    .save(format!("{name}_color.png"))
    .expect("saved");
    image::ImageBuffer::<image::Luma<u16>, _>::from_fn(w as u32, h as u32, |x, y| image::Luma([((page.dots[dot(x, y)].height - low) / (top - low) * 65535.0 + 0.5) as u16])).save(format!("{name}_height.png")).expect("saved");
    if glow.iter().any(|g| *g > 0.0) {
        image::GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([byte(glow[dot(x, y)])])).save(format!("{name}_glow.png")).expect("saved");
    }
    if page.dots.iter().any(|d| d.metal > 0.5) {
        image::GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([byte(page.dots[dot(x, y)].metal)])).save(format!("{name}_metal.png")).expect("saved");
    }
    println!("height 0 to 1 is {:.4} m; the face of the wall lies at {:.4}", top - low, -low / (top - low));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].clone());
    let what = args.first().map_or("signs", String::as_str);
    let out = args.get(1).expect("where to put the picture");
    let step: f32 = value("--step").map_or(0.0010, |s| s.parse().expect("metres"));
    let mut wall = Wall::default();
    if let Some(age) = value("--age") {
        wall.age = age.parse().expect("0 to 1");
    }
    if args.iter().any(|a| a == "--sunk") {
        wall.work = Work::Sunk;
    }
    let bas = match what {
        "signs" => {
            let all: Vec<&str> = codes().collect();
            let mut b = Bas::new([13.0 * 0.125, (all.len() as f32 / 13.0).ceil() * 0.125]);
            for (n, code) in all.iter().enumerate() {
                let s = size(code);
                let c = [(n % 13) as f32 * 0.125 + 0.0625, (n / 13) as f32 * 0.125 + 0.0625];
                sign(&mut b, code, [c[0] - s[0] * 0.0005, c[1] - s[1] * 0.0005], 0.001, Look::Left);
            }
            b
        }
        "judgement" => mapsynth::tomb::judgement(),
        "west" => mapsynth::chamber::west(),
        "gate" => {
            // painted for a king, and kept dark and dry
            wall.age = 0.22;
            wall.seed = 11 + value("--number").map_or(0, |n| n.parse::<u32>().expect("0 to 5"));
            mapsynth::passage::stretch(wall.seed as usize - 11)
        }
        "room-end" | "room-long" | "room-back" | "night" => {
            wall = Wall { age: 0.20, ground: [0.60, 0.36, 0.10], seed: 31 + what.len() as u32, ..wall };
            match what {
                "room-end" => mapsynth::passage::room_end(),
                "night" => mapsynth::passage::night(),
                _ => mapsynth::passage::room_long(what == "room-back"),
            }
        }
        "hall-west" => {
            wall = Wall::granite();
            mapsynth::hall::west()
        }
        "ages" | "coming" | "pillar" | "sky" => {
            wall = Wall { seed: 50 + what.len() as u32, ..Wall::granite() };
            match what {
                "ages" => mapsynth::clock::ages(),
                "coming" => mapsynth::clock::coming(),
                "pillar" => mapsynth::clock::pillar(),
                _ => mapsynth::clock::sky(),
            }
        }
        "engine" => {
            wall = Wall::granite();
            mapsynth::lost::engine("we came down the river of stars", "wake it with the seventh tone")
        }
        "letters" => {
            wall = Wall::granite();
            let mut b = Bas::new([1.44, 0.72]);
            for (n, c) in ('a'..='z').chain('0'..='9').enumerate() {
                b.figure();
                mapsynth::lost::mark(&mut b, c, [0.08 + 0.1165 * (n % 12) as f32, 0.13 + 0.22 * (n / 12) as f32], 0.042);
            }
            b
        }
        _ => panic!("signs, judgement, west, hall-west, gate, room-end, room-long, room-back, night, ages, coming, pillar, sky, engine or letters"),
    };
    let from = std::time::Instant::now();
    let (page, glow) = bas.carve_lit(&wall, step);
    println!("{} strokes, {} x {} in {:.1} s", bas.strokes(), page.size[0], page.size[1], from.elapsed().as_secs_f32());
    if let Some(name) = value("--files") {
        files(&page, &glow, &name);
    }
    let mut img = lit(&page, &glow);
    if let Some(i) = args.iter().position(|a| a == "--near") {
        // a part of the wall: left, top and width in metres
        let n: Vec<u32> = (1..4).map(|k| (args[i + k].parse::<f32>().expect("metres") / step) as u32).collect();
        img = image::imageops::crop(&mut img, n[0], n[1], n[2], n[2] * 3 / 4).to_image();
    }
    img.save(out).expect("saved");
}
