//! #9966 with #10057: parallels at an empty vise, where the vise or the pair has an imported
//! shape. A pair with its own shape is held by its sizes, bar by bar. One with another shape is
//! read by the box round it: held where its old sizes hold it and the box reaches the steel.
//! Provenance: our own fixtures over plain vise practice.

use super::imported_shapes::other_vise;
use super::imported_vise_soft_jaws::{base_only, soft_in};
use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::geometry::Triangle;

/// Two bars of 20 x 10 x 20 with 24 between them: 44 over both, as the opening of the vise.
const PAIR: Accessory = Accessory::Parallels { height: 20.0, thickness: 10.0, length: 20.0, spacing: 24.0 };

/// One piece in place of the pair, from `y0` to `y1` in its frame.
fn one_piece(y0: f64, y1: f64) -> Vec<Triangle> {
    cuboid(Point3::new(-10.0, y0, 0.0), Point3::new(10.0, y1, 20.0))
}

/// The vise has another shape, and the soft jaws have their sizes: they hold the pair.
#[test]
fn a_pair_in_a_soft_jaw_of_an_imported_vise_does_not_post() {
    for with_jaws in [true, false] {
        for side in [1.0, -1.0] {
            for into in [0.5, 11.0] {
                let case = format!("a shape with jaws {with_jaws}, side {side}, {into} in the soft jaw");
                let mut j = soft_in(if with_jaws { other_vise(true) } else { base_only() });
                let name = j.insert(&PAIR, spot(75.5, side * into, 0.0, 0.0));
                let holds = j.holds();
                let words = format!("the parallels '{name}' stand {into:.3} mm in the soft jaw '");
                assert!(holds.len() == 1 && holds[0].fixture == j.empty && holds[0].what.contains(&words), "{case}: {holds:?}");
                assert_eq!(holds[0].what.matches(&format!("'{name}'")).count(), 1, "{case}: {holds:?}");
                assert_eq!(holds[0].refusal.as_deref(), Some("stand the parallels between the jaws, along them"), "{case}");
                let why = j.hole(NEAR.0, side * 17.0).expect_err(&case);
                assert!(why.contains(&words), "{case}: {why}");
            }
        }
    }
    let mut j = soft_in(base_only());
    j.insert(&PAIR, spot(75.5, 0.0, 0.0, 0.0));
    j.silent("against the soft jaws");
}

/// The two bars are at the vise with the shape: one word for the pair.
#[test]
fn a_pair_at_an_imported_vise_is_said_or_held_one_time() {
    for into in [0.0, 11.0] {
        let mut j = two_vises(false);
        let vise = j.empty.clone();
        j.import_over(&vise, other_vise(false));
        let name = j.insert(&PAIR, spot(75.5, into, 0.0, 0.0));
        if into == 0.0 {
            j.said(&name, &vise, "another vise");
            j.posts(AWAY, "another vise");
        } else {
            let f = j.boxed(&format!("mm in the vise '{vise}'"), &vise, "another vise");
            assert_eq!(f.what.matches(&format!("the parallels '{name}'")).count(), 1, "{f:?}");
        }
    }
}

/// The pair has another shape: clear of the jaw it has no hold, also where its old sizes are in
/// the jaw, and in a jaw that its old sizes only touch it is said.
#[test]
fn a_shape_imported_over_a_pair_is_read_by_its_box() {
    for soft in [false, true] {
        // By its sizes 11 mm in the jaw, by its shape clear of it.
        let mut j = two_vises(soft);
        let name = j.insert(&PAIR, spot(75.5, 11.0, 0.0, 0.0));
        j.import_over(&name, one_piece(-22.0, 9.0));
        j.silent(&format!("soft jaws {soft}, a smaller piece"));
        // By its sizes against the jaws, by its shape 5 mm in one of them.
        let mut j = two_vises(soft);
        let name = j.insert(&PAIR, spot(75.5, 0.0, 0.0, 0.0));
        j.import_over(&name, one_piece(-22.0, 27.0));
        j.said(&name, &name, &format!("soft jaws {soft}, a larger piece"));
        j.posts(AWAY, "a larger piece");
    }
}
