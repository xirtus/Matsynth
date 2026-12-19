//! Matsynth command line.
//!
//! `matsynth gen [--mats a,b] [--size 1024] [--seed 7] --out DIR`
//!     grow materials and write Poly Haven-named maps (`<scan>_diff_1k.png` ...).
//! `matsynth ab --refs DIR --out DIR [--mats a,b] [--fit]`
//!     grow, (re)fit the tone curves to the scans with --fit, write side-by-side sheets and
//!     a markdown score table (`ab.md`).
//! `matsynth fit --refs DIR --scan NAME --engine bark|rock|ground --size-m M [--name N] [--passes 3] --out DIR`
//!     fit a new preset to a scan: palette, template, shape search, tone. Writes
//!     `presets/<name>.preset` in the crate and an A/B sheet `ab_<name>.png` in DIR.
//! `matsynth preset NAME [--size 1024] --out DIR` grow a shipped preset.
//! `matsynth list` list shipped presets with their scores.
use matsynth::*;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|a| a == k);
    let size: usize = get("--size").and_then(|s| s.parse().ok()).unwrap_or(1024);
    let seed: u64 = get("--seed").and_then(|s| s.parse().ok()).unwrap_or(7);
    let out = PathBuf::from(get("--out").unwrap_or_else(|| "matsynth-out".into()));
    let mats: Vec<Entry> = match get("--mats") {
        Some(l) => l.split(',').map(|n| *MATERIALS.iter().find(|e| e.name == n).unwrap_or_else(|| panic!("unknown material {n}"))).collect(),
        None => MATERIALS.to_vec(),
    };
    let cmd = args.get(1).map(String::as_str).unwrap_or("gen");
    if cmd == "list" {
        for p in presets::all() {
            let s = p.score.unwrap_or([0.0; 4]);
            println!("{:28} {:6} lum {:5.2} slope {:5.2} tilt {:4.1}", p.name, p.engine_name(), s[0], s[1], s[2]);
        }
        return;
    }
    if cmd == "preset" {
        let name = args.get(2).expect("preset NAME");
        // A shipped preset by name, or a .preset file.
        let p = if name.ends_with(".preset") {
            let txt = std::fs::read_to_string(name).expect("read preset file");
            preset::Preset::from_text(&txt).expect("parse preset file")
        } else {
            presets::get(name).unwrap_or_else(|| panic!("unknown preset {name}"))
        };
        std::fs::create_dir_all(&out).expect("out dir");
        let t = std::time::Instant::now();
        let m = p.grow(size);
        eprintln!("{}: {size}^2 grown in {:.2}s", p.name, t.elapsed().as_secs_f32());
        if let Some(refs) = get("--ab") {
            // Side by side with its scan (scan left).
            let target = fit::Target::load(&PathBuf::from(refs), &p.scan, p.align_grain);
            let m = p.grow(target.full.n);
            ab::sheet(&target.full, &ab::Layers::from_material(&m), &out.join(format!("ab_{}.png", p.name)), &p.name);
        }
        m.write(&out, &p.scan).expect("write maps");
        if has("--stack") {
            // The full per-stone stack (masonry): stone ids (16-bit, 0 = joint, no
            // antialiasing) and signed edge distance (16-bit, 0.5 = on the edge, 1 cm span).
            if let preset::Engine::Masonry(mp) = &p.engine {
                let st = matsynth::masonry::grow_stack(mp, size);
                let n = size as u32;
                let id = image::ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_fn(n, n, |x, y| image::Luma([st.id[(y * n + x) as usize].min(65535) as u16]));
                id.save(out.join(format!("{}_id.png", p.scan))).expect("write id");
                let sdf = image::ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_fn(n, n, |x, y| {
                    let d = st.sdf[(y * n + x) as usize];
                    image::Luma([((0.5 + d / 0.02).clamp(0.0, 1.0) * 65535.0) as u16])
                });
                sdf.save(out.join(format!("{}_sdf.png", p.scan))).expect("write sdf");
                eprintln!("{}: stack with {} stones", p.name, st.id.iter().max().copied().unwrap_or(0));
            } else {
                eprintln!("--stack: only masonry knows its stones so far");
            }
        }
        return;
    }
    if cmd == "marks" {
        // Mark statistics of a scan's height map against a synth's.
        let refs = PathBuf::from(get("--refs").expect("--refs DIR"));
        let scan = get("--scan").expect("--scan NAME");
        let align = has("--align");
        let t = fit::Target::load(&refs, &scan, align);
        let disp = t.disp.as_ref().expect("scan needs a disp map");
        let m = if let Some(pn) = get("--preset") {
            presets::get(&pn).unwrap_or_else(|| panic!("unknown preset {pn}")).grow(t.full.n)
        } else {
            grow(&get("--mat").expect("--preset NAME or --mat NAME"), t.full.n, seed).expect("known material")
        };
        let r: usize = get("--radius").and_then(|s| s.parse().ok()).unwrap_or(12);
        for (kind, lbl) in [(marks::Kind::Crack, "cracks"), (marks::Kind::Ridge, "ridges")] {
            let a = marks::stats(&marks::find(disp, kind, r, 6), t.full.n);
            let b = marks::stats(&marks::find(&m.height, kind, r, 6), t.full.n);
            println!("{lbl}\n  scan  {}\n  synth {}\n  distance {:.2}", marks::line(&a), marks::line(&b), marks::distance(&b, &a));
        }
        return;
    }
    if cmd == "fit" {
        let refs = PathBuf::from(get("--refs").expect("--refs DIR"));
        let scan = get("--scan").expect("--scan NAME");
        let name = get("--name").unwrap_or_else(|| scan.clone());
        let engine = get("--engine").expect("--engine bark|rock|ground");
        let size_m: f32 = get("--size-m").and_then(|s| s.parse().ok()).expect("--size-m M");
        let passes: usize = get("--passes").and_then(|s| s.parse().ok()).unwrap_or(3);
        let mut starts = preset::templates(&engine);
        if let Some(tn) = get("--template") {
            starts.retain(|p| p.name == tn);
            assert!(!starts.is_empty(), "unknown template {tn}");
        }
        // Start from a shipped preset instead (with --passes 0: keep its shape, refit only
        // what is measured: crack width, moss, palette, tone).
        if let Some(from) = get("--from") {
            starts = vec![presets::get(&from).unwrap_or_else(|| panic!("unknown preset {from}"))];
        }
        // --set name=value,name=value: fix knobs before fitting (e.g. knots=4).
        if let Some(sets) = get("--set") {
            for kv in sets.split(',') {
                let (k, v) = kv.split_once('=').expect("--set name=value");
                let v: f32 = v.parse().expect("number");
                for p in starts.iter_mut() {
                    let mut found = false;
                    for mut kn in p.knobs() {
                        if kn.name == k {
                            kn.v.set(v);
                            found = true;
                        }
                    }
                    assert!(found, "no knob {k}");
                }
            }
        }
        let target = fit::Target::load(&refs, &scan, starts[0].align_grain);
        let t = std::time::Instant::now();
        let mut log = |l: &str| eprintln!("{name}: {l}");
        let mut p = fit::fit(&name, &scan, starts, &target, size_m, passes, &mut log);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("presets");
        std::fs::create_dir_all(&dir).expect("presets dir");
        std::fs::write(dir.join(format!("{name}.preset")), p.to_text()).expect("write preset");
        std::fs::create_dir_all(&out).expect("out dir");
        let m = p.grow(target.full.n);
        ab::sheet(&target.full, &ab::Layers::from_material(&m), &out.join(format!("ab_{name}.png")), &name);
        let md = ab::report(&format!("{name} vs {scan}"), &ab::stats(&ab::Layers::from_material(&m)), &ab::stats(&target.full));
        std::fs::write(out.join(format!("{name}.md")), md).expect("write md");
        eprintln!("{name}: fitted in {:.0}s", t.elapsed().as_secs_f32());
        return;
    }
    std::fs::create_dir_all(&out).expect("out dir");
    let mut md = String::from("# Matsynth A/B against Poly Haven scans\n\n");
    for e in mats {
        let t = std::time::Instant::now();
        let Some(mut m) = (if cmd == "ab" && has("--fit") { grow_raw(e.name, size, seed) } else { grow(e.name, size, seed) }) else {
            eprintln!("{}: not grown yet", e.name);
            continue;
        };
        let grow_s = t.elapsed().as_secs_f32();
        if cmd == "ab" {
            let refs = PathBuf::from(get("--refs").expect("--refs DIR"));
            let mut scan = ab::Layers::load(&refs, e.scan);
            if e.align_grain {
                let (theta, _) = ab::grain(&scan.lum());
                // Features run perpendicular to the mean gradient; turn them to run along y.
                scan = scan.rotated(theta);
                eprintln!("{}: scan grain turned by {:.1} deg", e.name, theta.to_degrees());
            }
            if has("--fit") {
                let c = calib::Calib::fit(&m.albedo, &m.rough, &scan.albedo, &scan.rough);
                let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fits");
                std::fs::create_dir_all(&dir).expect("fits dir");
                std::fs::write(dir.join(format!("{}.calib", e.name)), c.to_text()).expect("write calib");
                c.apply(&mut m);
            }
            let synth = ab::Layers::from_material(&m);
            ab::sheet(&scan, &synth, &out.join(format!("ab_{}.png", e.name)), e.name);
            let rs = ab::stats(&scan);
            let ss = ab::stats(&synth);
            md += &ab::report(&format!("{} vs {} (grown in {grow_s:.2} s)", e.name, e.scan), &ss, &rs);
            md += "\n";
        }
        m.write(&out, e.scan).expect("write maps");
        eprintln!("{}: {size}^2 grown in {grow_s:.2}s", e.name);
    }
    if cmd == "ab" {
        std::fs::write(out.join("ab.md"), &md).expect("write ab.md");
        println!("{md}");
    }
}
