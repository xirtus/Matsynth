//! What the ground promises: valid everywhere, layered, steady with distance, and it answers
//! what happens to it.
use matsynth::earth::{Earth, Here, look};
use matsynth::rng::Rng;

fn mean(e: Earth, a: Here) -> [f64; 3] {
    let mut r = Rng::new(9);
    let mut sum = [0.0; 3];
    for _ in 0..3000 {
        let l = look(e, &Here { p: [r.range(0.0, 9.0), a.p[1], r.range(0.0, 9.0)], ..a });
        (0..3).for_each(|k| sum[k] += f64::from(l.albedo[k]) / 3000.0);
    }
    sum
}
fn bright(c: [f64; 3]) -> f64 {
    c.iter().sum()
}

#[test]
fn every_state_is_a_real_surface() {
    let mut r = Rng::new(2);
    for &e in Earth::ALL {
        for i in 0..1500 {
            let n = if i % 3 == 0 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
            let a = Here { p: [r.range(-40.0, 40.0), r.range(-1.0, 1.0), r.range(-40.0, 40.0)], n, deep: r.range(-0.2, 1.0), px: r.range(0.0002, 0.02), loose: r.range(-20.0, 40.0).max(0.0), sat: r.f(), film: r.range(-0.02, 0.02).max(0.0), wear: r.f(), cover: r.f() };
            let l = look(e, &a);
            let len: f32 = l.normal.iter().map(|n| n * n).sum();
            let ok = l.albedo.iter().all(|c| (0.003..=0.92).contains(c)) && (0.04..=1.0).contains(&l.rough) && (len - 1.0).abs() < 1e-3 && l.height.abs() < 0.04;
            assert!(ok, "{} {a:?}: {l:?}", e.name());
        }
    }
}

#[test]
fn colour_holds_from_near_to_far() {
    let mut bad = Vec::new();
    for &e in Earth::ALL {
        for (what, a) in [("bare", Here { deep: 0.05, ..Here::default() }), ("grown", Here { cover: 1.0, ..Here::default() }), ("dug", Here { deep: 0.5, ..Here::default() })] {
            let (near, far) = (mean(e, Here { px: 0.0003, ..a }), mean(e, Here { px: 0.05, ..a }));
            let off = (0..3).map(|k| (far[k] / near[k] - 1.0).abs()).fold(0.0, f64::max);
            println!("{:8}{what:6} {off:.3}", e.name());
            if off > 0.12 {
                bad.push((e.name(), what));
            }
        }
    }
    assert!(bad.is_empty(), "colour drifts with distance: {bad:?}");
}

#[test]
fn it_answers_what_happens() {
    for &e in Earth::ALL {
        let bare = Here { deep: 0.02, ..Here::default() };
        let dry = mean(e, bare);
        assert!(bright(mean(e, Here { sat: 1.0, ..bare })) < 0.85 * bright(dry), "{} does not darken when wet", e.name());
        assert!(bright(mean(e, Here { deep: 0.9, ..bare })) > 1.5 * bright(dry), "{} has no pale subsoil", e.name());
        let grown = mean(e, Here { cover: 1.0, ..Here::default() });
        assert!(grown[1] > grown[0] * 0.95 && dry[1] < dry[0] * 0.95, "{} cover is not green or soil is", e.name());
        let puddle = look(e, &Here { film: 0.03, sat: 1.0, wear: 1.0, ..Here::default() });
        assert!(puddle.rough < 0.06 && puddle.normal[1] > 0.9999, "{} puddle is not flat: {puddle:?}", e.name());
    }
}
