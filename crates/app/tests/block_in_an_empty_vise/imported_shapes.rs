//! #9966 with #10009: a shape that is imported over a block, over an empty vise or over a soft
//! jaw in it. Where the box round the real shape reaches the other steel, a job that the old
//! sizes hold stays held (`imported_and_held`), and in each other job the post says that nothing
//! checked the two. Where the box does not reach it there is no hold and no word.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::UpdateModel;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::project;

/// The stop of [`stop`] from `y0` to `y1` in its own frame, in place of -10 to 10.
pub(super) fn stop_shape(y0: f64, y1: f64) -> Vec<Triangle> {
    cuboid(Point3::new(-10.0, y0, 0.0), Point3::new(10.0, y1, 20.0))
}

impl Job {
    pub(super) fn import_over(&mut self, name: &str, shape: Vec<Triangle>) {
        let cmd = UpdateModel::new(&self.world, name, Mesh::from_facets(shape)).expect("shape");
        self.h.execute(&self.world, cmd);
    }

    /// No hold. One warning, on `block`, that names the empty vise and the one with the shape.
    pub(super) fn said(&self, block: &str, shape: &str, case: &str) {
        let all = seat_check::findings(&self.world);
        let words = format!("it stands at the vise '{}', and '{shape}' has an imported shape", self.empty);
        let said: Vec<&Finding> = all.iter().filter(|f| f.what.contains("imported shape")).collect();
        assert!(said.len() == 1 && said[0].fixture == block && said[0].level == Level::Unchecked, "{case}: {all:?}");
        assert!(said[0].what.contains(&words), "{case}: {words}: {all:?}");
        assert!(self.holds().is_empty(), "{case}: {all:?}");
    }

    /// No hold, and no word of a shape.
    pub(super) fn silent(&self, case: &str) {
        let all = seat_check::findings(&self.world);
        assert!(!all.iter().any(|f| f.level == Level::Hold || f.what.contains("imported shape")), "{case}: {all:?}");
    }
}

/// The mesh of the empty vise of [`two_vises`] with one more piece in it.
pub(super) fn other_vise(soft: bool) -> Vec<Triangle> {
    let mut t = sized(CENTRED, if soft { 84.0 } else { 44.0 }).mesh().expect("vise");
    t.extend(cuboid(Point3::new(-1.0, -1.0, 1.0), Point3::new(1.0, 1.0, 2.0)));
    t
}

#[test]
fn a_shape_imported_over_the_block_or_the_vise_is_said_where_no_size_holds() {
    // By its sizes 11 mm in the jaw, by its shape against it.
    let mut j = two_vises(false);
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.import_over(&name, stop_shape(-10.0, -1.0));
    j.silent("a smaller stop");
    j.posts(AWAY, "a smaller stop");
    // By its sizes against the jaw, by its shape 5 mm in it.
    let mut j = two_vises(false);
    let name = stop(&mut j, 1.0, 0.0, 0.0);
    j.import_over(&name, stop_shape(-10.0, 15.0));
    j.said(&name, &name, "a larger stop");
    j.posts(AWAY, "a larger stop");
    // The vise has another shape, and the stop is against its old jaw. Far from it: no word.
    for (x, near) in [(75.5, true), (400.0, false)] {
        let mut j = two_vises(false);
        let name = j.block([20.0, 20.0, 20.0], spot(x, 12.0, 0.0, 0.0));
        let vise = j.empty.clone();
        j.import_over(&vise, other_vise(false));
        if near { j.said(&name, &vise, "another vise") } else { j.silent("far from the other vise") }
        j.posts(AWAY, "another vise");
    }
}

#[test]
fn a_cut_soft_jaw_and_the_steel_behind_it_hold() {
    let soft = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
    let job = |y: f64| {
        let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
        j.vise(&sized(CENTRED, 44.0), Location::default());
        j.block([40.0, 40.0, 8.0], Location::default());
        j.empty = j.vise(&sized(CENTRED, 84.0), spot(128.5, 0.0, 0.0, 0.0));
        let jaw = j.insert(&soft, spot(128.5, 22.0, 0.0, 0.0));
        // Cut away beside the stop: by its sizes the stop is in it.
        let mut t = cuboid(Point3::new(-62.5, 12.0, 0.0), Point3::new(62.5, 20.0, 20.0));
        t.extend(cuboid(Point3::new(-40.0, 0.0, 0.0), Point3::new(62.5, 12.0, 20.0)));
        j.import_over(&jaw, t);
        let name = j.block([20.0, 20.0, 20.0], spot(75.5, y, 0.0, 0.0));
        (j, name, jaw)
    };
    let (mut j, name, jaw) = job(23.0);
    j.boxed(&format!("the block '{name}' stands 11.000 mm in the soft jaw '{jaw}'"), &jaw, "a cut soft jaw");
    // Through the soft jaw into the jaw of the vise, which has its own shape: Y42 is its face.
    let (j, name, _) = job(37.0);
    j.held(&name, 5.0, "a jaw", "the jaw behind the cut soft jaw");
}

/// One of two soft jaws has another shape. The other one has its sizes, and a stop in it is held.
#[test]
fn a_soft_jaw_beside_an_imported_one_still_holds() {
    let soft = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
    for side in [1.0, -1.0] {
        let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
        j.vise(&sized(CENTRED, 44.0), Location::default());
        j.block([40.0, 40.0, 8.0], Location::default());
        j.empty = j.vise(&sized(CENTRED, 84.0), spot(128.5, 0.0, 0.0, 0.0));
        let cut = j.insert(&soft, spot(128.5, 22.0, 0.0, 0.0));
        let known = j.insert(&soft, spot(128.5, -22.0, 0.0, 180.0));
        j.import_over(&cut, cuboid(Point3::new(-62.5, 1.0, 0.0), Point3::new(62.5, 20.0, 20.0)));
        let name = stop(&mut j, side, 11.0, 0.0);
        if side > 0.0 {
            j.boxed(&format!("the block '{name}' stands 10.000 mm in the soft jaw '{cut}'"), &cut, "in the one with the shape");
        } else {
            j.does_not_post(&name, 11.0, &format!("the soft jaw '{known}'"), (NEAR.0, -NEAR.1), "in the known one");
        }
    }
}

/// A tilted vise reads the shape in its own frame, and a block with its own shape beside an
/// imported one is held as before.
#[test]
fn a_tilted_vise_reads_the_shape_and_holds_the_other_block() {
    let at = Location { pos: Point3::new(500.0, 40.0, 10.0), rot: quat_from_axis_angle(0, 20.0_f64.to_radians()) };
    let on = |x: f64, y: f64| Location { pos: transform_point(Point3::new(x, y, 0.0), at.pos, at.rot), rot: at.rot };
    for (y, y0, y1, reaches) in [(23.0, -10.0, -1.0, false), (12.0, -10.0, 15.0, true)] {
        let case = format!("the shape reaches the jaw: {reaches}");
        let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
        j.vise(&sized(CENTRED, 44.0), Location::default());
        j.block([40.0, 40.0, 8.0], Location::default());
        j.empty = j.vise(&sized(CENTRED, 44.0), at);
        let name = j.block([20.0, 20.0, 20.0], on(-53.0, y));
        j.import_over(&name, stop_shape(y0, y1));
        if reaches { j.said(&name, &name, &case) } else { j.silent(&case) }
        let other = j.block([20.0, 20.0, 20.0], on(20.0, 23.0));
        j.held_beside(&other, &case);
    }
}

impl Job {
    /// The hold of the empty vise names `block` 11 mm in a jaw.
    fn held_beside(&self, block: &str, case: &str) {
        let holds = self.holds();
        let words = format!("the block '{block}' stands 11.000 mm in a jaw");
        assert!(holds.len() == 1 && holds[0].fixture == self.empty && holds[0].what.contains(&words), "{case}: {holds:?}");
    }
}

/// A saved file gives the vise, the block and the soft jaws back with the shape of their sizes:
/// none of them counts as imported, and the block is still held.
#[test]
fn a_reopened_file_still_holds_the_block() {
    for soft in [false, true] {
        let mut j = two_vises(soft);
        let name = stop(&mut j, 1.0, 11.0, 0.0);
        let text = project::save_text(&j.world).expect("saved");
        let world = new_world();
        project::open(&world, &text).expect("opened");
        j.world = world;
        j.held(&name, 11.0, if soft { "the soft jaw '" } else { "a jaw" }, &format!("reopened, soft jaws {soft}"));
    }
}
