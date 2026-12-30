//! The edges of the bed rule: a body wider than the bed, a share of just the touch, a sheet and an
//! open mesh (#10164).
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// A body that is wider than the bed has no wall in it: only a face, or nothing at all.
#[test]
fn a_body_wider_than_the_bed_is_held_with_its_true_depth() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    for (case, z, deep) in [
        ("on the floor", (0.0, 7.0), None),
        ("under the vise", (-base - 10.0, -base), None),
        ("from the floor down", (-3.0, 7.0), Some(3.0)),
        ("from the underside up", (-base - 10.0, -2.0), Some(base - 2.0)),
        ("all round the bed", (-base - 10.0, 7.0), Some(base)),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]));
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        match deep {
            None => assert!(holds.is_empty(), "{case}: {holds:?}"),
            Some(deep) => assert!(holds.len() == 1 && holds[0].contains(&words("the fixture", &name, deep)), "{case}: {deep}: {holds:?}"),
        }
    }
}

/// A share of just the touch, 0.02 mm, is none: at the floor, at the underside and at the side.
#[test]
fn a_share_of_just_the_touch_is_none() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    // The bed is X537.5 to X662.5.
    for (deep, held) in [(0.02, false), (0.03, true)] {
        for (case, lo, hi) in [
            ("the floor", [590.0, 0.0, -deep], [610.0, 10.0, 7.0]),
            ("the underside", [590.0, 0.0, -base - 10.0], [610.0, 10.0, -base + deep]),
            ("the side", [662.5 - deep, 0.0, -5.0], [672.5, 10.0, 2.0]),
        ] {
            let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
            let name = j.file("Stop", box_of(lo, hi));
            let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
            let text = words("the fixture", &name, if case == "the side" { 5.0 } else { deep });
            let right = if held { holds.len() == 1 && holds[0].contains(&text) } else { holds.is_empty() };
            assert!(right, "{case}, {deep}: {holds:?}");
        }
    }
}

/// A box with no top that has the whole bed in it, and no face in the bed: nothing tells on which
/// side its steel is. The post says so. With its top it is held.
#[test]
fn an_open_mesh_round_the_whole_bed_is_said() {
    for open in [true, false] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let whole = box_of([450.0, -200.0, -80.0], [750.0, 200.0, 7.0]);
        let kept = |t: &&Triangle| !open || [t.a, t.b, t.c].iter().any(|q| q.z < 6.0);
        let name = j.file("Plate", Mesh::from_facets(whole.facets.iter().filter(kept).copied().collect::<Vec<_>>()));
        let text = format!("it stands at the vise '{}', and '{name}' has an imported shape: nothing checked", j.vise);
        let found = j.found();
        assert_eq!(j.holds().is_empty(), open, "{found:?}");
        assert_eq!(found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains(&text)), open, "{found:?}");
    }
}

/// A sheet that is thinner than a touch, and a plate whose top is missing in the file: each has
/// one height only in the bed. It is said, and never passed over.
#[test]
fn a_sheet_and_an_open_mesh_in_the_bed_are_held() {
    let plate = |z: (f64, f64)| box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]);
    let open = |z: (f64, f64)| {
        let whole = plate(z);
        let under = |t: &&Triangle| [t.a, t.b, t.c].iter().any(|q| q.z < z.1 - 1e-6);
        Mesh::from_facets(whole.facets.iter().filter(under).copied().collect::<Vec<_>>())
    };
    for (case, m, held) in [
        ("a sheet in the bed", plate((-5.0, -4.99)), true),
        ("a sheet on the floor", plate((0.0, 0.01)), false),
        ("an open plate in the bed", open((-5.0, 7.0)), true),
        ("an open plate on the floor", open((0.0, 7.0)), false),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", m);
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        let right = if held { holds.len() == 1 && holds[0].contains(&words("the fixture", &name, 5.0)) } else { holds.is_empty() };
        assert!(right, "{case}: {holds:?}");
    }
}
