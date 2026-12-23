// SPDX-License-Identifier: MPL-2.0
//! Cloth under the magnifier: the weave as real relief and its loose hairs as real strands, path traced.
//!
//! `cargo run --release --example cloth -- OUT.png [--wide 0.03] [--size 900x600] [--samples 48] [--low] NAME...`
use matsynth::cloth::{Cloth, Spot, cloth, look};
use matsynth::field::par_rows;
use matsynth::light::{Sky, path_trace};
use matsynth::material::to_srgb;
use matsynth::mesh::{Mesh, V3, v3};
use matsynth::object::Scene;
use matsynth::rng::Rng;
use matsynth::bvh::Ray;
use matsynth::strand::{Fuzz, fuzz, tubes};

fn sheet(c: &Cloth, w: f32, d: f32, step: f32, roll: &(dyn Fn(f32, f32) -> f32 + Sync)) -> Mesh {
    let (nx, nz) = ((w / step) as usize, (d / step) as usize);
    let mut h = vec![[0.0f32; 2]; (nx + 1) * (nz + 1)];
    par_rows(&mut h, nx + 1, |j, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let uv = [(i as f32 / nx as f32 - 0.5) * w, (j as f32 / nz as f32 - 0.5) * d];
            let l = look(c, &Spot { uv, px: step, ..Default::default() });
            *o = [l.height + roll(uv[0], uv[1]), l.cover];
        }
    });
    let mut m = Mesh::default();
    for j in 0..=nz {
        for i in 0..=nx {
            let uv = [(i as f32 / nx as f32 - 0.5) * w, (j as f32 / nz as f32 - 0.5) * d];
            m.pos.push(v3(uv[0], h[j * (nx + 1) + i][0], uv[1]));
            m.uv.push(uv);
        }
    }
    for j in 0..nz {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            if h[a][1] < 0.5 {
                continue;
            }
            let (a, b) = (a as u32, (a + nx + 1) as u32);
            m.tris.push([a, b, a + 1]);
            m.tris.push([a + 1, b, b + 1]);
        }
    }
    m.compute_normals();
    m
}

fn main() {
    let mut names = Vec::new();
    let (mut out, mut wide, mut size, mut samples, mut low) = (None, 0.03f32, [900usize, 600], 48usize, false);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--wide" => wide = it.next().unwrap().parse().unwrap(),
            "--samples" => samples = it.next().unwrap().parse().unwrap(),
            "--low" => low = true,
            "--size" => {
                let s = it.next().unwrap();
                let (x, y) = s.split_once('x').unwrap();
                size = [x.parse().unwrap(), y.parse().unwrap()];
            }
            _ if out.is_none() => out = Some(a),
            _ => names.push(a),
        }
    }
    let out = out.expect("OUT.png");
    let n = names.len();
    let mut sheet_img = image::RgbImage::new(size[0] as u32, (size[1] * n) as u32);
    for (k, name) in names.iter().enumerate() {
        let c = cloth(name).unwrap_or_else(|| panic!("no cloth called {name}"));
        let step = (wide / 1100.0).max(c.fibre * 0.4);
        // a soft roll, so that the light grazes and the edge shows its hairs
        let roll = |x: f32, z: f32| wide * 0.10 * ((-(z + 0.25 * wide + 0.12 * x).powi(2) / (0.030 * wide * wide)).exp());
        let (w, d) = (wide * 1.25, wide * 1.25);
        let base = sheet(&c, w, d, step, &roll);
        let f = if c.felt { Fuzz::FELT } else if name == "goat hair" { Fuzz::GOAT } else { let f = Fuzz::WOOL; Fuzz { dense: f.dense * c.nap / 0.35, ..f } };
        let top = |x: f32, z: f32| look(&c, &Spot { uv: [x, z], px: step * 4.0, ..Default::default() }).height.max(0.0) + roll(x, z);
        let hs = if c.nap > 0.0 { fuzz(&f, [w, d], 5, &top) } else { vec![] };
        let hair = tubes(&hs);
        let tones: Vec<f32> = hair.uv.iter().map(|u| u[1]).collect();
        let hm = Mesh { pos: hair.pos.iter().map(|p| V3::from_arr(*p)).collect(), nrm: hair.nrm.iter().map(|p| V3::from_arr(*p)).collect(), uv: hair.pos.iter().map(|p| [p[0], p[2]]).collect(), tris: hair.tris.clone() };
        println!("{name}: {} triangles of cloth, {} hairs", base.tris.len(), hs.len());
        let scene = Scene::new(if hm.tris.is_empty() { vec![base] } else { vec![base, hm] });
        let sun = if low { v3(-0.9, 0.22, -0.55) } else { v3(-0.75, 0.62, 0.30) };
        let sky = Sky::new(sun, v3(3.4, 3.0, 2.5), v3(0.55, 0.62, 0.75), v3(0.50, 0.50, 0.50));
        let eye = v3(0.0, wide * 0.95, wide * 1.15);
        let aim = v3(0.0, 0.0, -0.05 * wide);
        let f = (aim - eye).norm();
        let r = f.cross(v3(0.0, 1.0, 0.0)).norm();
        let u = r.cross(f);
        let [sx, sy] = size;
        let mut img = vec![V3::default(); sx * sy];
        par_rows(&mut img, sx, |y, row| {
            let mut rng = Rng::new((y * 7919 + k) as u64);
            for (x, o) in row.iter_mut().enumerate() {
                let mut l = V3::default();
                for _ in 0..samples {
                    let a = ((x as f32 + rng.f()) / sx as f32 - 0.5) * 0.66;
                    let b = (0.5 - (y as f32 + rng.f()) / sy as f32) * 0.66 * sy as f32 / sx as f32;
                    let d = (f + r * a + u * b).norm();
                    l += path_trace(&scene, &sky, Ray { o: eye, d }, &mut rng, 5, &|sp| {
                        if sp.obj == 0 {
                            (V3::from_arr(look(&c, &Spot { uv: sp.uv, px: step, ..Default::default() }).albedo), sp.n)
                        } else {
                            let t = tones[scene.objects[1].tris[sp.tri][0] as usize];
                            let base = look(&c, &Spot { uv: sp.uv, px: 0.004, ..Default::default() }).albedo;
                            let odd = t < c.odd * 2.0;
                            (V3::from_arr(if odd { c.dye[2] } else { base.map(|v| (v * (1.0 + 0.9 * t)).min(0.9)) }), sp.n)
                        }
                    });
                }
                *o = l * (1.0 / samples as f32);
            }
        });
        for (i, p) in img.iter().enumerate() {
            let c = p.arr().map(|v| (to_srgb((v * 0.85).min(1.0)) * 255.0 + 0.5) as u8);
            sheet_img.put_pixel((i % sx) as u32, (i / sx + k * sy) as u32, image::Rgb(c));
        }
    }
    sheet_img.save(out).unwrap();
}
