//! Carpets: drawn for their size, sound wool everywhere, the same colour from near and far.
use mapsynth::carpet::{Design, FRINGE, weave};

#[test]
fn every_design_turns_its_corners_at_any_size() {
    for design in Design::ALL {
        for size in [[0.8f32, 1.3f32], [1.7, 2.6], [3.0, 2.4]] {
            let c = weave(design, size, 1);
            let [n, m] = c.knots;
            assert_eq!(c.dyes.len(), n * m);
            // the flower in each corner of the great border is the same one
            let b = size[0].min(size[1]) * if design == Design::Prayer { 0.20 } else { 0.165 };
            let r = (0.2 * b * n as f32 / size[0]) as usize;
            let at = [(0.5 * b * n as f32 / size[0]) as usize, (0.5 * b * m as f32 / size[1]) as usize];
            let mut other = 0;
            for j in at[1] - r..at[1] + r {
                for i in at[0] - r..at[0] + r {
                    let d = c.dyes[j * n + i];
                    other += [(n - 1 - i, j), (i, m - 1 - j), (n - 1 - i, m - 1 - j)].iter().filter(|(i, j)| c.dyes[j * n + i] != d).count();
                }
            }
            assert!(other * 50 < 3 * 4 * r * r, "{} {size:?}: corners differ in {other} knots", design.name());
            // no dye takes it over
            let most = (0..9).map(|d| c.dyes.iter().filter(|k| **k == d).count()).max().unwrap_or(0);
            assert!(most * 100 < c.dyes.len() * 62, "{} {size:?}: one dye on {most} of {}", design.name(), c.dyes.len());
        }
    }
}

#[test]
fn colour_holds_from_near_to_far() {
    for design in Design::ALL {
        let c = weave(design, [0.9, 1.4], 2);
        let mean = |step: f32| {
            let p = c.page(step);
            let on: Vec<_> = p.dots.iter().enumerate().filter(|(n, d)| d.cover > 0.0 && (n / p.size[0]) as f32 * step > FRINGE + 0.02 && ((n / p.size[0]) as f32) * step < FRINGE + 1.38).map(|(_, d)| d).collect();
            [0, 1, 2].map(|k| on.iter().map(|d| d.albedo[k]).sum::<f32>() / on.len() as f32)
        };
        let (near, far) = (mean(0.0005), mean(0.008));
        for k in 0..3 {
            assert!((near[k] / far[k] - 1.0).abs() < 0.06, "{}: {near:?} near, {far:?} far", design.name());
        }
    }
}

#[test]
fn wool_is_wool() {
    let c = weave(Design::Star, [0.8, 1.2], 3);
    let page = c.page(0.0015);
    for d in &page.dots {
        assert!(d.albedo.iter().all(|v| (0.0..=1.0).contains(v)) && (0.0..0.012).contains(&d.height), "{d:?}");
    }
    assert!(weave(Design::Star, [0.8, 1.2], 3).dyes == c.dyes);
    assert!(weave(Design::Star, [0.8, 1.2], 4).dyes != c.dyes);
}
