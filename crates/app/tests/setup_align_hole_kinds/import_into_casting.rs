//! #10015, #10018: the solid of a fixture that an import brings into a casting asks each
//! operation that cuts the casting, as a move of the fixture to that place does. An import
//! can give the tag with the shape, or bring a jaw that was not there. An operation with
//! typed heights stores no place, and the tool goes into the jaw all the same.
//! Provenance: the steps of the two issues, over the job of `turn_fixture_casting`.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_into_casting::{at, import_over, move_to, wrong_after};
use super::version_places::update;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{DeleteFixture, ImportFixture, MoveModel, SetStockSourceOnly, TagFixture};

/// The job of `casting` with Setup1 turned, and the middle of the casting as it holds it.
/// The casting is away from the axis of the turn, so no two angles put it at one place.
fn turned_casting(angle: f64) -> (World, History, Point3) {
    let (world, mut h) = casting();
    floor(&world, 6.0);
    let away = Location { pos: Point3::new(0.0, 200.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "blank", away).expect("the casting away from the axis"));
    if angle != 0.0 {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, angle]).expect("turn Setup1"));
    }
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let b = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the casting");
    (world, h, Point3::new(f64::midpoint(b.min.x, b.max.x), f64::midpoint(b.min.y, b.max.y), 0.0))
}

/// #10015: a setup turns a body with no tag, and a fixture stands still. So the new shape was
/// read at the turned place only, and the old program posted. The import asks as one that
/// finds the tag there. Setup1 has the casting, or Setup2 takes it from Setup1.
#[test]
fn an_import_over_a_body_with_no_tag_asks_where_the_fixture_stands() {
    let mut bad = Vec::new();
    for (angle, carries) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, false), (a, true)]) {
        for (tagged, asks) in [(false, true), (false, false), (true, true), (true, false)] {
            let (world, mut h, middle) = if carries { carried(angle, 6.0) } else { turned_casting(angle) };
            h.execute(&world, ImportModel::from_mesh("Block", Mesh::from_facets(at(-600.0, -500.0, block(8.0, 8.0, 14.0)))));
            if tagged {
                h.execute(&world, TagFixture::new(&world, "Block", Some("Setup2")).expect("the tag first"));
            }
            reviewed(&world, &mut h);
            // The gouge check of Setup2 can hold the job of a carried casting before.
            let before = program(&world, &mut h);
            assert!(carries || before.is_ok(), "Setup1 at {angle}: {before:?}");
            let (x, y) = if asks { (middle.x, middle.y) } else { (-600.0, -480.0) };
            let step = |w: &World, h: &mut History| import_over(w, h, "Block", at(x, y, block(8.0, 8.0, 14.0)));
            if let Some(why) = wrong_after(&world, &mut h, step, asks, &[VERSION]) {
                bad.push(format!("turned by {angle}, carried={carries}, tag first={tagged}, asks={asks}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The operation of `casting` as another kind, from Z10 down to a typed Z6.
fn typed_heights(world: &World, kind: OpType) {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    if kind == OpType::Slot {
        return floor(world, 6.0);
    }
    let mut from = contour_params();
    let OpParams::Contour { top_z, bottom_z, .. } = &mut from else { panic!("expected Contour") };
    (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(6.0));
    let mut op = model::operation_of(world, &e).expect("params");
    op.params = retype_params(&from, kind as usize);
    e.entity_view(world).set(op);
}

const JAW: &str = "Jaw";

fn jaw(x: f64) -> Vec<Triangle> {
    at(x, 0.0, block(8.0, 8.0, 14.0))
}

fn jaw_of_setup2(world: &World, h: &mut History, x: f64) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(x)));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("the jaw of Setup2"));
}

fn no_jaw(world: &World, h: &mut History) {
    h.execute(world, DeleteFixture::new(world, JAW).expect("delete the jaw"));
}

type Step = fn(&World, &mut History);

/// #10018: the top of the jaw is at Z7, and the side of the casting at X-50. Only the Slot
/// stores a place, so only the Slot asked at a new version. A jaw that is imported for the
/// first time, or again after it was deleted, asked no operation at all.
#[test]
fn each_kind_asks_when_the_solid_of_a_jaw_comes_into_the_casting() {
    let away: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let inside: Step = |w, h| jaw_of_setup2(w, h, -30.0);
    let none: Step = |_, _| ();
    let rows: [(&str, Step, Step, &[&str]); 12] = [
        ("moves in", away, |w, h| move_to(w, h, JAW, 50.0, 0.0), &[LOOSE]),
        ("a new version comes in", away, |w, h| update(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("an import over it comes in", away, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("a new version goes out", inside, |w, h| update(w, h, JAW, jaw(-80.0)), &[VERSION]),
        ("an import over a body with no tag", |w, h| h.execute(w, ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(-80.0)))), |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("the first import", none, inside, &[LOOSE]),
        ("deleted, then imported again", |w, h| { jaw_of_setup2(w, h, -80.0); no_jaw(w, h); }, inside, &[LOOSE]),
        ("a new version beside", away, |w, h| update(w, h, JAW, jaw(-85.0)), &[]),
        ("the same version again, beside", away, |w, h| update(w, h, JAW, jaw(-80.0)), &[]),
        ("the same version again, inside", inside, |w, h| update(w, h, JAW, jaw(-30.0)), &[]),
        ("the same import again, inside", inside, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[]),
        ("the first import, beside", none, away, &[]),
    ];
    let mut bad = Vec::new();
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour] {
        for (what, before, step, by) in rows {
            let (world, mut h) = casting();
            typed_heights(&world, kind);
            before(&world, &mut h);
            reviewed(&world, &mut h);
            program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
            if let Some(why) = wrong_after(&world, &mut h, step, !by.is_empty(), by) {
                bad.push(format!("{kind:?}, {what}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A stock that is made from the jaw itself: the operation cuts the jaw, and reads its new
/// shape at the next generation, as a contour of each other part does (#8811). Its solid is
/// that stock, so nothing comes into it.
#[test]
fn a_new_version_of_the_jaw_that_is_the_stock_asks_no_typed_height() {
    let (world, mut h) = casting();
    typed_heights(&world, OpType::Contour);
    h.execute(&world, TagFixture::new(&world, "blank", Some("Setup2")).expect("the casting is a jaw of Setup2"));
    reviewed(&world, &mut h);
    update(&world, &mut h, "blank", block(102.0, 60.0, 20.0));
    assert!(super::version_places::own_notes(&world, "Slot").is_empty(), "a contour reads the new shape");
}
