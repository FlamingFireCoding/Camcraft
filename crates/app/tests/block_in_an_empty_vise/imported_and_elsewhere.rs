//! #9966, the order of 2026-12-30: the hold by the old sizes of an imported shape goes away only
//! where the box round the real shape meets no other fixture of the setup. A soft jaw is read
//! where it stands on the machine too: against the jaw of the vise, also when it is drawn in it.
//! Provenance: our own fixtures over plain vise practice; the jobs are those of the reviews of
//! #9983.

use super::imported_shapes::{other_vise, stop_shape};
use super::imported_vise_soft_jaws::base_only;
use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::{ImportFixture, ImportModel, InsertFixture};
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::modvise;
use camcraft_app::schema::Facets;
use flecs_ecs::prelude::*;

fn solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

fn soft(width: f64) -> Accessory {
    Accessory::SoftJaw { width, height: 20.0, thickness: 20.0, spec: JawSpec::default() }
}

impl Job {
    /// One hold, on the empty vise, with each of `words`, and no program.
    fn still_held(&mut self, words: &[&str], case: &str) {
        let holds = self.holds();
        assert!(holds.len() == 1 && holds[0].fixture == self.empty && !holds[0].seats(), "{case}: {holds:?}");
        for w in words {
            assert!(holds[0].what.contains(w), "{case}: {w}: {holds:?}");
        }
        let why = self.hole(AWAY.0, AWAY.1).expect_err(case);
        assert!(why.contains(&holds[0].what), "{case}: {why}");
    }

    /// A plain fixture: a mesh with no sizes.
    fn plain(&mut self, lo: [f64; 3], hi: [f64; 3]) -> String {
        let model = ImportModel::from_mesh("steel", Mesh::from_facets(solid(lo, hi)));
        let cmd = ImportFixture::new(&self.world, model, self.setup).expect("a plain fixture");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// The fixed jaw of a mod vise with the middle of its face at `x`, `y`.
    fn mod_jaw(&mut self, x: f64, y: f64) -> String {
        let jaw = modvise::preset("1 in grid 3/8-16").expect("preset").fixed();
        let entry = FixtureEntry {
            name: jaw.base_name(),
            note: None,
            datum: Location::default(),
            facets: jaw.mesh().expect("jaw"),
            step_source: None,
            profile: None,
        };
        let at = spot(x - jaw.centre_x(), y - jaw.face_y(), 0.0, 0.0);
        let cmd = InsertFixture::new(&self.world, &entry, self.setup, at).expect("jaw").with_mod_jaw(jaw);
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }
}

/// [`two_vises`] with the jaws of the empty vise at Y42 and Y-42.
fn empty_beside() -> Job {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.vise(&sized(CENTRED, 44.0), Location::default());
    j.block([40.0, 40.0, 8.0], Location::default());
    j.empty = j.vise(&sized(CENTRED, 84.0), spot(128.5, 0.0, 0.0, 0.0));
    j
}

/// [`empty_beside`] with a soft jaw drawn from Y27 to Y47: 5 mm in the jaw. On the machine its
/// face is at Y22.
fn too_deep(width: f64) -> (Job, String) {
    let mut j = empty_beside();
    let jaw = j.insert(&soft(width), spot(128.5, 27.0, 0.0, 0.0));
    (j, jaw)
}

/// Job 1a: the soft jaw has an imported shape with the same box.
#[test]
fn an_imported_soft_jaw_is_read_where_it_stands() {
    for (y, held) in [(15.0, true), (12.0, false)] {
        let (mut j, jaw) = too_deep(125.0);
        let mut shape = solid([-62.5, 0.0, 0.0], [62.5, 20.0, 20.0]);
        shape.extend(solid([-1.0, 5.0, 5.0], [1.0, 6.0, 6.0]));
        j.import_over(&jaw, shape);
        // Of known sizes, from Y5 to Y25. Held by the old sizes at Y15 only.
        let name = j.block([20.0, 20.0, 20.0], spot(75.5, y, 0.0, 0.0));
        if held {
            let words = format!("the block '{name}' stands 3.000 mm in the soft jaw '{jaw}' ('{jaw}' has an imported shape");
            j.still_held(&[&words, &format!("make the soft jaw '{jaw}' by its sizes in CamCraft")], "1a");
        } else {
            j.silent("against the soft jaw as it stands");
            j.posts(AWAY, "against the soft jaw as it stands");
        }
    }
}

/// Job 1b: the soft jaw has its sizes, and the shape of the block ends at `Y25` or at `Y22`.
#[test]
fn an_imported_block_is_read_against_the_soft_jaw_where_it_stands() {
    for (y1, held) in [(2.0, true), (-1.0, false)] {
        let (mut j, jaw) = too_deep(125.0);
        let name = j.block([20.0, 20.0, 20.0], spot(75.5, 23.0, 0.0, 0.0));
        j.import_over(&name, stop_shape(-10.0, y1));
        if held {
            let words = format!("the block '{name}' stands 3.000 mm in the soft jaw '{jaw}' ('{name}' has an imported shape");
            j.still_held(&[&words, "or import the shape as it stands clear"], "1b");
        } else {
            j.silent("against the soft jaw as it stands");
            j.posts(AWAY, "against the soft jaw as it stands");
        }
    }
}

/// A soft jaw that is wider than an imported vise: where its jaws are is not known, so the soft
/// jaw can stand each place in front of the one where it is drawn. The block is past the end of
/// the vise.
#[test]
fn a_soft_jaw_in_an_imported_vise_can_stand_nearer() {
    let (mut j, jaw) = too_deep(170.0);
    let vise = j.empty.clone();
    j.import_over(&vise, other_vise(true));
    let name = j.block([20.0, 20.0, 20.0], spot(205.0, 23.0, 0.0, 0.0));
    j.import_over(&name, stop_shape(-10.0, 2.0));
    j.still_held(&[&format!("the block '{name}' stands "), &format!("in the soft jaw '{jaw}'")], "past the end of the vise");
}

/// The block is held for the empty vise by its old sizes. Its real shape is far from that vise,
/// 5 mm in a mod vise jaw or in a plain fixture, or 1 mm clear of it.
#[test]
fn an_imported_block_in_another_fixture_does_not_post() {
    for in_mod_jaw in [true, false] {
        for (deep, held) in [(5.0, true), (-1.0, false)] {
            let case = format!("a mod vise jaw {in_mod_jaw}, {deep} in it");
            let mut j = two_vises(false);
            let name = stop(&mut j, 1.0, 11.0, 0.0);
            // The block is at Y23, and the other steel ends at Y300.
            j.import_over(&name, solid([-10.0, 277.0 - deep, 0.0], [10.0, 297.0 - deep, 20.0]));
            let other = if in_mod_jaw { j.mod_jaw(75.5, 300.0) } else { j.plain([50.0, 270.0, 0.0], [100.0, 300.0, 30.0]) };
            if held {
                let whose = if in_mod_jaw { format!("the mod vise jaw '{other}'") } else { format!("the box round the fixture '{other}'") };
                j.still_held(&[&format!("the block '{name}' stands 5.000 mm in {whose}"), "move the piece"], &case);
                assert_eq!(j.holds()[0].refusal.as_deref(), Some("move the two fixtures apart"), "{case}");
            } else {
                j.posts(AWAY, &case);
            }
        }
    }
}

/// The real shape is clear of the vise and 7 mm in a second block, or against it. The same with
/// a pair.
#[test]
fn an_imported_piece_in_a_second_block_does_not_post() {
    for pair in [false, true] {
        for (y, held) in [(10.0, true), (3.0, false)] {
            let case = format!("a pair {pair}, the second block at {y}");
            let mut j = two_vises(false);
            let name = if pair {
                let what = Accessory::Parallels { height: 20.0, thickness: 4.0, length: 20.0, spacing: 12.0 };
                j.insert(&what, spot(75.5, 23.0, 0.0, 0.0))
            } else {
                stop(&mut j, 1.0, 11.0, 0.0)
            };
            j.import_over(&name, stop_shape(-10.0, -1.0));
            let other = j.block([20.0, 20.0, 20.0], spot(75.5, y, 0.0, 0.0));
            if held {
                let words = if pair { format!("the parallels '{name}' stand") } else { format!("the block '{name}' stands") };
                j.still_held(&[&format!("{words} 7.000 mm in the block '{other}'")], &case);
            } else {
                j.silent(&case);
                j.posts(AWAY, &case);
            }
        }
    }
}

/// The imported shape is that of the vise. It ends before the stop, and it is 5 mm in a plain
/// fixture at its other end.
#[test]
fn an_imported_vise_in_another_fixture_does_not_post() {
    for (y, held) in [(-95.0, true), (-101.0, false)] {
        let mut j = two_vises(false);
        stop(&mut j, 1.0, 11.0, 0.0);
        let vise = j.empty.clone();
        j.import_over(&vise, solid([-62.5, -100.0, -30.0], [62.5, 13.0, 30.0]));
        let other = j.plain([118.5, y - 30.0, -10.0], [138.5, y, 10.0]);
        if held {
            let words = format!("the vise '{vise}' stands 5.000 mm in the box round the fixture '{other}' ('{vise}' has an imported shape");
            j.still_held(&[&words, &format!("make the vise '{vise}' by its sizes in CamCraft")], "the vise");
        } else {
            j.posts(AWAY, "the vise is clear");
        }
    }
}

/// An imported plate of 0.035 mm on the seam of the jaw and the bed is half in each of them.
#[test]
fn a_thin_plate_on_the_seam_of_jaw_and_bed_does_not_post() {
    let mut j = two_vises(false);
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.import_over(&name, solid([-10.0, 0.0, -0.0175], [10.0, 10.0, 0.0175]));
    j.still_held(&[&format!("the block '{name}' stands 11.000 mm in a jaw")], "on the seam");
}

/// The block and the soft jaw both have imported shapes: the text names the two and each way.
#[test]
fn two_imported_shapes_are_both_named() {
    let (mut j, jaw) = too_deep(125.0);
    j.import_over(&jaw, solid([-62.5, 1.0, 0.0], [62.5, 20.0, 20.0]));
    let name = j.block([20.0, 20.0, 20.0], spot(75.5, 23.0, 0.0, 0.0));
    j.import_over(&name, stop_shape(-10.0, 3.0));
    let ways = format!(
        "('{jaw}' and '{name}' have imported shapes, and the depth is that of the boxes round them: move the piece, or import the shape as it stands clear, or make the soft jaw '{jaw}' by its sizes in CamCraft)"
    );
    j.still_held(&[&format!("the block '{name}' stands 3.000 mm in the soft jaw '{jaw}'"), &ways], "two shapes");
}

/// The setup of the pins below: the stop is held by its old sizes only, its real shape ends 1 mm
/// before the jaw. With `old_hold` false there is no stop, and nothing holds the setup.
fn only_the_old_sizes(old_hold: bool) -> Job {
    let mut j = two_vises(false);
    if old_hold {
        let name = stop(&mut j, 1.0, 11.0, 0.0);
        j.import_over(&name, stop_shape(-10.0, -1.0));
    }
    j
}

/// Two fixtures of known sizes in each other cannot be set up. A mod vise jaw, or a plain fixture,
/// comes from behind into the back of the empty vise. `main` holds the job by the old sizes of the
/// stop, so it stays held; with the jaw against the vise, or beside it, it posts.
#[test]
fn two_fixtures_in_each_other_keep_the_hold() {
    let back = -22.0 - sized(CENTRED, 44.0).jaw_body_depth;
    for in_mod_jaw in [true, false] {
        for (deep, held) in [(5.0, true), (0.5, true), (0.01, false), (0.0, false), (-10.0, false)] {
            let case = format!("a mod vise jaw {in_mod_jaw}, {deep} in the vise");
            let mut j = only_the_old_sizes(true);
            let y = back + deep;
            let other = if in_mod_jaw { j.mod_jaw(128.5, y) } else { j.plain([110.0, y - 30.0, 0.0], [147.0, y, 20.0]) };
            if held {
                let who = if in_mod_jaw { format!("the mod vise jaw '{other}'") } else { format!("the box round the fixture '{other}'") };
                j.still_held(&[&format!("{who} stands {deep:.3} mm in the vise '{}'", j.empty)], &case);
                assert_eq!(j.holds()[0].refusal.as_deref(), Some("move the two fixtures apart"), "{case}");
            } else {
                j.silent(&case);
                j.posts(AWAY, &case);
            }
        }
    }
}

/// It keeps a hold and makes none: with no old sizes in the jaw, the mod vise jaw 5 mm in the
/// vise posts, as on `main`.
#[test]
fn two_fixtures_in_each_other_make_no_new_hold() {
    let mut j = only_the_old_sizes(false);
    j.mod_jaw(128.5, -17.0 - sized(CENTRED, 44.0).jaw_body_depth);
    j.posts(AWAY, "nothing was held");
}

/// A soft jaw that is drawn in the jaw of its vise is no overlap: it stands against that jaw. One
/// that goes 4 mm down into the bed is, also with an imported shape, and so are two soft jaws in
/// each other.
#[test]
fn a_soft_jaw_in_other_steel_keeps_the_hold() {
    for (y, z, imported, two, held) in [
        (27.0, 0.0, false, false, None),
        (27.0, 0.0, true, false, None),
        (22.0, -4.0, false, false, Some("4.000 mm in the vise '")),
        (22.0, -4.0, true, false, Some("4.000 mm in the vise '")),
        (27.0, 0.0, false, true, Some("mm in the soft jaw '")),
    ] {
        let case = format!("a soft jaw at Y{y}, Z{z}, imported {imported}, a second one {two}");
        let mut j = empty_beside();
        let jaw = j.insert(&soft(125.0), spot(128.5, y, z, 0.0));
        if imported {
            let mut shape = solid([-62.5, 0.0, 0.0], [62.5, 20.0, 20.0]);
            shape.extend(solid([-1.0, 5.0, 5.0], [1.0, 6.0, 6.0]));
            j.import_over(&jaw, shape);
        }
        if two {
            j.insert(&soft(60.0), spot(140.0, 12.0, 0.0, 0.0));
        }
        // By its old sizes 11 mm in the soft jaw, and its real shape is far from each fixture.
        let name = j.block([20.0, 20.0, 20.0], spot(75.5, 23.0, 0.0, 0.0));
        j.import_over(&name, stop_shape(-10.0, -9.0));
        match held {
            Some(words) => j.still_held(&["the soft jaw '", words], &case),
            None => j.posts(AWAY, &case),
        }
    }
}

/// A fixture with no loaded shape has no box, so nothing says that it is clear: the hold of
/// `main` stays. With its shape the same job is free, and with no old hold there is no new one.
#[test]
fn a_fixture_with_no_shape_keeps_the_hold() {
    for what in ["plain", "mod vise jaw", "block", "pair"] {
        for (old_hold, lost, held) in [(true, true, true), (true, false, false), (false, true, false)] {
            let case = format!("{what}, held by the old sizes {old_hold}, its shape is lost {lost}");
            let mut j = only_the_old_sizes(old_hold);
            let name = match what {
                "plain" => j.plain([118.5, 200.0, 0.0], [138.5, 220.0, 20.0]),
                "mod vise jaw" => j.mod_jaw(128.5, 300.0),
                "block" => j.block([20.0, 20.0, 20.0], spot(128.5, 200.0, 0.0, 0.0)),
                _ => j.insert(&Accessory::Parallels { height: 20.0, thickness: 4.0, length: 20.0, spacing: 12.0 }, spot(128.5, 200.0, 0.0, 0.0)),
            };
            if lost {
                let (_, e) = camcraft_app::model::named_entities(&j.world).into_iter().find(|(n, _)| *n == name).expect("the fixture");
                e.entity_view(&j.world).remove(Facets::id());
            }
            if held {
                j.still_held(&[&format!("the fixture '{name}' has no shape that can be read")], &case);
                assert_eq!(j.holds()[0].refusal.as_deref(), Some("import the shape of that fixture again, or, if it has sizes, make it again in CamCraft"), "{case}");
            } else {
                assert!(j.holds().is_empty(), "{case}: {:?}", j.holds());
            }
        }
    }
}

/// A soft jaw in the box round an imported vise: that shape does not say where its jaws are. The
/// job that `main` holds stays held, with the way round in the text. In a vise that has its sizes
/// the same soft jaw is free, and so is one that stands on the box. It makes no new hold.
#[test]
fn a_soft_jaw_in_an_imported_vise_keeps_the_hold() {
    for (shape, y, old_hold, held) in [
        (Some(other_vise(true)), 27.0, true, true),
        (Some(other_vise(true)), 22.0, true, true),
        (None, 27.0, true, false),
        (None, 22.0, true, false),
        (Some(base_only()), 22.0, true, false),
        (Some(other_vise(true)), 27.0, false, false),
    ] {
        for imported in [false, true] {
            let case = format!("an imported vise {}, a soft jaw at Y{y}, imported {imported}, held by the old sizes {old_hold}", shape.is_some());
            let mut j = empty_beside();
            let vise = j.empty.clone();
            if let Some(shape) = shape.clone() {
                j.import_over(&vise, shape);
            }
            let jaw = j.insert(&soft(125.0), spot(128.5, y, 0.0, 0.0));
            if imported {
                j.import_over(&jaw, solid([-62.5, 1.0, 0.0], [62.5, 20.0, 20.0]));
            }
            if old_hold {
                // By its old sizes in the soft jaw, and its real shape is far from each fixture.
                let name = j.block([20.0, 20.0, 20.0], spot(75.5, 23.0, 0.0, 0.0));
                j.import_over(&name, solid([-10.0, 277.0, 0.0], [10.0, 297.0, 20.0]));
            }
            if held {
                let words = format!("the soft jaw '{jaw}' stands ");
                j.still_held(&[&words, &format!("mm in the vise '{vise}'"), &format!("make the vise '{vise}' by its sizes in CamCraft")], &case);
            } else {
                j.posts(AWAY, &case);
            }
        }
    }
}

/// The soft jaw of [`too_deep`] with a block that `main` holds by its old sizes, 11 mm in the soft
/// jaw. The real shape of the block is far from each fixture. A `wide` one goes 44 mm past the end
/// of its vise, away from the vise with the stock.
fn too_deep_and_held(wide: bool, imported: bool) -> (Job, String) {
    if wide { wide_and_held(170.0, 150.0, imported) } else { wide_and_held(125.0, 128.5, imported) }
}

/// The same with a soft jaw `width` wide and its middle at `x`.
fn wide_and_held(width: f64, x: f64, imported: bool) -> (Job, String) {
    let mut j = empty_beside();
    let jaw = j.insert(&soft(width), spot(x, 27.0, 0.0, 0.0));
    if imported {
        let mut shape = solid([-0.5 * width, 0.0, 0.0], [0.5 * width, 20.0, 20.0]);
        shape.extend(solid([-1.0, 5.0, 5.0], [1.0, 6.0, 6.0]));
        j.import_over(&jaw, shape);
    }
    let name = j.block([20.0, 20.0, 20.0], spot(75.5, 23.0, 0.0, 0.0));
    j.import_over(&name, solid([-10.0, 277.0, 0.0], [10.0, 297.0, 20.0]));
    (j, jaw)
}

/// The soft jaw is drawn from Y27, and it stands from Y22, against the jaw of its own vise. The
/// other fixture ends at Y26: 1 mm clear of the drawn one and 4 mm in the real one. With its end
/// at Y15 it is clear of the two.
#[test]
fn a_soft_jaw_where_it_stands_in_each_other_fixture_keeps_the_hold() {
    for what in ["an imported vise", "a vise", "a plain fixture", "a mod vise jaw", "a soft jaw", "an imported soft jaw"] {
        for imported in [false, true] {
            for (end, held) in [(26.0, true), (15.0, false)] {
                let case = format!("{what} to Y{end}, the soft jaw imported {imported}");
                // Past the end of its vise there is room for a vise or a mod vise jaw.
                let past = matches!(what, "a vise" | "a mod vise jaw");
                let (mut j, jaw) = too_deep_and_held(past, imported);
                let other = match what {
                    "an imported vise" => {
                        let second = j.vise(&sized(CENTRED, 44.0), spot(500.0, 0.0, 0.0, 0.0));
                        j.import_over(&second, solid([-381.5, end - 3.0, 0.0], [-361.5, end, 20.0]));
                        second
                    }
                    "a vise" => {
                        let p = sized(CENTRED, 44.0);
                        j.vise(&p, spot(254.0, end - 22.0 - p.jaw_body_depth, 0.0, 0.0))
                    }
                    "a plain fixture" => j.plain([118.5, end - 3.0, 0.0], [138.5, end, 20.0]),
                    "a mod vise jaw" => {
                        let half = 0.5 * modvise::preset("1 in grid 3/8-16").expect("preset").fixed().body_width;
                        j.mod_jaw(192.0 + half, end)
                    }
                    _ => {
                        let second = j.insert(&soft(60.0), spot(128.5, end - 20.0, 0.0, 0.0));
                        if what == "an imported soft jaw" {
                            j.import_over(&second, solid([-30.0, 1.0, 0.0], [30.0, 20.0, 20.0]));
                        }
                        second
                    }
                };
                if held {
                    let one = format!("'{jaw}' stands 4.000 mm in ");
                    let two = format!("'{other}' stands 4.000 mm in ");
                    let holds = j.holds();
                    assert!(holds.iter().any(|f| f.what.contains(&one) || f.what.contains(&two)), "{case}: {holds:?}");
                    j.still_held(&[&format!("'{jaw}'"), &format!("'{other}'")], &case);
                } else {
                    j.posts(AWAY, &case);
                }
            }
        }
    }
}

/// A soft jaw has one place in the setup. It is drawn in the plus jaw of its vise and in a jaw of a
/// second vise, and it is clear of each of the two at the place against that one. The hold of
/// `main` goes away only where one place is clear of the two vises: it does not reach the second
/// one, or there is room, or the faces are in one line, or one place is before the two faces.
#[test]
fn a_soft_jaw_between_two_vises_keeps_the_hold() {
    for (wide, x, opening, at, held) in [
        // The row of the review. This soft jaw goes into the vise with the stock too, so it has
        // three places. The one at that vise, Y2 to Y22, is the nearest to clear.
        (170.0, 128.5, 84.0, (258.5, 74.0), Some("15.000")),
        // Clear of that vise: Y22 to Y42 is in the second vise, Y32 to Y52 in the first one.
        (170.0, 150.0, 84.0, (258.5, 74.0), Some("10.000")),
        (125.0, 128.5, 84.0, (258.5, 74.0), None),
        // Room for 12 mm between the two jaws, then for 22 mm.
        (200.0, 166.0, 84.0, (253.5, 72.0), Some("8.000")),
        (200.0, 166.0, 84.0, (253.5, 62.0), None),
        // The two plus jaws, in one line, and one of them 1 mm nearer.
        (170.0, 150.0, 84.0, (254.0, 0.0), None),
        (170.0, 150.0, 82.0, (254.0, 0.0), None),
    ] {
        for imported in [false, true] {
            let case = format!("{wide} wide, the second vise {opening} open at {at:?}, imported {imported}");
            let (mut j, jaw) = wide_and_held(wide, x, imported);
            j.vise(&sized(CENTRED, opening), spot(at.0, at.1, 0.0, 0.0));
            match held {
                Some(deep) => j.still_held(&[&format!("the soft jaw '{jaw}' stands {deep} mm in the vise '")], &case),
                None => j.posts(AWAY, &case),
            }
        }
    }
}

/// A corrupt mesh with one point too far away to compute with: its box says nothing, so the plain
/// fixture 5 mm in the jaw is not clear. A far point that can be read makes a box over all.
#[test]
fn a_box_that_is_too_large_to_read_keeps_the_hold() {
    for (far, words) in [(-1e6, "in the box round the fixture '"), (-1e160, "has no shape that can be read"), (-1e300, "has no shape that can be read")] {
        let mut j = only_the_old_sizes(true);
        let mut shape = solid([110.0, 17.0, 0.0], [147.0, 27.0, 20.0]);
        shape.push(Triangle { a: Point3::new(far, far, far), ..shape[0] });
        let model = ImportModel::from_mesh("steel", Mesh::from_facets(shape));
        let cmd = ImportFixture::new(&j.world, model, j.setup).expect("a plain fixture");
        let name = cmd.name().to_owned();
        j.h.execute(&j.world, cmd);
        // The far facet goes through the beds of the two vises, and the bed rule holds each (#10164).
        let holds = j.holds();
        let by_the_box = holds.iter().filter(|f| f.fixture == j.empty && f.what.contains(words) && f.what.contains(&format!("fixture '{name}'"))).count();
        assert_eq!((holds.len(), by_the_box), (2, 1), "a point at {far}: {holds:?}");
        assert!(j.hole(AWAY.0, AWAY.1).expect_err("no program").contains(words), "a point at {far}");
    }
}

/// A turned soft jaw at the corner of an imported vise can stand each place in front of the one
/// where it is drawn, up to the other end of that vise. A plain fixture 8 mm in front of it is
/// there; behind the soft jaw it is clear.
#[test]
fn a_soft_jaw_at_an_imported_vise_is_read_up_to_the_other_end_of_it() {
    for (x, y, imported, held) in [(217.0, 10.0, false, true), (180.0, 60.0, false, false), (217.0, 10.0, true, true), (180.0, 60.0, true, false)] {
        let mut j = two_vises(false);
        stop(&mut j, 1.0, 11.0, 0.0);
        let vise = j.empty.clone();
        j.import_over(&vise, solid([-62.5, -100.0, -30.0], [62.5, 13.0, 30.0]));
        let jaw = j.insert(&soft(40.0), spot(211.0, 25.0, 0.0, 45.0));
        if imported {
            j.import_over(&jaw, solid([-20.0, 0.5, 0.0], [20.0, 20.0, 20.0]));
        }
        let other = j.plain([x, y, 0.0], [x + 9.0, y + 9.0, 20.0]);
        let case = format!("a plain fixture at X{x} Y{y}, the soft jaw imported {imported}");
        if held {
            j.still_held(&[&format!("the soft jaw '{jaw}' stands "), &format!("mm in the box round the fixture '{other}'")], &case);
        } else {
            j.posts(AWAY, &case);
        }
    }
}
