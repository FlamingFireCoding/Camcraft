//! #9966, review of the merge with #10009: a vise with an imported shape, and soft jaws of known
//! sizes in it. The shape of the vise says nothing of a block and a soft jaw that have their
//! own sizes: the two are read against each other, and steel in steel holds the post.
//! Provenance: our own fixtures over plain vise practice.

use super::imported_shapes::{other_vise, stop_shape};
use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::geometry::Triangle;

const SOFT: &str = "the soft jaw '";

/// A vise shape with no jaws: its top is at Z0, and the soft jaws on it are its jaws.
pub(super) fn base_only() -> Vec<Triangle> {
    cuboid(Point3::new(-62.5, -100.0, -30.0), Point3::new(62.5, 100.0, 0.0))
}

/// [`two_vises`] with soft jaws, and `shape` over the empty vise.
pub(super) fn soft_in(shape: Vec<Triangle>) -> Job {
    let mut j = two_vises(true);
    let vise = j.empty.clone();
    j.import_over(&vise, shape);
    j
}

fn plain_soft() -> Accessory {
    Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() }
}

/// The rows of the review: against the soft jaw the drill strikes the stop, and drawn in it the
/// job does not post.
#[test]
fn a_stop_in_a_soft_jaw_of_an_imported_vise_does_not_post() {
    for with_jaws in [true, false] {
        for side in [1.0, -1.0] {
            let near = (NEAR.0, side * NEAR.1);
            for into in [0.0, 0.5, 11.0] {
                let case = format!("a shape with jaws {with_jaws}, side {side}, {into} in the soft jaw");
                let mut j = soft_in(if with_jaws { other_vise(true) } else { base_only() });
                let name = stop(&mut j, side, into, 0.0);
                if into == 0.0 { j.strikes(near, &case) } else { j.does_not_post(&name, into, SOFT, near, &case) }
            }
        }
    }
}

/// The old sizes of the vise can miss the soft jaws that stand in its real shape: by them these
/// two are behind the jaws. The block is held all the same.
#[test]
fn a_soft_jaw_outside_the_old_opening_is_read_too() {
    let mut j = two_vises(false);
    let vise = j.empty.clone();
    j.import_over(&vise, base_only());
    j.insert(&plain_soft(), spot(128.5, 22.0, 0.0, 0.0));
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.does_not_post(&name, 11.0, SOFT, NEAR, "outside the old opening");
}

/// Where the stop can stand there is no hold and no word: between the soft jaws, on top of one
/// and behind it.
#[test]
fn a_stop_that_is_clear_of_the_soft_jaws_of_an_imported_vise_posts() {
    for (what, y, z) in [("between", 0.0, 0.0), ("a touch", 12.01, 0.0), ("on top", 32.0, 20.0), ("behind", 52.0, 0.0), ("against its back", 51.99, 0.0)] {
        let mut j = soft_in(base_only());
        j.block([20.0, 20.0, 20.0], spot(110.0, y, z, 0.0));
        j.silent(what);
        j.posts(AWAY, what);
    }
}

/// A stop that comes in through the back of the soft jaw is held with the way back out, and not
/// with its way through the jaw to the face.
#[test]
fn a_stop_in_the_back_of_a_soft_jaw_says_how_far_it_is_in_it() {
    let mut j = soft_in(base_only());
    let name = stop(&mut j, 1.0, 40.0 - 1.642, 0.0);
    j.does_not_post(&name, 1.642, SOFT, AWAY, "from behind");
}

/// The vise and one more piece have imported shapes: what no sizes tell is said, on the block,
/// and it is held where the old sizes hold it.
#[test]
fn a_second_imported_shape_at_an_imported_vise_is_said_or_held() {
    // The stop is against the soft jaw by its sizes, and 5 mm in it by its shape.
    let mut j = soft_in(base_only());
    let name = stop(&mut j, 1.0, 0.0, 0.0);
    j.import_over(&name, stop_shape(-10.0, 15.0));
    j.said(&name, &name, "a larger stop");
    j.posts(AWAY, "a larger stop");
    // By its shape it ends before the soft jaw.
    let mut j = soft_in(base_only());
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.import_over(&name, stop_shape(-10.0, -1.0));
    j.silent("a smaller stop");
    // The soft jaw has another shape.
    let mut j = two_vises(false);
    let vise = j.empty.clone();
    j.import_over(&vise, base_only());
    let jaw = j.insert(&plain_soft(), spot(128.5, 22.0, 0.0, 0.0));
    j.import_over(&jaw, cuboid(Point3::new(-62.5, 1.0, 0.0), Point3::new(62.5, 20.0, 20.0)));
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.boxed(&format!("the block '{name}' stands 10.000 mm in the soft jaw '{jaw}'"), &jaw, "another soft jaw");
}

/// The nest of a soft jaw is its own size: a stop in a nest that is cut through has no hold, and
/// one 3 mm in the wall of it has.
#[test]
fn the_nest_of_a_soft_jaw_of_an_imported_vise_is_read() {
    let shape = NestShape::Outline { loops: vec![vec![[-30.0, 0.0], [30.0, 0.0], [30.0, 8.0], [-30.0, 8.0]]] };
    let spec = JawSpec { nest: Some(Nest { shape, depth: 20.0, clearance: 0.0 }), ..JawSpec::default() };
    for (into, held) in [(7.0, false), (11.0, true)] {
        let mut j = two_vises(false);
        let vise = j.empty.clone();
        j.import_over(&vise, base_only());
        j.insert(&Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: spec.clone() }, spot(128.5, 22.0, 0.0, 0.0));
        let name = j.block([20.0, 20.0, 20.0], spot(128.5, 12.0 + into, 0.0, 0.0));
        if held { drop(j.held(&name, 3.0, SOFT, "in the wall of the nest")) } else { j.silent("in the nest") }
    }
}

/// A soft jaw between the jaws of a vise that has its sizes is that vise's own: an imported vise
/// that is far from it does not take the hold.
#[test]
fn the_hold_is_on_the_vise_that_has_the_soft_jaw() {
    let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    let far = j.vise(&sized(CENTRED, 44.0), spot(-500.0, 0.0, 0.0, 0.0));
    j.import_over(&far, base_only());
    j.empty = j.vise(&sized(CENTRED, 84.0), spot(500.0, 0.0, 0.0, 0.0));
    j.insert(&plain_soft(), spot(500.0, 22.0, 0.0, 0.0));
    let name = j.block([20.0, 20.0, 20.0], spot(447.0, 23.0, 0.0, 0.0));
    let holds: Vec<Finding> = j.holds().into_iter().filter(|f| f.what.contains(SOFT)).collect();
    assert!(holds.len() == 1 && holds[0].fixture == j.empty && holds[0].what.contains(&name), "{holds:?}");
}

/// Turned and tilted the answer is the same, and two vises with imported shapes say it one time.
#[test]
fn a_tilted_imported_vise_reads_its_soft_jaw_one_time() {
    for (axis, deg) in [(2, 30.0), (0, 20.0), (1, 35.0), (0, 180.0_f64)] {
        for into in [0.0, 11.0] {
            let case = format!("{deg} about {axis}, {into} in the soft jaw");
            let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
            j.vise(&sized(CENTRED, 44.0), Location::default());
            j.block([40.0, 40.0, 8.0], Location::default());
            let at = Location { pos: Point3::new(500.0, 40.0, 10.0), rot: quat_from_axis_angle(axis, deg.to_radians()) };
            let on = |x: f64, y: f64| Location { pos: transform_point(Point3::new(x, y, 0.0), at.pos, at.rot), rot: at.rot };
            j.empty = j.vise(&sized(CENTRED, 44.0), at);
            let far = j.vise(&sized(CENTRED, 44.0), spot(-500.0, 0.0, 0.0, 0.0));
            for vise in [j.empty.clone(), far] {
                j.import_over(&vise, base_only());
            }
            j.insert(&plain_soft(), on(0.0, 22.0));
            let name = j.block([20.0, 20.0, 20.0], on(-53.0, 12.0 + into));
            let holds = j.holds();
            if into == 0.0 {
                j.silent(&case);
            } else {
                let words = format!("the block '{name}' stands 11.000 mm in {SOFT}");
                assert!(holds.len() == 1 && holds[0].what.contains(&words), "{case}: {holds:?}");
            }
        }
    }
}
