//! Every material grows, is finite, deterministic and tiles.
use matsynth::{grow, MATERIALS};

#[test]
fn materials_grow_deterministic_and_tile() {
    for e in MATERIALS {
        let a = grow(e.name, 256, 3).expect("grows");
        let b = grow(e.name, 256, 3).expect("grows");
        assert_eq!(a.height.d, b.height.d, "{} is deterministic", e.name);
        assert!(a.albedo.iter().flatten().all(|v| v.is_finite() && (0.0..=1.0).contains(v)), "{} albedo in range", e.name);
        assert!(a.rough.d.iter().all(|v| v.is_finite()), "{} roughness finite", e.name);
        // Seam check: the step across the wrap edge is no bigger than typical interior steps.
        let n = a.n;
        let h = &a.height;
        let step = |x0: usize, x1: usize| (0..n).map(|y| (h.d[y * n + x0] - h.d[y * n + x1]).abs()).sum::<f32>() / n as f32;
        let seam = step(n - 1, 0);
        let inner: f32 = (1..n).map(|x| step(x - 1, x)).sum::<f32>() / (n - 1) as f32;
        assert!(seam < 4.0 * inner + 1e-6, "{} tiles across x (seam {seam}, inner {inner})", e.name);
    }
}

/// Mean height step across the top/bottom wrap edge over the mean interior row step.
fn y_seam_ratio(h: &matsynth::field::Field) -> (f32, f32) {
    let n = h.n;
    let step = |y0: usize, y1: usize| (0..n).map(|x| (h.d[y0 * n + x] - h.d[y1 * n + x]).abs()).sum::<f32>() / n as f32;
    let seam = step(n - 1, 0);
    let inner: f32 = (1..n).map(|y| step(y - 1, y)).sum::<f32>() / (n - 1) as f32;
    (seam, inner)
}

#[test]
fn materials_and_presets_tile_across_y() {
    for e in MATERIALS {
        let a = grow(e.name, 256, 3).expect("grows");
        let (seam, inner) = y_seam_ratio(&a.height);
        assert!(seam < 4.0 * inner + 1e-6, "{} tiles across y (seam {seam}, inner {inner})", e.name);
    }
    // At full size: a strip seam on bark was 4-6x the interior step at 1024 but hid at 256.
    for name in ["pine_bark", "bark_brown_02", "medieval_blocks_02"] {
        let p = matsynth::presets::get(name).unwrap_or_else(|| panic!("preset {name}"));
        let m = p.grow(1024);
        let (seam, inner) = y_seam_ratio(&m.height);
        assert!(seam < 2.5 * inner + 1e-6, "preset {name} tiles across y (seam {seam}, inner {inner})");
    }
}

#[test]
fn flora_and_live_surfaces_upload_the_same_layers() {
    use matsynth::{events::{Rect, Surface}, flora_layers, ground::Top};

    let n = 64;
    let tile = Rect { x: 0, y: 0, w: n, h: n };
    let names = ["forest_floor", "bark", "rock_face", "mud_leaves"];
    let layers = flora_layers(n, 7);
    assert_eq!(layers.len(), names.len());
    for (name, (colour, normal)) in names.into_iter().zip(layers) {
        let base = grow(name, n, 7).unwrap();
        let s = Surface::from_material(base, vec![Top::Soil; n * n]);
        let (c, v) = s.rgba8(tile);
        assert!(c == colour, "{name} albedo or roughness");
        assert!(v == normal, "{name} GL normals");
    }
}

#[test]
fn reference_light_uses_gl_normals_and_roughness() {
    use matsynth::{ab::Layers, field::Field};

    // The A/B sun comes from the upper left. The last pair faces the
    // halfway vector between that sun and the camera, catching its highlight.
    let highlight = [-0.3265, 0.3265, 0.8870];
    let mut layers = Layers {
        n: 2,
        albedo: vec![[0.15; 3]; 4],
        normal: vec![[-0.48, 0.64, 0.60], [0.48, -0.64, 0.60], highlight, highlight],
        rough: Field::new(2, 0.9),
    };
    layers.rough.d[2] = 0.3;
    let lit = layers.lit();
    assert!(lit[0][0] > lit[1][0], "slope facing the sun should be brighter");
    assert!(lit[2][0] > lit[3][0], "smoother surface should have a stronger highlight");
}
