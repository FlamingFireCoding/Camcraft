//! #9966, the hold of 2026-12-30: a job that is held by the old sizes of a piece with an imported
//! shape stays held where the box round the real shape reaches the other steel. It posts only
//! where that box does not reach it. A program that is refused for steel in steel never comes
//! out with a warning in place of the hold.
//! Provenance: our own fixtures over plain vise practice.

use super::imported_shapes::{other_vise, stop_shape};
use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::geometry::Triangle;

const IN: f64 = 25.4;

impl Job {
    /// One hold, on the empty vise, with `words`, the shape of `shape` and the way round. The
    /// post is refused with it, and nothing is said two times.
    pub(super) fn boxed(&mut self, words: &str, shape: &str, case: &str) -> Finding {
        let all = seat_check::findings(&self.world);
        let mut holds = self.holds();
        assert!(holds.len() == 1 && holds[0].fixture == self.empty && holds[0].what.contains(words), "{case}: {words}: {all:?}");
        assert!(!all.iter().any(|f| f.what.contains("nothing checked")), "{case}: {all:?}");
        let f = holds.remove(0);
        // The box round a vise or a nest is full: it can only be made by its sizes.
        let second = if shape == self.empty {
            format!("make the vise '{shape}' by its sizes in CamCraft")
        } else if f.what.contains(&format!("in the soft jaw '{shape}'")) {
            format!("make the soft jaw '{shape}' by its sizes in CamCraft")
        } else {
            "import the shape as it stands clear".to_owned()
        };
        let way = format!("('{shape}' has an imported shape, and the depth is that of a box round it: move the piece, or {second})");
        assert!(f.what.contains(&way) && !f.seats() && f.hang.is_none(), "{case}: {f:?}");
        let why = self.hole(AWAY.0, AWAY.1).expect_err(case);
        assert!(why.contains(&f.what), "{case}: {why}");
        f
    }
}

/// A block of `size` by `size` by `size` whose old sizes are 11 mm in the jaw of the empty vise.
/// Its shape goes from its near side to `y1` past the face of that jaw.
fn block_to(size: f64, y1: f64, z0: f64) -> (Job, String) {
    let mut j = two_vises(false);
    let name = j.block([size, size, size], spot(85.0, 33.0 - 0.5 * size, 0.0, 0.0));
    let h = 0.5 * size;
    j.import_over(&name, cuboid(Point3::new(-h, -h, z0), Point3::new(h, h - 11.0 + y1, size)));
    (j, name)
}

/// The imported block, in mm and in inch sizes: in the jaw it is refused, against it it posts.
#[test]
fn an_imported_block_in_the_jaw_does_not_post() {
    for size in [20.0, 0.75 * IN] {
        for y1 in [0.5, 6.0] {
            let (mut j, name) = block_to(size, y1, 0.0);
            j.boxed(&format!("the block '{name}' stands {y1:.3} mm in a jaw"), &name, &format!("{size}, {y1} in the jaw"));
        }
        for y1 in [0.0, 0.01, -3.0] {
            let (mut j, _) = block_to(size, y1, 0.0);
            j.silent(&format!("{size}, {y1}: clear of the jaw"));
            j.posts(AWAY, "clear of the jaw");
        }
    }
}

/// The shape is clear of the jaw, and it goes down into the bed of the vise.
#[test]
fn an_imported_block_in_the_bed_does_not_post() {
    let (mut j, name) = block_to(20.0, -1.0, -5.0);
    j.boxed(&format!("the block '{name}' stands 5.000 mm in the bed of the vise"), &name, "in the bed");
}

/// The screw housing of a vise with a fixed jaw is steel too.
#[test]
fn an_imported_block_in_the_screw_housing_does_not_post() {
    let mut j = Job::new([60.0, 44.0, 15.0], Location::default());
    j.block([40.0, 40.0, 20.0], spot(0.0, 0.0, -20.0, 0.0));
    let p = sized("6 in", 44.0);
    j.empty = j.vise(&p, spot(400.0, 22.0, -20.0, 0.0));
    let name = j.block([20.0, 20.0, 20.0], spot(400.0, 23.0, -20.0, 0.0));
    // From the frame of the block, whose middle is 1 mm past the jaw face.
    let front = p.jaw_body_depth - p.length - 1.0;
    let deep = 2.0_f64;
    assert!(p.housing_length > 10.0 && p.housing_height > deep, "{p:?}");
    j.import_over(&name, cuboid(Point3::new(-10.0, front, p.housing_height - deep), Point3::new(10.0, front + 10.0, p.housing_height + 20.0)));
    j.boxed(&format!("the block '{name}' stands 2.000 mm in the screw housing of the vise"), &name, "in the housing");
}

/// The imported pair is one piece: in the jaw it is refused, against it it posts.
#[test]
fn an_imported_pair_in_the_jaw_does_not_post() {
    for unit in [1.0, IN / 20.0] {
        for soft in [false, true] {
            for (y1, held) in [(9.0, true), (0.0, false)] {
                let case = format!("sizes by {unit}, soft jaws {soft}, {y1} in the jaw");
                let mut j = two_vises(soft);
                let (tall, thick) = (15.0 * unit, 10.0 * unit);
                let pair = Accessory::Parallels { height: tall, thickness: thick, length: 20.0, spacing: 44.0 - 2.0 * thick };
                let name = j.insert(&pair, spot(85.0, 11.0, 0.0, 0.0));
                j.import_over(&name, cuboid(Point3::new(-10.0, -22.0, 0.0), Point3::new(10.0, 11.0 + y1, tall)));
                if held {
                    let whose = if soft { "the soft jaw '" } else { "a jaw" };
                    j.boxed(&format!("the parallels '{name}' stand 9.000 mm in {whose}"), &name, &case);
                } else {
                    j.silent(&case);
                    j.posts(AWAY, &case);
                }
            }
        }
    }
}

/// The imported vise: the box round it has the room between its jaws in it, so each piece that
/// its old sizes hold there stays held.
#[test]
fn a_block_in_an_imported_vise_does_not_post() {
    let mut j = two_vises(false);
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    let vise = j.empty.clone();
    j.import_over(&vise, other_vise(false));
    let f = j.boxed(&format!("mm in the vise '{vise}'"), &vise, "an imported vise");
    assert!(f.what.contains(&format!("the block '{name}' stands ")), "{f:?}");
    // The jaw of the real vise is not where the old one was: the box ends before the stop.
    let mut j = two_vises(false);
    stop(&mut j, 1.0, 11.0, 0.0);
    let vise = j.empty.clone();
    j.import_over(&vise, cuboid(Point3::new(-62.5, -100.0, -30.0), Point3::new(62.5, 13.0, 30.0)));
    j.silent("the shape ends before the stop");
    j.posts(AWAY, "the shape ends before the stop");
}

/// A soft jaw with a nest that is cut for the block: `y` is the wall of the nest behind it.
fn nested(y: f64) -> Vec<Triangle> {
    let mut t = cuboid(Point3::new(-62.5, y, 0.0), Point3::new(62.5, 20.0, 20.0));
    t.extend(cuboid(Point3::new(-62.5, 0.0, 0.0), Point3::new(-15.0, y, 20.0)));
    t.extend(cuboid(Point3::new(15.0, 0.0, 0.0), Point3::new(62.5, y, 20.0)));
    t
}

/// The price: the box round an imported soft jaw says nothing of the nest in it. The block that
/// is clear in the nest is held, as by the old sizes, and so is the one in the wall of it.
#[test]
fn a_block_in_the_nest_of_an_imported_soft_jaw_stays_held() {
    for wall in [12.0, 8.0] {
        let mut j = two_vises(false);
        let vise = j.empty.clone();
        j.import_over(&vise, super::imported_vise_soft_jaws::base_only());
        let soft = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
        let jaw = j.insert(&soft, spot(128.5, 22.0, 0.0, 0.0));
        j.import_over(&jaw, nested(wall));
        let name = j.block([20.0, 20.0, 20.0], spot(128.5, 23.0, 0.0, 0.0));
        j.boxed(&format!("the block '{name}' stands 11.000 mm in the soft jaw '{jaw}'"), &jaw, &format!("the wall at {wall}"));
    }
}

/// Turned and tilted the vise has the same answers.
#[test]
fn a_tilted_vise_holds_an_imported_block_too() {
    for (axis, deg) in [(2, 30.0), (2, 90.0), (0, 20.0), (1, 35.0), (0, 180.0_f64)] {
        for (y1, held) in [(-1.0, false), (5.0, true)] {
            let case = format!("{deg} about {axis}, the shape to {y1}");
            let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
            j.vise(&sized(CENTRED, 44.0), Location::default());
            j.block([40.0, 40.0, 8.0], Location::default());
            let at = Location { pos: Point3::new(500.0, 40.0, 10.0), rot: quat_from_axis_angle(axis, deg.to_radians()) };
            j.empty = j.vise(&sized(CENTRED, 44.0), at);
            let name = j.block([20.0, 20.0, 20.0], Location { pos: transform_point(Point3::new(-30.0, 23.0, 0.0), at.pos, at.rot), rot: at.rot });
            j.import_over(&name, stop_shape(-10.0, y1));
            if held {
                j.boxed(&format!("the block '{name}' stands 6.000 mm in a jaw"), &name, &case);
            } else {
                j.silent(&case);
            }
        }
    }
}

/// The piece that the old sizes hold is clear by its shape, and a second one that they do not
/// hold is in the jaw by its shape. The job was refused, and it stays refused, for the second.
#[test]
fn a_job_that_was_held_does_not_post_with_another_piece_in_steel() {
    let mut j = two_vises(false);
    let clear = stop(&mut j, 1.0, 11.0, 0.0);
    j.import_over(&clear, stop_shape(-10.0, -1.0));
    let deep = j.block([20.0, 20.0, 20.0], spot(120.0, 12.0, 0.0, 0.0));
    j.import_over(&deep, stop_shape(-10.0, 15.0));
    let f = j.boxed(&format!("the block '{deep}' stands 5.000 mm in a jaw"), &deep, "the second piece");
    assert!(!f.what.contains(&clear), "{f:?}");
}
