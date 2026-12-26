//! Reliefs, hieroglyphs and the invented script.
use mapsynth::bas::{Bas, Place, Wall, Work, earth};
use mapsynth::signs::{Look, Run, Text, codes, sign, size};
use mapsynth::{lost, tomb};

/// The part of a wall that has something on it: left, top, right, foot in metres.
fn extent(b: &Bas, step: f32) -> [f32; 4] {
    let wall = Wall { age: 0.0, ..Wall::default() };
    let (page, bare) = (b.carve(&wall, step), Bas::new(b.size).carve(&wall, step));
    let mut e = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (n, d) in page.dots.iter().enumerate() {
        if d.height > bare.dots[n].height + 0.0003 {
            let p = [(n % page.size[0]) as f32 * step, (page.size[1] - 1 - n / page.size[0]) as f32 * step];
            e = [e[0].min(p[0]), e[1].min(p[1]), e[2].max(p[0]), e[3].max(p[1])];
        }
    }
    e
}

#[test]
fn every_sign_fills_its_square_and_stays_in_it() {
    let (mut n, mut wrong) = (0, Vec::new());
    for code in codes() {
        let s = size(code);
        let mut b = Bas::new([1.4, 1.4]);
        b.at(Place { at: [0.0; 2], scale: 1.0, flip: 0.0 }, |b| sign(b, code, [0.2, 0.2], 0.01, Look::Left));
        let e = extent(&b, 0.01);
        let e = [e[0] - 0.2, e[1] - 0.2, e[2] - 0.2, e[3] - 0.2].map(|c| c * 100.0);
        let within = e[0] > -6.0 && e[1] > -6.0 && e[2] < s[0] + 6.0 && e[3] < s[1] + 6.0;
        if !within || e[2] - e[0] < s[0] * 0.65 || e[3] - e[1] < s[1] * 0.60 {
            wrong.push(format!("{code} {s:?}: {e:.0?}"));
        }
        n += 1;
    }
    assert!(wrong.is_empty(), "signs that leave their square or do not fill it: {wrong:#?}");
    assert!(n > 80);
}

#[test]
fn texts_are_as_long_as_they_say() {
    use tomb::words::{GIFTS, HAIL, KHAFRE, KHUFU, LIFE, MENKAURE, OFFERING, SAYS};
    for t in [OFFERING, GIFTS, LIFE, SAYS, HAIL, KHUFU, KHAFRE, MENKAURE] {
        let text = Text::new(t);
        let long = text.long(Run::Down) * 0.001;
        let mut b = Bas::new([0.3, long + 0.2]);
        text.cut(&mut b, [0.2, 0.1], 0.001, Run::Down, Look::Right);
        let e = extent(&b, 0.002);
        assert!(e[0] > 0.09 && e[2] < 0.21, "{t} is wider than its column: {e:?}");
        assert!(e[1] > 0.09 && (e[3] - 0.1 - long).abs() < 0.02, "{t}: {long} long, but {e:?}");
    }
}

#[test]
fn raised_figures_stand_out_and_sunk_ones_lie_in_the_wall() {
    let mut b = Bas::new([0.2, 0.2]);
    b.shape(&[[0.05, 0.05], [0.15, 0.05], [0.15, 0.15], [0.05, 0.15]], earth::RED);
    let at = |work: Work, x: usize| b.carve(&Wall { work, age: 0.0, ..Wall::default() }, 0.002).dots[50 * 100 + x].height;
    assert!(at(Work::Raised, 50) > at(Work::Raised, 5) + 0.002);
    assert!(at(Work::Sunk, 50) < at(Work::Sunk, 5) - 0.002);
}

#[test]
fn gold_and_light_hold_in_granite_and_paint_does_not() {
    let mut b = Bas::new([0.3, 0.1]);
    for (i, c) in [earth::RED, earth::GOLD, earth::GLOW].into_iter().enumerate() {
        let x = 0.01 + 0.1 * i as f32;
        b.shape(&[[x, 0.01], [x + 0.08, 0.01], [x + 0.08, 0.09], [x, 0.09]], c);
    }
    let (page, glow) = b.carve_lit(&Wall { age: 0.0, ..Wall::granite() }, 0.002);
    let q = |i: usize| 25 * 150 + 25 + 50 * i;
    assert!(page.dots[q(0)].metal == 0.0 && page.dots[q(0)].albedo[0] < 0.15);
    assert!(page.dots[q(1)].metal > 0.9 && glow[q(1)] == 0.0);
    assert!(page.dots[q(2)].metal == 0.0 && glow[q(2)] > 0.99);
}

#[test]
fn the_invented_script_can_be_read_back() {
    let text = "wake it with the seventh tone";
    let back: String = text.chars().map(|c| lost::letter(c).map_or(' ', |(gap, core)| lost::read(gap, core).expect("a letter"))).collect();
    assert_eq!(back, text);
    let all: std::collections::BTreeSet<_> = ('a'..='z').map(|c| lost::letter(c).expect("a letter")).collect();
    assert_eq!(all.len(), 26);
    assert!(lost::read(2, 4).is_none());
}

#[test]
fn walls_are_the_size_they_were_composed_for() {
    let page = tomb::judgement().carve(&Wall::default(), 0.01);
    assert_eq!(page.size, [360, 260]);
    let (page, glow) = lost::engine("we came down the river of stars", "wake it with the seventh tone").carve_lit(&Wall::granite(), 0.01);
    assert_eq!((page.size, glow.len()), ([360, 260], 360 * 260));
    assert!(glow.iter().filter(|g| **g > 0.5).count() > 200);
}
