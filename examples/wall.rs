//! A carved church wall, flat on, lit from the upper left: `wall OUT.png [--step MM] [--seed N]`.
//! `--only net|vine|shells|rope|balls|roses|stem --size 1.2x0.8` cuts one ornament instead.
use matsynth::carve::{Band, Field, Ornament};
use matsynth::field::par_rows;
use matsynth::material::to_srgb;

mod church;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("wall OUT.png [--step MM] [--seed N] [--only NAME] [--size WxH]");
    let (mut step, mut seed, mut only, mut size) = (0.006f32, 1u32, String::new(), (1.2f32, 0.8f32));
    while let Some(k) = args.next() {
        let v = args.next().expect("a value");
        match k.as_str() {
            "--step" => step = v.parse::<f32>().expect("millimetres") / 1000.0,
            "--seed" => seed = v.parse().expect("a number"),
            "--only" => only = v,
            "--size" => size = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).expect("WxH in metres"),
            _ => panic!("unknown option {k}"),
        }
    }
    let t = std::time::Instant::now();
    let field = |what| Field { edge: vec![[0.0, 0.0], [size.0, 0.0], [size.0, size.1], [0.0, size.1]], seed }.cut(what, step);
    let band = |what: Band| what.cut(size.1, size.0, seed, step);
    let r = match only.as_str() {
        "" => church::Wall { half: 3.6, foot: -9.0, top: 6.4, window: [1.75, -6.2, 0.9, 4.1], seed }.cut(step),
        "net" => field(Ornament::Net),
        "vine" => field(Ornament::Vine),
        "shells" => field(Ornament::Shells),
        "rope" => band(Band::Rope),
        "balls" => band(Band::Balls),
        "roses" => band(Band::Roses),
        "stem" => band(Band::Vine),
        _ => panic!("no ornament called {only}"),
    };
    println!("{}x{} cut in {:.2?}", r.size[0], r.size[1], t.elapsed());
    let step = r.step;
    let (w, h) = (r.size[0], r.size[1]);
    let mut img = vec![[0u8; 3]; w * h];
    par_rows(&mut img, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let p = [r.from[0] + (x as f32 + 0.5) * step, r.from[1] + ((h - 1 - y) as f32 + 0.5) * step];
            let c = r.at(p);
            let here = r.height(p);
            let n = [(r.height([p[0] - step, p[1]]) - r.height([p[0] + step, p[1]])) / (2.0 * step), (r.height([p[0], p[1] - step]) - r.height([p[0], p[1] + step])) / (2.0 * step)];
            let l = 1.0 / (1.0 + n[0] * n[0] + n[1] * n[1]).sqrt();
            let sun = [-0.52f32, 0.60, 0.61];
            // walk towards the light until something is in the way
            let mut lit = 1.0f32;
            for k in 1..60 {
                let s = 0.008 * k as f32;
                lit = lit.min(((here + 0.003 + s * sun[2] - r.height([p[0] + s * sun[0], p[1] + s * sun[1]])) / (0.05 * s) + 0.5).clamp(0.0, 1.0));
            }
            let direct = ((n[0] * sun[0] + n[1] * sun[1] + sun[2]) * l).max(0.0) * lit;
            let base = if here < church::GLASS + 0.004 { [0.05, 0.07, 0.08] } else { c.albedo };
            let sky = c.open * (0.75 + 0.25 * n[1] * l);
            *o = [0, 1, 2].map(|k| (to_srgb(base[k] * (direct * [1.75, 1.55, 1.25][k] + sky * [0.26, 0.29, 0.34][k])) * 255.0 + 0.5) as u8);
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(img[y as usize * w + x as usize])).save(&out).expect("save");
}
