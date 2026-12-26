//! A lit drawing painted as a leaded window: leads where panes meet, folds painted dark, nothing
//! between fingers, the same each time.
use mapsynth::cartoon::{Cartoon, Glass, Mark};
use mapsynth::mural::{Dot, Page};

const STEP: f32 = 0.0005;

/// Stone round a red cloth with one deep fold on the left and a blue one on the right.
fn window() -> Cartoon {
    let (w, h) = (400usize, 480usize);
    let marks = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let inside = (20..w - 20).contains(&x) && (20..h - 20).contains(&y);
            let fold = (1.0 - ((x as f32 - 110.0) / 14.0).abs()).max(0.0);
            Mark {
                light: 0.85 - 0.75 * fold,
                open: 1.0 - 0.8 * fold,
                tint: [1.0; 3],
                face: [0.0, 0.0, 1.0],
                depth: 3.0,
                pane: match (inside, x < w / 2) {
                    (false, _) => 0,
                    (_, true) => 1,
                    (_, false) => 2,
                },
                on: [x as f32 * STEP, y as f32 * STEP],
            }
        })
        .collect();
    let red = Glass { hue: [0.85, 0.03, 0.03], other: [0.7, 0.02, 0.03], cut: 0.0, ..Glass::default() };
    let blue = Glass { hue: [0.05, 0.14, 0.8], other: [0.04, 0.10, 0.6], cut: 0.06, ..Glass::default() };
    Cartoon { size: [w, h], marks, glass: vec![Glass::default(), red, blue], step: STEP, bars: vec![0.18], lead: 0.004 }
}

/// The dot at a place counted from the top left of the drawing.
fn at(p: &Page, x: usize, y: usize) -> Dot {
    p.dots[(p.size[1] - 1 - y / 2) * p.size[0] + x / 2]
}

fn lead(p: &Page, x: [usize; 2], y: [usize; 2]) -> usize {
    (y[0]..y[1]).step_by(2).flat_map(|j| (x[0]..x[1]).step_by(2).map(move |i| (i, j))).filter(|(i, j)| at(p, *i, *j).metal > 0.5).count()
}

#[test]
fn panes_are_joined_and_folds_are_painted() {
    let p = window().leaded();
    assert_eq!(p.size, [200, 240]);
    assert!(at(&p, 200, 200).metal > 0.5, "no lead between red and blue");
    assert!((130..300).step_by(10).all(|x| at(&p, x, 120).metal > 0.5), "no bar 0.18 m over the sill");
    let (lit, fold) = (at(&p, 60, 200), at(&p, 110, 200));
    assert!(lit.metal < 0.5 && lit.albedo[0] > 4.0 * lit.albedo[2], "not red: {:?}", lit.albedo);
    assert!(fold.albedo[0] < 0.5 * lit.albedo[0], "the fold is as light as the cloth");
    // a glass that is not cut stays whole, one that is gets more leads
    assert_eq!(lead(&p, [40, 180], [180, 400]), 0);
    assert!(lead(&p, [220, 360], [180, 400]) > 20);
}

#[test]
fn nobody_leads_between_fingers() {
    let mut c = window();
    // a hand of glass 1 over the blue: a palm and two fingers, 18 mm apart
    for y in 160..340 {
        for x in 212..340 {
            if y > 270 || !(258..294).contains(&x) {
                c.marks[y * 400 + x].pane = 1;
            }
        }
    }
    c.glass[2].cut = 0.0;
    let open = lead(&c.leaded(), [250, 302], [190, 250]);
    c.glass[1].close = 0.026;
    let shut = lead(&c.leaded(), [250, 302], [190, 250]);
    assert!(open > 0 && shut == 0, "{open} dots of lead, then {shut}");
}

#[test]
fn it_comes_out_the_same_each_time() {
    let (a, b) = (window().leaded(), window().leaded());
    assert!(a.dots.iter().zip(&b.dots).all(|(a, b)| a.albedo == b.albedo && a.metal == b.metal));
}
