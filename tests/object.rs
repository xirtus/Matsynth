//! Object baking: the BVH agrees with brute force, OBJ round-trips, and baked sky visibility
//! matches geometry we can solve by hand.
use matsynth::bvh::{Bvh, Ray};
use matsynth::mesh::{self, v3, Mesh};
use matsynth::object::{self, Scene, TermParams};
use matsynth::rng::Rng;

#[test]
fn bvh_matches_brute_force() {
    let m = mesh::boulder(3, 3, 0.8);
    let bvh = Bvh::new(&m);
    let mut rng = Rng::new(1);
    for _ in 0..400 {
        let o = v3(rng.range(-2.0, 2.0), rng.range(-1.0, 2.0), rng.range(-2.0, 2.0));
        let d = v3(rng.normal(), rng.normal(), rng.normal()).norm();
        let r = Ray { o, d };
        // Brute force over every triangle.
        let mut best = f32::MAX;
        for t in &m.tris {
            let [a, b, c] = t.map(|i| m.pos[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-12 {
                continue;
            }
            let s = o - a;
            let u = s.dot(p) / det;
            let q = s.cross(e1);
            let v = d.dot(q) / det;
            let tt = e2.dot(q) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && tt > 0.0 {
                best = best.min(tt);
            }
        }
        let h = bvh.hit(&r, 1e9).map_or(f32::MAX, |h| h.t);
        assert!((h - best).abs() < 1e-4 || (h == f32::MAX && best == f32::MAX), "bvh {h} vs brute {best}");
        assert_eq!(bvh.occluded(&r, 1e9), best < f32::MAX);
    }
}

#[test]
fn obj_round_trip() {
    let m = mesh::boulder(5, 2, 1.0);
    let back = Mesh::from_obj(&m.to_obj()).expect("parses");
    assert_eq!(back.tris.len(), m.tris.len());
    assert!((back.area() - m.area()).abs() < 1e-3 * m.area());
    // Quads and negative indices.
    let q = Mesh::from_obj("v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nf -4 -3 -2 -1\n").expect("quad");
    assert_eq!(q.tris.len(), 2);
}

#[test]
fn meshes_face_outward() {
    for (name, m, c) in [("boulder", mesh::boulder(7, 4, 0.8), v3(0.0, 0.3, 0.0)), ("trunk", mesh::trunk(7, 2.0, 0.3, 64, 24), v3(0.0, 1.0, 0.0))] {
        let mut out = 0.0;
        for t in 0..m.tris.len() {
            let [a, b, cc] = m.tris[t].map(|i| m.pos[i as usize]);
            let mut d = (a + b + cc) / 3.0 - c;
            if name == "trunk" && d.y.abs() < 0.9 {
                d.y = 0.0;
            }
            out += m.face_n(t).dot(d);
        }
        assert!(out > 0.0, "{name} winds outward");
        assert!(m.uv.iter().all(|u| (0.0..1.0).contains(&u[0]) && (0.0..1.0).contains(&u[1])), "{name} uvs in atlas");
    }
}

/// A unit sphere floating above a huge plane: on top it sees the whole sky (V = 1); at the
/// equator the normal is horizontal, the plane hides the lower half of its hemisphere and the
/// cosine-weighted visibility is 1/2. Underneath it sees only the plane (V = 0).
#[test]
fn sphere_sky_visibility() {
    let mut s = mesh::icosphere(4);
    for p in s.pos.iter_mut() {
        p.y += 2.0;
    }
    let s = mesh::cube_atlas(&s, v3(0.0, 2.0, 0.0));
    let scene = Scene::new(vec![s, mesh::ground(400.0, 8)]);
    let t = object::terms(&scene, 0, &TermParams { n: 128, rays: 256, thick_rays: 8, ..Default::default() });
    let (mut top, mut eq, mut bottom) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..t.vis.len() {
        if !t.raster.covered(i) {
            continue;
        }
        let ny = t.n[i].y;
        if ny > 0.97 {
            top.push(t.vis[i]);
        } else if ny.abs() < 0.04 {
            eq.push(t.vis[i]);
        } else if ny < -0.97 {
            bottom.push(t.vis[i]);
        }
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    assert!(!top.is_empty() && !eq.is_empty() && !bottom.is_empty());
    assert!(mean(&top) > 0.97, "top V {}", mean(&top));
    assert!((mean(&eq) - 0.5).abs() < 0.04, "equator V {}", mean(&eq));
    assert!(mean(&bottom) < 0.03, "bottom V {}", mean(&bottom));
    // Bent normal at the equator tilts up (the sky is above), by about 40 degrees.
    // Thickness of a unit sphere through cosine-weighted chords: mean 2 cos = 4/3.
    let mut thick = Vec::new();
    for i in 0..t.vis.len() {
        if t.raster.covered(i) && t.n[i].y.abs() < 0.04 {
            assert!(t.bent[i].y > 0.3, "bent normal tilts up: {:?}", t.bent[i]);
            thick.push(t.thick[i]);
        }
    }
    assert!((mean(&thick) - 4.0 / 3.0).abs() < 0.1, "thickness {}", mean(&thick));
    // Curvature of a unit sphere is 1/m everywhere.
    let c: Vec<f32> = (0..t.vis.len()).filter(|&i| t.raster.covered(i)).map(|i| t.curv[i]).collect();
    assert!((mean(&c) - 1.0).abs() < 0.1, "curvature {}", mean(&c));
}

/// The sun-time map reproduces exact shadow rays for a sun anywhere on its path (between the
/// baked season rows and hour samples), apart from a thin band at shadow edges.
#[test]
fn sun_time_map_matches_shadow_rays() {
    use matsynth::object::{sample_sun, SunPath};
    let mut s = mesh::icosphere(3);
    for p in s.pos.iter_mut() {
        *p = *p * 0.5;
        p.y += 0.6;
    }
    let s = mesh::cube_atlas(&s, v3(0.0, 0.6, 0.0));
    let scene = Scene::new(vec![s, mesh::ground(6.0, 4)]);
    let tp = TermParams { n: 96, rays: 8, thick_rays: 1, ..Default::default() };
    let path = SunPath::new(tp.lat_deg);
    for obj in [0, 1] {
        let t = object::terms(&scene, obj, &tp);
        for (dec, h) in [(0.1f32, -0.7f32), (-0.3, 0.4), (0.35, 1.3)] {
            let sun = path.dir(dec, h);
            let (mut agree, mut total, mut shadowed) = (0, 0, 0);
            for i in 0..t.vis.len() {
                if !t.raster.covered(i) {
                    continue;
                }
                let n = t.raster.n;
                let uv = [((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32];
                let sp = scene.point(obj, t.raster.tri[i] as usize, t.raster.bary[i]);
                let exact = sp.gn.dot(sun) > 0.0 && !scene.bvh.occluded(&Ray { o: sp.pos + sp.gn * 2e-3, d: sun }, 1e4);
                let baked = sample_sun(&t.sun_times, n, uv, dec, h) > 0.5;
                total += 1;
                agree += (exact == baked) as usize;
                shadowed += (!exact) as usize;
            }
            let frac = agree as f32 / total as f32;
            assert!(frac > 0.96, "obj {obj} sun ({dec}, {h}): {frac} agree ({shadowed} of {total} shadowed)");
            if obj == 1 {
                assert!(shadowed > 0, "the sphere casts a shadow on the ground");
            }
        }
    }
}

/// Hold the sample positions and surface fixed while changing only exposure and wear.
#[test]
fn weathering_respects_shade_runoff_and_worn_edges() {
    let scene = Scene::new(vec![mesh::ground(2.0, 2)]);
    let mut t = object::terms(&scene, 0, &TermParams { n: 8, rays: 8, thick_rays: 4, ..Default::default() });
    let surf = object::Surface::new(&matsynth::presets::get("rock_wall_08").unwrap().grow(64));
    let rock = object::Weathering::rock(7);
    t.sun.fill(1.0);
    t.flow.fill(0.0);
    let dry = object::weather(&t, &surf, Some(&rock));
    t.sun.fill(0.0);
    let shaded = object::weather(&t, &surf, Some(&rock));
    t.flow.fill(1.0);
    let wet = object::weather(&t, &surf, Some(&rock));
    assert!(wet.cover.moss.iter().any(|&v| v > 0.0));
    for (i, &shade) in shaded.cover.damp.iter().enumerate() {
        assert!(dry.cover.damp[i] < shade && shade < wet.cover.damp[i], "damp at {i}");
    }
    assert_ne!(wet.albedo, dry.albedo);

    // The same damp ridge loses its moss on rock, but bark has edge wear disabled.
    t.curv.fill(2.0 * rock.edge_curv);
    t.thick.fill(0.01);
    let ridge = object::weather(&t, &surf, Some(&rock));
    let bark = object::weather(&t, &surf, Some(&object::Weathering::bark(7)));
    assert!(ridge.cover.wear.iter().all(|&v| v == 1.0));
    assert!(ridge.cover.moss.iter().all(|&v| v == 0.0));
    assert!(bark.cover.wear.iter().all(|&v| v == 0.0));
    assert!(bark.cover.moss.iter().any(|&v| v > 0.0));
}

/// A large downward facing ceiling fills the upper hemisphere of a small floor.
#[test]
fn bounce_samples_the_occluder_and_ignores_its_back_face() {
    let mut ceiling = mesh::ground(100.0, 4);
    for p in &mut ceiling.pos {
        p.y = 1.0;
    }
    let surf = object::Surface::new(&matsynth::presets::get("park_dirt").unwrap().grow(64));
    let paint = v3(0.25, 0.5, 0.75);
    for facing in [false, true] {
        if facing {
            for tri in &mut ceiling.tris {
                tri.swap(1, 2);
            }
            ceiling.nrm.fill(v3(0.0, -1.0, 0.0));
        }
        let scene = Scene::new(vec![mesh::ground(1.0, 2), ceiling.clone()]);
        let t = object::terms(&scene, 0, &TermParams { n: 8, rays: 8, thick_rays: 4, ..Default::default() });
        let mut b = object::weather(&t, &surf, None);
        object::bake_bounce(&scene, 0, &t, &mut b, 16, &|p| {
            assert!(facing, "back faces must not sample the material");
            assert_eq!(p.obj, 1);
            (paint, 0.25, 0.5)
        });
        assert_eq!(b.occ_albedo.len(), 8 * 8);
        for i in 0..b.occ_albedo.len() {
            let up = if facing { -1.0 } else { 1.0 };
            assert!((b.occ_n[i].y - up).abs() < 1e-5, "missed the ceiling at {i}");
            assert_eq!(b.occ_albedo[i], if facing { paint } else { Default::default() });
            assert_eq!(b.occ_vis[i], if facing { 0.25 } else { 0.0 });
            assert_eq!(b.occ_sun[i], if facing { 0.5 } else { 0.0 });
        }
    }
}
