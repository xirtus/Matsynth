//! Swatches of snow and ice under a low sun: `snow OUT.png [--wide M]`. Above: powder, wind pack, a groomed run, slush.
//! Below: lumps few to many, a thin layer over rock, a cut 40 cm deep lit through from behind, ice.
use mapsynth::field::par_rows;
use mapsynth::snow::{At, glint, look};

const N: usize = 520;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("snow OUT.png [--wide M]");
    let wide: f32 = if args.next().as_deref() == Some("--wide") { args.next().and_then(|v| v.parse().ok()).expect("a number") } else { 0.6 };
    let (w, h) = (N * 4, N * 2);
    let mut px = vec![[0u8; 3]; w * h];
    par_rows(&mut px, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let mut sum = [0.0f32; 3];
            for s in 0..9 {
                let (u, v) = (((x % N) as f32 + (s % 3) as f32 / 3.0) / N as f32, ((y % N) as f32 + (s / 3) as f32 / 3.0) / N as f32);
                let step = wide / N as f32 * 0.6;
                let put = |a: At| At { p: [u * wide, 0.0, v * wide], px: step, ..a };
                let view = x / N + 4 * (y / N);
                let a = match view {
                    0 => put(At::powder()),
                    1 => put(At { turn: 0.6, ..At::windpack() }),
                    2 => put(At { turn: 0.35, ..At::groomed() }),
                    3 => put(At::slush()),
                    4 => put(At { broken: u, rho: 180.0, ..At::powder() }),
                    5 => put(At { thick: (0.05 * u + 0.012 * mapsynth::snow::look(&At { broken: 1.0, p: [v, 3.0, u], ..At::powder() }).height / 0.01).max(0.0), rho: 220.0, ..At::powder() }),
                    6 => At { p: [u * wide, -v * 0.4, 0.3], n: [0.0, 0.0, 1.0], rho: 160.0, ..put(At::powder()) },
                    _ => put(At::ice()),
                };
                let l = look(&a);
                let sun = [-0.78f32, 0.42, -0.46];
                let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                // Light that went in a little beside comes out here: soft on snow, more so in red.
                let nl: [f32; 3] = [0.24, 0.20, 0.16].map(|s| ((dot(l.normal, sun) + s) / (1.0 + s)).max(0.0));
                let half = [-0.463f32, 0.843, -0.273];
                let m = l.rough * l.rough;
                let hn = dot(l.normal, half).max(0.0);
                let shine = 0.02 * m * m / (3.14 * (hn * hn * (m * m - 1.0) + 1.0).powi(2)) * 0.25;
                let spark = glint([a.p[0], a.p[1] + l.height + 0.0007, a.p[2]], half, step, l.glint);
                for k in 0..3 {
                    let sky = [0.30, 0.38, 0.52][k] * (0.6 + 0.4 * l.normal[1]);
                    let mut c = l.albedo[k] * (1.55 * nl[k] + sky) + (shine + 0.5 * spark) * [1.5, 1.45, 1.35][k];
                    if view == 6 {
                        // sun on the snow above, seen from inside the cut
                        c = l.albedo[k] * 0.5 * sky + 1.1 * (-(v * 0.4) / l.reach[k]).exp();
                    }
                    if view == 7 {
                        c += 0.05 * [0.5, 0.7, 1.0][k] * (1.0 - l.rough);
                    }
                    sum[k] += c / 9.0;
                }
            }
            *o = sum.map(|v| (mapsynth::material::to_srgb((v * 0.62).min(1.0)) * 255.0 + 0.5) as u8);
        }
    });
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(px[y as usize * w + x as usize])).save(&out).expect("save");
}
