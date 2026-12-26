//! Analytic visibility and wrapped updates for the CPU horizon map.
use matsynth::field::Field;
use matsynth::horizon::{Horizon, Sun, bake, ball_blocks, rebake, traced};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_8, TAU};

#[test]
fn ridge_across_the_seam_has_the_expected_elevation() {
    // At row 10 the next ridge is two texels down the image, across the wrap.
    let h = Field::from_fn(12, |_, y| if y == 0 { 0.5 } else { 0.0 });
    let (x, y) = (3, 10);
    // A 0.5 m rise over 0.5 m or 1 m has sine 1/sqrt(2) or 1/sqrt(5).
    for (width, encoded, lit_at_low_sun) in [(3.0, 180, false), (6.0, 114, true)] {
        let hz = bake(&h, width, 4);
        assert_eq!(hz.sin[(y * hz.n + x) * hz.dirs + 1], encoded);
        for (azim, sin, lit) in [
            (FRAC_PI_2, 0.6, lit_at_low_sun),
            (FRAC_PI_2, 0.8, true),
            (-FRAC_PI_2, 0.6, true),
            (0.0, 0.6, true),
        ] {
            let sun = Sun { azim, sin };
            assert_eq!(traced(&h, width, 0.5, x, y, sun), lit);
            assert_eq!(hz.sun(x, y, sun, 0.01), if lit { 1.0 } else { 0.0 });
        }
    }
}

#[test]
fn penumbra_interpolates_across_the_last_azimuth() {
    let hz = Horizon {
        n: 1,
        dirs: 4,
        sin: vec![204, 51, 102, 0],
    };
    // Three quarters of the way from the last sample (0) to the first (0.8).
    for azim in [-FRAC_PI_8, TAU - FRAC_PI_8] {
        for (sin, expected) in [(0.4, 0.0), (0.55, 0.25), (0.6, 0.5), (0.65, 0.75), (0.8, 1.0)] {
            let light = hz.sun(0, 0, Sun { azim, sin }, 0.2);
            assert!((light - expected).abs() < 1e-5, "azimuth {azim}, sine {sin}: {light}");
        }
    }
}

#[test]
fn rebake_wraps_both_axes_and_preserves_every_unaffected_byte() {
    let mut h = Field::new(11, 0.0);
    *h.at_mut(5, 5) = 0.1;
    let mut local = bake(&h, 2.75, 8);
    let old = local.clone();

    // Edit a 2 by 3 patch spanning both seams, raising the tile's maximum.
    for y in -1..=1 {
        *h.at_mut(10, y) = 0.2;
        *h.at_mut(11, y) = 0.4;
    }
    let full = bake(&h, 2.75, 8);
    assert_eq!(rebake(&mut local, &h, 2.75, (10, -1), (11, 1), 2), 6 * 7);
    for y in 0..11 {
        for x in 0..11 {
            let inside = (x >= 8 || x <= 2) && (y >= 8 || y <= 3);
            let expected = if inside { &full } else { &old };
            let start = (y * 11 + x) * 8;
            let bytes = start..start + 8;
            assert_eq!(&local.sin[bytes.clone()], &expected.sin[bytes], "({x}, {y})");
        }
    }

    // A more distant observer still has the old horizon. Expanding past one
    // period refreshes the whole tile and counts each texel just once.
    assert_ne!(local.sin, full.sin);
    assert_eq!(rebake(&mut local, &h, 2.75, (10, -1), (11, 1), 11), 121);
    assert_eq!(local.sin, full.sin);
}

#[test]
fn moving_ball_only_occludes_the_forward_sun_ray() {
    let sun = Sun { azim: 0.0, sin: 0.6 };
    let point = [2.0, 3.0, 4.0];
    // The sun ray advances four metres along x for every three metres up.
    assert!(ball_blocks(point, [6.0, 3.5, 7.0], 1.0, sun));
    assert!(!ball_blocks(point, [6.0, 4.5, 7.0], 1.0, sun));
    assert!(!ball_blocks(point, [-2.0, 3.0, 1.0], 1.0, sun));
}
