//! Cloth keeps its colour from near to far, hides the threads it should hide, and its hairs stay the same cover when thinned.
use matsynth::cloth::{CLOTHS, Spot, cloth, look};
use matsynth::rng::Rng;
use matsynth::strand::{Fuzz, fuzz, ribbons, thin, tuft};

/// Mean colour (with the holes left out) over a patch at a pixel width.
fn mean(name: &str, px: f32) -> [f32; 3] {
    let c = cloth(name).unwrap();
    let mut r = Rng::new(9);
    let n = 30_000;
    let (mut s, mut all) = ([0.0f32; 3], 0.0);
    for _ in 0..n {
        let l = look(&c, &Spot { uv: [r.range(0.02, 0.34), r.range(0.0, 0.42)], px, ..Default::default() });
        s = std::array::from_fn(|k| s[k] + l.albedo[k] * l.cover);
        all += l.cover;
    }
    s.map(|v| v / all)
}

#[test]
fn colour_holds_from_near_to_far() {
    let mut bad = Vec::new();
    for (name, _) in CLOTHS {
        let far = mean(name, 0.01);
        for px in [0.00003, 0.0002, 0.001] {
            let near = mean(name, px);
            for k in 0..3 {
                let d = (near[k] - far[k]).abs() / (far[k] + 0.01);
                if d > 0.16 {
                    bad.push(format!("{name} at {px}: {near:?} against {far:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_warp_faced_cloth_hides_its_weft() {
    for (name, least) in [("goat hair", 0.93), ("sadu", 0.93)] {
        let c = cloth(name).unwrap();
        let mut r = Rng::new(4);
        // left of the middle the warps count down too, so look only at the right half
        let seen = (0..20_000).filter(|_| look(&c, &Spot { uv: [r.range(0.01, 0.3), r.range(0.01, 0.3)], px: 0.00005, ..Default::default() }).thread >= 0).count();
        assert!(seen as f32 / 20_000.0 > least, "{name}: {seen}");
    }
}

#[test]
fn thinned_hairs_cover_as_much() {
    let area = |s: &[matsynth::strand::Strand]| -> f32 { s.iter().map(|h| h.r * h.at.windows(2).map(|w| (0..3).map(|k| (w[1][k] - w[0][k]).powi(2)).sum::<f32>().sqrt()).sum::<f32>()).sum() };
    let full = fuzz(&Fuzz::WOOL, [0.01, 0.01], 3, &|_, _| 0.0);
    let few = thin(&full, 0.25);
    assert!(few.len() * 3 < full.len());
    assert!((area(&few) / area(&full) - 1.0).abs() < 0.12);
    let t = tuft([0.003, 0.003], 0.007, 0.4, 24, 1);
    let m = ribbons(&t);
    assert!(m.tris.iter().flatten().all(|&i| (i as usize) < m.pos.len()));
    assert!(m.pos.iter().all(|p| p[1] > -0.001 && p[1] < 0.009));
}

#[test]
fn leather_keeps_its_tone_from_near_to_far() {
    for (name, c) in matsynth::hide::HIDES {
        let mean = |px: f32| (0..20_000).map(|i| { let k = i as f32; matsynth::hide::skin(&c, [(k * 0.618).fract(), (k * 0.755).fract(), 0.3], 5, px, 0.0).tone }).sum::<f32>() / 20_000.0;
        let (near, far) = (mean(0.00004), mean(0.01));
        assert!((near / far - 1.0).abs() < 0.04, "{name}: {near} against {far}");
    }
}
