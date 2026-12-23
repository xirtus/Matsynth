//! Carved stone: it sits in its frame, it covers its field, and its mouldings close.
use matsynth::carve::{Band, Field, Ornament};

const ALL: [Ornament; 3] = [Ornament::Net, Ornament::Vine, Ornament::Shells];

fn square(w: f32, h: f32, seed: u32) -> Field {
    Field { edge: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], seed }
}

#[test]
fn relief_falls_to_nothing_along_the_outline() {
    for what in ALL {
        for (w, h) in [(0.4f32, 0.4f32), (0.8, 2.4), (6.0, 3.0)] {
            let step = w.min(h) / 160.0;
            let r = square(w, h, 4).cut(what, step);
            let [n, m] = r.size;
            let rim = (0..n).flat_map(|i| [i, (m - 1) * n + i]).chain((0..m).flat_map(|j| [j * n, j * n + n - 1]));
            let most = rim.map(|k| r.cuts[k].height.abs()).fold(0.0, f32::max);
            // the outermost texels lie half a step inside
            assert!(most < 0.002 + 0.2 * step, "{what:?} {w}x{h}: {most} m at the frame");
            let (deep, worked) = (r.cuts.iter().map(|c| c.height).fold(0.0, f32::max), r.cuts.iter().filter(|c| c.height > 0.004).count());
            assert!((0.012..0.16).contains(&deep), "{what:?} {w}x{h}: {deep} m deep");
            assert!(worked * 100 > r.cuts.len() * 35, "{what:?} {w}x{h}: only {worked} of {} worked", r.cuts.len());
            assert!(r.cuts.iter().all(|c| (0.0..=1.0).contains(&c.open) && c.albedo.iter().all(|v| (0.01..0.9).contains(v))));
        }
    }
}

#[test]
fn the_end_of_a_moulding_meets_its_beginning() {
    for band in [Band::Rope, Band::Balls, Band::Roses, Band::Vine] {
        for (wide, long) in [(0.05, 0.9), (0.14, 3.1)] {
            let r = band.cut(wide, long, 2, 0.003);
            let n = r.size[0];
            assert!((n as f32 * r.step - long).abs() < 1e-3);
            // no larger a step over the join than anywhere along the run
            let jump = |a: usize, b: usize| (0..r.size[1]).map(|j| (r.cuts[j * n + a].height - r.cuts[j * n + b].height).abs()).fold(0.0, f32::max);
            let most = (1..n).map(|i| jump(i - 1, i)).fold(0.0, f32::max);
            assert!(jump(n - 1, 0) <= most + 0.002, "{band:?}: {} over the join, {most} elsewhere", jump(n - 1, 0));
        }
    }
}

#[test]
fn a_seed_is_a_carving() {
    for what in [Ornament::Net, Ornament::Vine] {
        let cut = |seed| square(1.0, 1.5, seed).cut(what, 0.01).cuts;
        assert!(cut(5) == cut(5));
        let (a, b) = (cut(5), cut(6));
        assert!(a.iter().zip(&b).filter(|(a, b)| (a.height - b.height).abs() > 0.005).count() > 200, "{what:?}");
    }
}
