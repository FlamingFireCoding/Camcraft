//! #8281, the review of `a5ca811feb`: the #317 rule. A turn, a link or a
//! deleted setup changes which stock a setup reads, and an anchor counts on
//! the setup as the command leaves it. An origin that had gone with a block
//! that its setup then stops reading goes to the same point of the block
//! that the carried stock is cut from.
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::setup_rehold (Rehold), app::wcs_stock_anchor
//! (counts), app::commands::wcs_follow_stock (WcsFollow::onto_carried),
//! app::commands::setup_align, setup_relative, setup_stock, setup_delete
//! (the origins they carry), app::wcs_origin_watch (moved, stayed).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AlignPartToSetup, CreateSetup, DeleteSetup, History, ImportModel, SetSetupRelative, SetSetupStockSource, SetStock,
    SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::setup_rehold::Rehold;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::wcs_origin_watch::OriginWatch;
use camcraft_app::world::new_world;
use camcraft_app::{model, setup, wcs_stock_anchor};
use flecs_ecs::prelude::World;

/// A 100 x 60 x 20 part in a block of its size; A and its copy B, both
/// anchored on min/min/max of their own block.
fn world() -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(100.0, 60.0, 20.0))));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, at).expect("stock"));
    h.execute(&w, CreateSetup::new(&w, Some("A"), None).expect("A"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    h.execute(&w, CreateSetup::new(&w, Some("B"), Some("A")).expect("B"));
    (w, h)
}

fn origin(w: &World, name: &str) -> [f64; 3] {
    let p = model::transform_of(w, &setup::wcs_entity(w, Some(name)).expect("WCS")).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn corner(w: &World, name: &str) -> [f64; 3] {
    wcs_stock_anchor::point(&model::stock_world_aabb_for(w, Some(name)).expect("a box"), [0, 0, 2])
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

fn turn(w: &World, h: &mut History, name: &str, deg: [f64; 3]) {
    h.execute(w, AlignPartToSetup::angles(w, name, deg).expect("a turn"));
}

#[test]
fn a_turn_that_makes_a_setup_take_the_carried_stock_leaves_its_origin() {
    let (w, mut h) = world();
    let before = origin(&w, "B");
    let watch = OriginWatch::take(&w);
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious), "another hold");
    assert!(!near(corner(&w, "B"), before), "B's own block moved: {:?}", corner(&w, "B"));
    assert!(near(origin(&w, "B"), before), "but B does not read it: {:?}", origin(&w, "B"));
    assert_eq!(watch.notes(&w), Vec::<String>::new(), "no origin went off a point that counts");
}

#[test]
fn a_turn_of_a_setup_with_its_own_stock_picked_carries_its_origin() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let before = origin(&w, "B");
    turn(&w, &mut h, "B", [0.0, 90.0, 0.0]);
    assert!(!near(origin(&w, "B"), before) && near(origin(&w, "B"), corner(&w, "B")), "{:?} {:?}", origin(&w, "B"), corner(&w, "B"));
}

/// The turn back into A's hold gives B its own block again: the origin
/// anchored there while it did not count goes with that block.
#[test]
fn a_turn_back_onto_the_own_stock_carries_the_origin() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    assert!(h.undo(&w) && h.undo(&w), "back to the rule");
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious));
    // The origin on the turned block's corner, anchored, unread.
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    let [x, y, z] = corner(&w, "B");
    model::set_transform(&w, &e, Location { pos: Point3::new(x, y, z), ..Location::default() });
    turn(&w, &mut h, "B", [0.0; 3]);
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::Own));
    assert!(near(origin(&w, "B"), corner(&w, "B")), "{:?} {:?}", origin(&w, "B"), corner(&w, "B"));
}

/// A link lands with its turn: B stands in A's hold after it, but a
/// linked setup takes what the one before it leaves.
#[test]
fn a_link_that_turns_the_part_leaves_the_origin_of_the_linked_setup() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    let [x, y, z] = corner(&w, "B");
    model::set_transform(&w, &e, Location { pos: Point3::new(x, y, z), ..Location::default() });
    let before = origin(&w, "B");
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious), "linked");
    assert!(!near(corner(&w, "B"), before), "B's block turned back");
    assert!(near(origin(&w, "B"), before), "and B does not read it: {:?}", origin(&w, "B"));
}

/// B's own block grown to 30 mm: its origin goes to that corner.
fn grown() -> (World, History) {
    let (w, mut h) = world();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, at).expect("grow B"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 30.0]), "{:?}", origin(&w, "B"));
    (w, h)
}

/// B is carried now; its origin is on the top corner of A's block as B
/// holds it, the watch names it, and one undo puts it back at Z30.
fn on_a_s_block(w: &World, h: &mut History, watch: &OriginWatch, how: &str) {
    assert_eq!(setup_stock::effective(w, "B"), Some(StockSource::FromPrevious), "{how}");
    let (_, block, _) = setup_stock::carried_origin_stock(w, Some("B")).expect("A's block in B's frame");
    assert!(near(origin(w, "B"), wcs_stock_anchor::point(&block, [0, 0, 2])), "{how}: {:?} on {block:?}", origin(w, "B"));
    assert!(watch.moved_words(w).len() == 1 && watch.notes(w)[0].contains("moved with the stock from X0.000 Y0.000 Z30.000"), "{how}: {:?}", watch.notes(w));
    assert!(h.undo(w) && near(origin(w, "B"), [0.0, 0.0, 30.0]), "{how}: undo: {:?}", origin(w, "B"));
}

/// Each command that makes B take the carried stock, after B's origin
/// went with its own block: a turn of B, a turn of A, a link alone and a
/// link that turns.
#[test]
fn a_turn_or_a_link_brings_a_drifted_origin_onto_the_carried_block() {
    let quarter = [90.0, 0.0, 0.0];
    for how in ["turn B", "link", "link and turn"] {
        let (w, mut h) = grown();
        let watch = OriginWatch::take(&w);
        match how {
            "turn B" => turn(&w, &mut h, "B", quarter),
            "link" => h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link")),
            _ => h.execute(&w, SetSetupRelative::link(&w, "B", "A", quarter).expect("link")),
        }
        on_a_s_block(&w, &mut h, &watch, how);
    }
    // A turned under B: the material stands in B as it did.
    let (w, mut h) = grown();
    turn(&w, &mut h, "A", quarter);
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    assert!(h.undo(&w) && near(origin(&w, "B"), [0.0, 0.0, 30.0]), "undo");
}

/// The setup between goes: B stood in its hold on its own stock, and now
/// takes what A leaves.
#[test]
fn a_deleted_setup_between_brings_a_drifted_origin_onto_the_carried_block() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, CreateSetup::new(&w, Some("C"), Some("B")).expect("C"));
    assert_eq!(setup_stock::effective(&w, "C"), Some(StockSource::Own), "B's hold");
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("C"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 90.0, dy: 40.0, dz: 100.0 }, at).expect("another block"));
    let own = origin(&w, "C");
    h.execute(&w, DeleteSetup::new(&w, "B").expect("delete B"));
    assert_eq!(setup_stock::effective(&w, "C"), Some(StockSource::FromPrevious));
    let (_, block, _) = setup_stock::carried_origin_stock(&w, Some("C")).expect("A's block");
    assert!(near(origin(&w, "C"), wcs_stock_anchor::point(&block, [0, 0, 2])), "{:?} on {block:?}", origin(&w, "C"));
    assert!(!near(origin(&w, "C"), own) && h.undo(&w) && near(origin(&w, "C"), own), "undo: {:?}", origin(&w, "C"));
}

/// Three setups: B takes what A leaves, and C takes what B leaves. C's
/// drifted origin goes onto A's block, the one the material is cut from,
/// not onto the block that B does not read either.
#[test]
fn a_chain_of_carried_setups_stands_on_the_first_block() {
    let (w, mut h) = world();
    h.execute(&w, CreateSetup::new(&w, Some("C"), Some("A")).expect("C"));
    let grow = |w: &World, h: &mut History, name: &str, dz: f64| {
        if setup::active(w).as_deref() != Some(name) {
            h.execute(w, ActivateSetup::new(w, Some(name)).expect("activate"));
        }
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 60.0, dz }, at).expect("grow"));
    };
    grow(&w, &mut h, "C", 30.0);
    grow(&w, &mut h, "B", 40.0);
    for name in ["B", "C"] {
        h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::FromPrevious).expect("carried"));
        assert!(near(origin(&w, name), [0.0, 0.0, 20.0]), "{name}: {:?}", origin(&w, name));
    }
}

/// An origin that a raw write moved off its anchored point is the user's:
/// taking the carried stock leaves it.
#[test]
fn an_origin_off_its_point_stays_when_the_stock_source_changes() {
    let (w, mut h) = grown();
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    model::set_transform(&w, &e, Location { pos: Point3::new(3.0, 4.0, 5.0), ..Location::default() });
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    assert!(near(origin(&w, "B"), [3.0, 4.0, 5.0]), "{:?}", origin(&w, "B"));
}

/// Two setups on one WCS: it follows a block only when both read it.
#[test]
fn a_shared_wcs_follows_only_a_block_that_each_setup_reads() {
    let (w, mut h) = world();
    let wcs = setup::wcs_entity_name(&w, Some("A"));
    let anchor = wcs_stock_anchor::of_setup(&w, Some("A")).expect("anchored");
    assert!(wcs_stock_anchor::counts(&w, &wcs, &anchor, &Rehold::default()), "A alone reads its block");
    let e = model::find_by_name(&w, "B").expect("B");
    let mut def = setup::def_of(&w, "B").expect("a setup");
    def.wcs = wcs.clone();
    e.entity_view(&w).set(def);
    let before = origin(&w, "A");
    assert!(!wcs_stock_anchor::counts(&w, &wcs, &anchor, &Rehold::default()), "B reads another block");
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("grow"));
    assert!(near(origin(&w, "A"), before), "{:?}", origin(&w, "A"));
    assert!(!wcs_stock_anchor::counts(&w, "nobody/WCS", &anchor, &Rehold::default()), "no setup places it");
}

/// With no hold to write, `Rehold` reads what `setup_stock::effective`
/// reads: the first setup, the same hold, a turn, a pick and a link.
#[test]
fn no_planned_hold_reads_the_stock_source_as_it_stands() {
    let (w, mut h) = world();
    let same = |w: &World, want: Option<StockSource>| {
        assert_eq!(Rehold::default().source(w, "A"), None, "the first setup");
        assert_eq!(setup_stock::effective(w, "B"), want);
        assert_eq!(Rehold::default().source(w, "B"), want);
    };
    same(&w, Some(StockSource::Own));
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    same(&w, Some(StockSource::FromPrevious));
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    same(&w, Some(StockSource::Own));
    assert!(h.undo(&w) && h.undo(&w));
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
    same(&w, Some(StockSource::FromPrevious));
}
