//! Stained glass, seen against the sky: `glass OUT.png NAME [--wide PIXELS]`.
use mapsynth::material::to_srgb;
use mapsynth::scenes;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, name, rest @ ..] = &args[..] else { panic!("glass OUT.png NAME [--wide PIXELS]") };
    let wide: f32 = match rest {
        [a, n] if a == "--wide" => n.parse().expect("pixels"),
        _ => 1000.0,
    };
    let s = match name.as_str() {
        "heads" => scenes::heads(),
        "figures" => scenes::figures(),
        "nativity" => scenes::nativity(1),
        _ => panic!("no such scene: {name}"),
    };
    let t = std::time::Instant::now();
    let p = s.glaze(1.0, 1.0 / wide);
    println!("{name}: {} shapes and lines, {}x{} in {:.2?}", s.strokes(), p.size[0], p.size[1], t.elapsed());
    let [w, h] = p.size;
    let img = image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
        let d = p.dots[(h - 1 - y as usize) * w + x as usize];
        image::Rgb(d.albedo.map(|c| (to_srgb(c * if d.metal > 0.5 { 0.25 } else { 0.95 }) * 255.0 + 0.5) as u8))
    });
    img.save(out).expect("save");
}
