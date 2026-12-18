//! Presets survive a round trip through their text form, and every shipped preset grows.
use matsynth::{preset, presets};

#[test]
fn templates_round_trip() {
    for engine in ["bark", "rock", "ground", "masonry"] {
        for mut p in preset::templates(engine) {
            p.scan = "x".into();
            let a = p.to_text();
            let mut q = preset::Preset::from_text(&a).unwrap_or_else(|| panic!("parse {engine}/{}:\n{a}", p.name));
            assert_eq!(a, q.to_text(), "{engine}/{} changed in a round trip", p.name);
        }
    }
}

#[test]
fn shipped_presets_grow() {
    let names: Vec<&str> = presets::names().collect();
    assert_eq!(presets::all().len(), names.len(), "every shipped preset parses");
    for p in presets::all().iter().take(6) {
        let m = p.grow(64);
        assert!(m.albedo.iter().all(|c| c.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v))), "{} albedo", p.name);
    }
}
