//! Painted panels: sound at every point, the same each time, the same from near and far.
use matsynth::mural::{Page, Style, Web, grow};

fn panel(seed: u32) -> Web {
    Web { edge: vec![[0.0, 0.0], [1.2, 1.6], [2.6, 5.0], [0.0, 5.0]], root: [0.0, 0.0], heart: [2.6, 5.0], seed, note: 2 }
}

fn mean(p: &Page) -> [f32; 3] {
    let on: Vec<_> = p.dots.iter().filter(|d| d.cover > 0.0).collect();
    [0, 1, 2].map(|k| on.iter().map(|d| d.albedo[k]).sum::<f32>() / on.len() as f32)
}

#[test]
fn every_texel_is_a_real_surface() {
    for style in Style::ALL {
        let page = grow(&panel(3), style).paint(0.01);
        let on = page.dots.iter().filter(|d| d.cover > 0.0).count() as f32 * page.step * page.step;
        // the panel's own area
        let edge = panel(3).edge;
        let area: f32 = (0..edge.len()).map(|k| (edge[k], edge[(k + 1) % edge.len()])).map(|(a, b)| 0.5 * (a[0] * b[1] - b[0] * a[1])).sum();
        assert!((on - area).abs() < 0.02 * area, "{}: painted {on} m2 of {area}", style.name());
        for d in &page.dots {
            assert!(d.albedo.iter().all(|c| (0.0..=1.0).contains(c)), "{}: {d:?}", style.name());
            assert!((0.04..=1.0).contains(&d.rough) && (0.0..=1.0).contains(&d.metal) && d.height.abs() < 0.01, "{}: {d:?}", style.name());
        }
    }
}

#[test]
fn a_seed_is_a_painting() {
    let paint = |seed| grow(&panel(seed), Style::Gilded).paint(0.02).dots;
    assert!(paint(5) == paint(5));
    assert!(paint(5) != paint(6));
}

#[test]
fn colour_holds_from_near_to_far() {
    for style in Style::ALL {
        let m = grow(&panel(4), style);
        let (near, far) = (mean(&m.paint(0.003)), mean(&m.paint(0.02)));
        for k in 0..3 {
            assert!((near[k] - far[k]).abs() < 0.08 * near[k] + 0.004, "{}: {near:?} near, {far:?} far", style.name());
        }
    }
}
