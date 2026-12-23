//! What every solid material promises, whatever the piece, the face or the state.
use matsynth::rng::Rng;
use matsynth::solid::{At, Face, Look, Matter, look};

const HALF: [f32; 3] = [0.3, 0.09, 0.01];

fn at(r: &mut Rng, seed: u32, px: f32) -> At {
    At { p: [r.range(-0.3, 0.3), r.range(-0.09, 0.09), HALF[2]], n: [0.0, 0.0, 1.0], half: HALF, seed, px, ..At::default() }
}

fn mean(m: Matter, px: f32) -> [f64; 3] {
    let mut r = Rng::new(3);
    let mut sum = [0.0; 3];
    for i in 0..4000 {
        let l = look(m, &at(&mut r, i % 9, px));
        (0..3).for_each(|k| sum[k] += f64::from(l.albedo[k]) / 4000.0);
    }
    sum
}

#[test]
fn every_look_is_a_real_surface() {
    let mut r = Rng::new(1);
    for &m in Matter::ALL {
        for face in [Face::Finished, Face::Sawn, Face::Broken] {
            for (burn, wet, wear) in [(0.0, 0.0, 0.0), (0.4, 0.0, 0.0), (1.0, 0.0, 0.5), (0.0, 1.0, 0.0), (1.0, 1.0, 0.0), (0.0, 0.0, 1.0)] {
                for _ in 0..60 {
                    let Look { albedo, normal, rough, height, metal } = look(m, &At { face, burn, wet, wear, ..at(&mut r, 5, 0.0005) });
                    let len: f32 = normal.iter().map(|n| n * n).sum();
                    let ok = albedo.iter().all(|c| (0.003..=0.92).contains(c)) && (0.04..=1.0).contains(&rough);
                    assert!(ok && (len - 1.0).abs() < 1e-3 && normal[2] > 0.0 && height.abs() < 0.02 && (0.0..=1.0).contains(&metal), "{} {face:?} burn {burn} wet {wet} wear {wear}: {albedo:?} {normal:?} {rough} {height}", m.name());
                }
            }
        }
    }
}

/// Far away the detail is gone but the colour is not: nothing jumps as the camera walks off.
#[test]
fn colour_holds_from_near_to_far() {
    let mut bad = Vec::new();
    for &m in Matter::ALL {
        let (near, far) = (mean(m, 0.0001), mean(m, 0.01));
        let off = (0..3).map(|k| (far[k] / near[k] - 1.0).abs()).fold(0.0, f64::max);
        println!("{:13} {off:.3}", m.name());
        if off > 0.08 {
            bad.push(m.name());
        }
    }
    assert!(bad.is_empty(), "colour drifts with distance: {bad:?}");
}

#[test]
fn no_two_pieces_match_and_one_piece_always_does() {
    for &m in Matter::ALL {
        let row = |seed| -> Vec<Look> {
            let mut r = Rng::new(8);
            (0..200).map(|_| look(m, &at(&mut r, seed, 0.0002))).collect()
        };
        let differ = |a: &[Look], b: &[Look]| a.iter().zip(b).any(|(a, b)| a.albedo != b.albedo || a.normal != b.normal || a.rough != b.rough);
        assert!(!differ(&row(1), &row(1)), "{} is not the same twice", m.name());
        assert!(differ(&row(1), &row(2)), "{} pieces 1 and 2 are the same", m.name());
    }
}

#[test]
fn fire_and_water_darken() {
    let sum = |m, burn, wet| -> f32 {
        let mut r = Rng::new(4);
        (0..500).map(|i| look(m, &At { burn, wet, ..at(&mut r, i % 7, 0.001) }).albedo.iter().sum::<f32>()).sum()
    };
    for &m in Matter::ALL {
        let dry = sum(m, 0.0, 0.0);
        // black shingles and glaze have little to lose
        assert!(sum(m, 0.35, 0.0) < dry * 0.98, "{} does not scorch", m.name());
        assert!(sum(m, 0.0, 1.0) <= dry * 1.0001, "{} gets paler when wet", m.name());
    }
}
