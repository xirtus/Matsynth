//! Events in, regrown patch out: conservation, determinism, dirty rectangles.
use matsynth::events::{Event, Rect, Surface};

const N: usize = 256;

fn surface() -> Surface {
    let mut s = Surface::new("park_dirt", N).expect("preset");
    s.bake();
    s
}

fn tyre(slip: f32) -> Event {
    Event::TyreSlide { path: vec![[0.3, 0.8], [1.2, 1.0], [2.1, 1.5], [2.6, 2.4]], width: 0.2, load: 3500.0, slip }
}

fn script() -> Vec<Event> {
    vec![
        tyre(0.6),
        Event::Footstep { pos: [1.5, 1.2], heading: 0.4, size: 0.28, weight: 75.0 },
        Event::Splash { pos: [2.0, 1.4], radius: 0.3, water: 4.0, mud: 0.6 },
        Event::Rain { mm: 3.0 },
        Event::Dig { pos: [0.6, 2.4], radius: 0.08, depth: 0.04 },
    ]
}

#[test]
fn fresh_surface_bakes_to_the_grown_material() {
    let mut s = surface();
    s.mark_all();
    s.bake();
    let m = matsynth::presets::get("park_dirt").expect("preset").grow(N);
    assert_eq!(s.albedo(), &m.albedo[..]);
    assert_eq!(s.rough(), &m.rough.d[..]);
    assert_eq!(s.height(), &m.height.d[..]);
}

#[test]
fn rut_conserves_volume() {
    for slip in [0.0, 0.5, 1.0] {
        let mut s = surface();
        // Wet the ground first: deeper ruts.
        s.apply(&Event::Rain { mm: 2.0 });
        s.apply(&tyre(slip));
        let dz = &s.state().dz;
        let net: f64 = dz.iter().map(|&v| v as f64).sum();
        let cut: f64 = dz.iter().filter(|&&v| v < 0.0).map(|&v| -v as f64).sum();
        let deepest = dz.iter().cloned().fold(0.0f32, f32::min);
        let highest = dz.iter().cloned().fold(0.0f32, f32::max);
        assert!(deepest < -0.01, "rut is at least 1 cm deep (slip {slip}: {deepest})");
        assert!(highest > 0.002, "berms rise (slip {slip}: {highest})");
        assert!(net.abs() < 1e-4 * cut, "volume conserved: net {net} vs cut {cut} (slip {slip})");
    }
}

#[test]
fn dig_and_slump_conserve_volume() {
    let mut s = surface();
    s.apply(&Event::Dig { pos: [1.5, 1.5], radius: 0.1, depth: 0.05 });
    s.apply(&tyre(0.3));
    let sum = |s: &Surface| s.state().dz.iter().map(|&v| v as f64).sum::<f64>();
    let cut: f64 = s.state().dz.iter().filter(|&&v| v < 0.0).map(|&v| -v as f64).sum();
    assert!(sum(&s).abs() < 1e-4 * cut, "dig conserves volume");
    s.advance(6.0 * 3600.0);
    assert!(sum(&s).abs() < 1e-3 * cut, "slumping conserves volume: {}", sum(&s));
}

#[test]
fn wet_soil_takes_deeper_footprints() {
    let step = Event::Footstep { pos: [1.5, 1.5], heading: 0.0, size: 0.28, weight: 80.0 };
    let mut dry = surface();
    dry.apply(&step);
    let mut wet = surface();
    wet.apply(&Event::Rain { mm: 10.0 });
    wet.apply(&step);
    let min = |s: &Surface| s.state().dz.iter().cloned().fold(0.0f32, f32::min);
    assert!(min(&wet) < 2.0 * min(&dry), "wet {} vs dry {}", min(&wet), min(&dry));
}

#[test]
fn deterministic() {
    let run = || {
        let mut s = surface();
        for e in script() {
            s.apply(&e);
            s.bake();
        }
        s.advance(3.0 * 3600.0);
        s.bake();
        (s.albedo().to_vec(), s.normal().to_vec(), s.rough().to_vec(), s.height().to_vec(), s.state().clone())
    };
    assert!(run() == run(), "same events, same bits");
}

/// Baked albedo, normal, roughness, height.
type Maps = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<f32>, Vec<f32>);

fn snapshot(s: &Surface) -> Maps {
    (s.albedo().to_vec(), s.normal().to_vec(), s.rough().to_vec(), s.height().to_vec())
}

fn check_covered(before: &Maps, s: &Surface, rects: &[Rect], what: &str) {
    let after = snapshot(s);
    let mut changed = 0;
    for i in 0..N * N {
        if before.0[i] != after.0[i] || before.1[i] != after.1[i] || before.2[i] != after.2[i] || before.3[i] != after.3[i] {
            changed += 1;
            let (x, y) = (i % N, i / N);
            assert!(rects.iter().any(|r| r.contains(x, y)), "{what}: texel ({x}, {y}) changed outside the dirty rects");
        }
    }
    assert!(changed > 0, "{what} changed something");
    // The incremental maps equal a full re-bake of the same state.
    let mut full = s.clone();
    full.mark_all();
    full.bake();
    assert!(snapshot(&full) == after, "{what}: incremental bake equals a full re-bake");
}

#[test]
fn dirty_rects_cover_all_changes() {
    let mut s = surface();
    for (k, e) in script().into_iter().enumerate() {
        let before = snapshot(&s);
        s.apply(&e);
        let rects = s.bake();
        check_covered(&before, &s, &rects, &format!("event {k}"));
        if !matches!(e, Event::Rain { .. }) {
            let area: usize = rects.iter().map(Rect::area).sum();
            assert!(area < N * N, "event {k} re-bakes only part of the tile");
        }
    }
    for hours in [0.5, 3.0, 24.0] {
        let before = snapshot(&s);
        s.advance(hours * 3600.0);
        let rects = s.bake();
        check_covered(&before, &s, &rects, &format!("advance {hours} h"));
    }
}

#[test]
fn events_wrap_across_the_tile_edge() {
    let mut s = surface();
    let size = s.size_m;
    let before = snapshot(&s);
    s.apply(&Event::Footstep { pos: [size - 0.02, 1.0], heading: 0.0, size: 0.28, weight: 75.0 });
    let rects = s.bake();
    check_covered(&before, &s, &rects, "edge footstep");
    assert!(rects.iter().any(|r| r.x == 0) && rects.iter().any(|r| r.x + r.w == N), "both sides of the seam re-baked");
}

#[test]
fn grass_recovers_and_water_dries() {
    let mut s = Surface::new("park_dirt", N).expect("preset");
    s.apply(&Event::Footstep { pos: [1.5, 1.5], heading: 0.0, size: 0.28, weight: 75.0 });
    s.apply(&Event::Splash { pos: [1.0, 1.0], radius: 0.3, water: 6.0, mud: 0.5 });
    let flat = |s: &Surface| s.state().stand.iter().filter(|&&v| v < 0.5).count();
    let wet = |s: &Surface| s.state().moist.iter().map(|&v| v as f64).sum::<f64>();
    let mudwet = |s: &Surface| s.state().mud_wet.iter().map(|&v| v as f64).sum::<f64>();
    let (f0, w0, m0) = (flat(&s), wet(&s), mudwet(&s));
    s.advance(12.0 * 3600.0);
    assert!(flat(&s) < f0 / 4, "grass stands back up: {} -> {}", f0, flat(&s));
    assert!(wet(&s) < w0, "soil dries");
    assert!(mudwet(&s) < 0.05 * m0, "mud coat dries");
}

fn bare_soil(n: usize) -> Surface {
    use matsynth::{field::Field, ground::Top, material::Material};

    let base = Material {
        n,
        size_m: 2.0,
        albedo: vec![[0.25, 0.12, 0.04]; n * n],
        height: Field::new(n, 0.0),
        rough: Field::new(n, 0.8),
    };
    Surface::from_material(base, vec![Top::Soil; n * n])
}

#[test]
fn corner_uploads_match_a_full_bake() {
    // Partial tiles at the right and bottom expose row-stride and wrapping errors.
    let n = 79;
    let mut s = bare_soil(n);
    s.apply(&Event::Footstep { pos: [0.0, 0.0], heading: 0.0, size: 0.28, weight: 75.0 });
    s.apply(&Event::Splash { pos: [0.05, 0.02], radius: 0.08, water: 2.0, mud: 0.4 });
    let mut full = s.clone();
    full.mark_all();
    full.bake();
    let normals = full.material().normals();

    let pending = s.dirty_rects();
    let rects = s.bake();
    assert_eq!(rects, pending);
    assert!(snapshot(&s) == snapshot(&full), "corner bake missed changed texels");
    assert!(s.bake().is_empty(), "a second bake should require no uploads");
    assert!(rects.iter().map(Rect::area).sum::<usize>() < n * n);
    for x in [0, n - 1] {
        for y in [0, n - 1] {
            assert!(rects.iter().any(|r| r.contains(x, y)), "missing corner ({x}, {y})");
        }
    }
    let byte = |v: f32| (v * 255.0 + 0.5) as u8;
    for r in rects {
        let (color, normal) = s.rgba8(r);
        let height = s.height_rect(r);
        assert_eq!((color.len(), normal.len(), height.len()), (4 * r.area(), 4 * r.area(), r.area()));
        for (j, &h) in height.iter().enumerate() {
            let i = (r.y + j / r.w) * n + r.x + j % r.w;
            let [red, green, blue] = full.albedo()[i].map(matsynth::material::to_srgb).map(byte);
            let [x, y, z] = normals[i].map(|v| byte(v * 0.5 + 0.5));
            assert_eq!(&color[4 * j..4 * j + 4], &[red, green, blue, byte(full.rough()[i])]);
            assert_eq!(&normal[4 * j..4 * j + 4], &[x, y, z, 255]);
            assert_eq!(h, full.height()[i]);
        }
    }
}

#[test]
fn repeated_steps_compact_the_soil_and_sink_less() {
    let mut s = bare_soil(65);
    let center = s.height().len() / 2;
    let step = Event::Footstep { pos: [1.0, 1.0], heading: 0.0, size: 0.28, weight: 75.0 };
    s.apply(&step);
    let first = -s.state().dz[center];
    let compact = s.state().compact[center];
    s.apply(&step);
    let second = -s.state().dz[center] - first;
    assert!(0.0 < second && second < first, "first {first}, second {second}");
    let after = s.state().compact[center];
    assert!(0.0 < compact && compact < after && after <= 1.0);
    s.advance(12.0 * 3600.0);
    assert_eq!(s.state().compact[center], after, "compaction persists through recovery");
}

#[test]
fn light_rain_darkens_and_smooths_then_dries_off() {
    let mut s = bare_soil(33);
    let dry = snapshot(&s);
    s.apply(&Event::Rain { mm: 1.0 });
    s.bake();
    assert!(s.albedo()[0][0] < dry.0[0][0]);
    assert!(s.rough()[0] < dry.2[0]);
    assert_eq!(s.height(), dry.3.as_slice(), "light rain soaks in without pooling");
    s.advance(8.0 * 3600.0);
    s.bake();
    assert!(snapshot(&s) == dry, "drying should restore all four maps");
}
