//! A ridge blocks skylight and low sun, and shifts the visible ground behind it.
use matsynth::field::Field;
use matsynth::material::Material;
use matsynth::micromesh::{self, Options};
use matsynth::relief_proof::{render, Shot};
use matsynth::stack;

fn tile(height: Field) -> Material {
    let n = height.n;
    Material {
        n,
        size_m: 1.0,
        height,
        rough: Field::new(n, 0.5),
        albedo: vec![[0.5; 3]; n * n],
    }
}

#[test]
fn cavity_wraps_and_responds_to_physical_slope() {
    let mut m = tile(Field::from_fn(32, |x, _| if x == 0 { 0.08 } else { 0.0 }));
    let mut joint = Field::new(32, 0.0);
    *joint.at_mut(16, 0) = 1.0;
    let e = stack::extra(&m, Some(&joint));

    // The two feet of the ridge are equally sheltered, even across the tile seam.
    let ao = m.ao();
    assert!((ao.at(30, 0) - ao.at(2, 0)).abs() < 1e-5);
    assert!(ao.at(30, 0) < ao.at(0, 0));
    let foot = e.cavity.at(31, 0);
    assert!((foot - e.cavity.at(1, 0)).abs() < 1e-5);
    assert!(foot < e.cavity.at(15, 0));
    assert!(e.curvature.at(31, 0) < 0.5 && e.curvature.at(0, 0) > 0.5);
    assert!(e.porosity.at(16, 0) > e.porosity.at(15, 0) + 0.5);

    // Stretching the tile without raising the ridge exposes more sky.
    m.size_m = 4.0;
    assert!(stack::cavity(&m).at(31, 0) > foot + 0.1);
    assert!(m.ao().at(30, 0) > ao.at(30, 0));
}

#[test]
fn parallax_and_mesh_find_the_same_recessed_stripe_and_shadow() {
    let mut m = tile(Field::from_fn(64, |x, _| match x {
        0..=3 => -0.04,
        36..=40 => 0.06,
        _ => 0.0,
    }));
    // The lower-right ray crosses the top plane at z = 0.67 m, the floor at
    // 0.81 m and the deepest plane at 0.91 m. Only the floor hit sees green.
    for (y, row) in m.albedo.chunks_mut(m.n).enumerate() {
        row.fill(if (48..56).contains(&y) { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] });
    }
    let shot = Shot {
        w: 2, h: 2, eye_h: 0.2, eye_back: 0.8, fov: 50.0,
        sun_elev: 10.0, sun_azim: 0.0, ball_r: 0.005,
    };
    let (pom, mesh, stats) = render(&m, None, None, shot, 0.0001);
    let reverse = Shot { sun_azim: 180.0, ..shot };
    let (pom_lit, mesh_lit, _) = render(&m, None, None, reverse, 0.0001);
    assert!((stats.relief - 0.10).abs() < 1e-6);
    // At x = 0.35 m the 6 cm ridge to the east cuts off a 10 degree sun.
    for (shadow, lit) in [(pom[3], pom_lit[3]), (mesh[3], mesh_lit[3])] {
        for pixel in [shadow, lit] {
            assert!(pixel[0] < 1e-5 && pixel[2] < 1e-5 && pixel[1] > 0.0, "{pixel:?}");
        }
        assert!(lit[1] > shadow[1] + 0.05, "shadow {shadow:?}, lit {lit:?}");
    }
}

#[test]
fn stone_edges_refine_even_flat_tiles_and_meshlets_keep_stone_ids() {
    let h = Field::new(32, 0.0);
    let ids: Vec<u32> = (0..32 * 32).map(|i| if i % 32 < 16 { 11 } else { 23 }).collect();
    let sdf = Field::from_fn(32, |x, _| (x as f32 - 16.0) / 32.0);
    let plain = micromesh::build(&h, 1.0, Some(&ids), Some(&Field::new(32, 1.0).d), Options::default());
    let cut = micromesh::build(&h, 1.0, Some(&ids), Some(&sdf.d), Options::default());
    assert!(cut.tris.len() > plain.tris.len());

    let mut end = 0;
    for group in &cut.meshlets {
        let start = group.start as usize;
        assert_eq!(start, end);
        assert!(group.count > 0);
        end += group.count as usize;
        for tri in &cut.tris[start..end] {
            let centroid_x = tri.iter().map(|&i| cut.pos[i as usize][0]).sum::<f32>() / 3.0;
            assert_eq!(group.stone, if centroid_x < 0.5 { 11 } else { 23 });
        }
    }
    assert_eq!(end, cut.tris.len());
}

// The lower-right ray hits a shelf 3 mm below the top. Red / (red + green)
// gives the hit's z coordinate in metres, independent of illumination.
#[test]
fn shallow_hit_is_independent_of_a_distant_trench() {
    let shot = Shot {
        w: 2, h: 2, eye_h: 0.2, eye_back: 0.8, fov: 50.0,
        sun_elev: 90.0, sun_azim: 0.0, ball_r: 0.005,
    };
    // Changing only the far trench puts the same shelf past or within the first march step.
    for depth in [0.032, 0.128] {
        let mut m = tile(Field::from_fn(32, |x, _| match x {
            0 => 0.0,
            1 => -depth,
            _ => -0.003,
        }));
        for (y, row) in m.albedo.chunks_mut(m.n).enumerate() {
            let z = (y as f32 + 0.5) / m.n as f32;
            row.fill([z, 1.0 - z, 0.0]);
        }
        let (pom, mesh, _) = render(&m, None, None, shot, 0.0001);
        let z = |p: [f32; 3]| p[0] / (p[0] + p[1]);
        let (a, b) = (z(pom[3]), z(mesh[3]));
        assert!((0.6..0.75).contains(&b), "expected a hit on the shelf, got z={b}");
        assert!((a - b).abs() < 1e-4, "trench {depth} m, parallax {a} m, mesh {b} m");
    }
}
