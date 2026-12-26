//! Velvet is dark face on and pale along its edge, never sends back more light than it gets, and keeps its tone from near to far.
use mapsynth::pile::{PILES, glance, pile, stand};
use std::f32::consts::{PI, TAU};

fn at(tilt: f32, turn: f32) -> [f32; 3] {
    [tilt.sin() * turn.cos(), tilt.sin() * turn.sin(), tilt.cos()]
}
const N: [f32; 3] = [0.0, 0.0, 1.0];

/// All the light sent to `v` under an even white sky.
fn under_sky(c: &mapsynth::pile::Pile, dye: [f32; 3], way: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let (a, b) = (64, 96);
    let mut s = [0.0; 3];
    for i in 0..a {
        let t = (i as f32 + 0.5) / a as f32 * PI / 2.0;
        for j in 0..b {
            let f = glance(c, dye, way, N, v, at(t, (j as f32 + 0.5) / b as f32 * TAU));
            let w = t.sin() * (PI / 2.0 / a as f32) * (TAU / b as f32);
            s = std::array::from_fn(|k| s[k] + f[k] * w);
        }
    }
    s
}

#[test]
fn dark_face_on_and_pale_along_the_edge() {
    let c = pile("silk velvet").unwrap();
    let dye = [0.30, 0.02, 0.03];
    let (face, edge) = (under_sky(&c, dye, N, at(0.1, 0.0)), under_sky(&c, dye, N, at(1.35, 0.0)));
    println!("face {face:?}\nedge {edge:?}");
    assert!(edge[0] > 1.8 * face[0], "{face:?} {edge:?}");
    // and paler, not only brighter
    assert!(edge[1] / edge[0] > 1.2 * face[1] / face[0], "{face:?} {edge:?}");
    // brushed towards the eye it goes deep, brushed away it goes pale
    let l = at(0.7, 1.57);
    let (to, off) = (glance(&c, dye, at(0.5, 0.0), N, at(0.6, 0.0), l), glance(&c, dye, at(0.5, PI), N, at(0.6, 0.0), l));
    assert!(off[0] > 1.3 * to[0], "{to:?} {off:?}");
}

#[test]
fn no_light_out_of_nothing() {
    for (name, c) in PILES {
        for lean in [0.0, 0.6] {
            for t in [0.0, 0.5, 1.0, 1.3, 1.5] {
                for u in [0.0, 1.5, 3.1] {
                    let s = under_sky(&c, [0.95, 0.5, 0.0], at(lean, 0.0), at(t, u));
                    assert!(s.iter().all(|x| (0.0..1.02).contains(x)), "{name} lean {lean} seen at {t} {u}: {s:?}");
                }
            }
            let (v, l) = (at(0.9, 0.3), at(0.4, 2.0));
            let (a, b) = (glance(&c, [0.4; 3], at(lean, 1.0), N, v, l), glance(&c, [0.4; 3], at(lean, 1.0), N, l, v));
            assert!((a[0] / l[2] - b[0] / v[2]).abs() < 1e-4, "{name}: not the same both ways");
        }
    }
}

#[test]
fn tone_holds_from_near_to_far() {
    for (name, c) in PILES {
        let mean = |px: f32| (0..20_000).map(|i| { let k = i as f32; stand(&c, [(k * 0.618).fract(), (k * 0.755).fract(), 0.0], N, [0.0, -1.0, 0.0], 5, px).tone }).sum::<f32>() / 20_000.0;
        let (near, far) = (mean(0.00004), mean(0.01));
        assert!((near / far - 1.0).abs() < 0.04, "{name}: {near} against {far}");
    }
}
