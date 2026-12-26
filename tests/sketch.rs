//! Drawings as leaded glass and as ceilings: whole, leaded where pieces meet, the same each time.
use mapsynth::ceiling::{Ground, compose};
use mapsynth::mural::{Dot, Page, Web};
use mapsynth::sketch::{Sketch, hue, path};

/// A panel between a wall rib and a diagonal rib.
fn panel(seed: u32, wide: f32, high: f32) -> Web {
    let mut edge: Vec<[f32; 2]> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            [0.10 + (wide - 0.10) * t.powf(1.8), high * t]
        })
        .collect();
    edge.extend([[0.0, high], [0.0, 0.0]]);
    Web { edge, root: [0.05, 0.0], heart: [wide, high], seed, note: 0 }
}

fn mean(p: &Page) -> [f32; 3] {
    let on: Vec<&Dot> = p.dots.iter().filter(|d| d.cover > 0.99).collect();
    [0, 1, 2].map(|k| on.iter().map(|d| d.albedo[k]).sum::<f32>() / on.len() as f32)
}

#[test]
fn paths_read_like_svg() {
    let p = path("M 0 0 L 10 0 L 10 10 L 0 10 Z");
    assert!(p.contains(&[10.0, 10.0]) && p.contains(&[0.0, 10.0]));
    // a curve starts and ends where it says and stays within its handles
    let c = path("M 0 0 C 0 4 6 4 6 0");
    assert!(c.len() > 6 && c[0] == [0.0, 0.0] && c[c.len() - 1] == [6.0, 0.0]);
    assert!(c.iter().all(|q| (-1e-4..=3.01).contains(&q[1])));
}

#[test]
fn lead_runs_where_two_pieces_meet() {
    let mut s = Sketch::new([40.0, 20.0], 1);
    s.lead = 1.2;
    s.glass("M 0 0 L 20 0 L 20 20 L 0 20 Z", hue::RUBY);
    s.glass("M 20 0 L 40 0 L 40 20 L 20 20 Z", hue::BLUE);
    let p = s.glaze(0.4, 0.001);
    let at = |x: f32, y: f32| p.dots[(y * 200.0) as usize * p.size[0] + (x * 400.0) as usize];
    assert!(at(0.5, 0.5).metal > 0.9, "no lead between red and blue");
    let (red, blue) = (at(0.25, 0.5), at(0.75, 0.5));
    assert!(red.metal < 0.1 && blue.metal < 0.1);
    assert!(red.albedo[0] > 3.0 * red.albedo[2] && blue.albedo[2] > 3.0 * blue.albedo[0]);
}

#[test]
fn the_nativity_is_glass_in_every_light() {
    let s = mapsynth::scenes::nativity(1);
    let p = s.glaze(s.size[0] / 100.0, 0.006);
    let [w, h] = p.size;
    for (n, mid) in [41.0f32, 134.0, 226.0, 319.0].into_iter().enumerate() {
        let from = ((mid - 36.0) / s.size[0] * w as f32) as usize;
        let to = ((mid + 36.0) / s.size[0] * w as f32) as usize;
        let all: Vec<Dot> = (h / 5..h - h / 20).flat_map(|j| (from..to).map(move |i| j * w + i)).map(|i| p.dots[i]).collect();
        let lead = all.iter().filter(|d| d.metal > 0.5).count() as f32 / all.len() as f32;
        assert!((0.03..0.45).contains(&lead), "light {n}: {lead} lead");
        let much = |f: fn([f32; 3]) -> bool| all.iter().filter(|d| d.metal < 0.5 && f(d.albedo)).count() * 100 / all.len();
        assert!(much(|c| c[2] > 1.5 * c[0]) > 3 && much(|c| c[0] > 2.0 * c[2]) > 3, "light {n} has one colour");
    }
}

#[test]
fn a_ceiling_fills_its_panel_and_nothing_else() {
    for (seed, size) in [(1, [4.6, 7.8]), (2, [7.8, 13.4]), (3, [2.4, 5.0]), (4, [1.2, 3.0])] {
        for tone in [Ground::Night, Ground::Day] {
            let web = panel(seed, size[0], size[1]);
            let step = 0.02;
            let p = compose(&web, tone).paint(step);
            let mut gold = 0;
            for (n, d) in p.dots.iter().enumerate() {
                let q = [p.from[0] + ((n % p.size[0]) as f32 + 0.5) * step, p.from[1] + ((n / p.size[0]) as f32 + 0.5) * step];
                let free = web.inside(q).0;
                assert!(free < 2.0 * step || d.cover > 0.9, "{size:?} {tone:?}: a hole at {q:?}");
                assert!(free > -2.0 * step || d.cover < 0.1, "{size:?} {tone:?}: paint outside at {q:?}");
                assert!(d.albedo.iter().chain([&d.rough, &d.metal, &d.height]).all(|v| v.is_finite()));
                gold += usize::from(d.cover > 0.9 && d.metal > 0.5);
            }
            let gold = gold as f32 / p.dots.iter().filter(|d| d.cover > 0.9).count() as f32;
            assert!((0.04..0.60).contains(&gold), "{size:?} {tone:?}: {gold} gold");
        }
    }
}

#[test]
fn a_ceiling_keeps_its_colour_from_near_to_far() {
    let c = compose(&panel(7, 3.0, 5.0), Ground::Night);
    let (near, far) = (mean(&c.paint(0.005)), mean(&c.paint(0.025)));
    for k in 0..3 {
        assert!((near[k] - far[k]).abs() < 0.15 * near[k].max(0.05), "{near:?} {far:?}");
    }
}

#[test]
fn seeds_give_other_ceilings_and_the_same_seed_the_same() {
    let of = |seed| compose(&panel(seed, 3.0, 5.0), Ground::Day).paint(0.03).dots;
    let (a, b) = (of(1), of(2));
    assert!(a.iter().zip(&of(1)).all(|(a, b)| a.albedo == b.albedo));
    // the ground and the border are the same drawing; what sits in the frames is not
    let on = a.iter().filter(|d| d.cover > 0.9).count();
    let other = a.iter().zip(&b).filter(|(a, b)| (0..3).any(|k| (a.albedo[k] - b.albedo[k]).abs() > 0.05)).count();
    assert!(other * 100 > 12 * on, "{other} of {on} differ");
}
