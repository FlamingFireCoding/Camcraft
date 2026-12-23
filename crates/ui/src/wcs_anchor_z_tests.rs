//! #7665 pinning tests: a compass cell's placement follows a later change
//! of the Z level (one undoable step), and an origin placed any other way
//! stays put while the page says a cell click applies the level. #8281: a
//! cell on the stock box also follows a later change of the stock.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::model;

use crate::interact;
use crate::state::{CommandKind, State};
use crate::wcs_anchor_z::{follow_z, live_cell, place_cell, z_level_note};

const SW: usize = 6;

fn with_stock() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    state.sync_setup_ui();
    state
}

fn origin(state: &State) -> [f64; 3] {
    let e = model::find_by_name(&state.world, "G54").expect("the placed WCS");
    let loc = model::transform_of(&state.world, &e).expect("its location");
    [loc.pos.x, loc.pos.y, loc.pos.z]
}

fn cell(state: &State, k: usize) -> [f64; 3] {
    interact::anchor_points(state)[k].0
}

fn settle(state: &mut State) {
    state.drain_actions();
    state.sync_setup_ui();
}

/// The issue's steps: Middle, click SW, then Top: the origin goes to the
/// top SW corner at once, and one undo takes it back to mid-height.
#[test]
fn a_placed_cell_follows_a_new_z_level_in_one_undo_step() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 1;
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    assert_eq!(origin(&st), mid);
    assert_eq!(live_cell(&st), Some(SW));

    st.wcs_ui.anchor_z = 2;
    let top = cell(&st, SW);
    assert!(top[2] > mid[2], "top is above mid-height: {top:?} {mid:?}");
    assert!(follow_z(&mut st), "the SW cell placed the origin, so it follows");
    settle(&mut st);
    assert_eq!(origin(&st), top, "the origin moved to the top level: {}", st.status);
    assert_eq!([st.wcs_ui.x, st.wcs_ui.y, st.wcs_ui.z], top, "the fields follow");
    assert!(z_level_note(&mut st, false).is_none(), "the level shown is the level in use");

    assert!(st.history.undo(&st.world), "one undo step");
    st.sync_setup_ui();
    assert_eq!(origin(&st), mid, "undo returns to mid-height");
}

/// An origin that no cell placed (typed values) does not move on a level
/// change, and the page says that a cell click applies the level.
#[test]
fn a_typed_origin_stays_and_the_page_says_to_click_a_cell() {
    let mut st = with_stock();
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert_eq!(live_cell(&st), None, "the typed origin is not the cell's");

    st.wcs_ui.anchor_z = 2;
    let note = z_level_note(&mut st, true);
    settle(&mut st);
    assert_eq!(origin(&st), [1.0, 2.0, 3.0], "the typed origin stays");
    assert!(note.is_some_and(|n| n.contains("click a cell")), "{note:?}");
}

/// A cell on the stock box does not follow when the page anchors on the
/// other source, and nothing is noted before any origin is placed.
#[test]
fn another_source_or_no_origin_does_not_follow() {
    let mut st = with_stock();
    assert!(z_level_note(&mut st, true).is_none(), "no origin placed: no note");
    assert!(st.pending.is_empty(), "and nothing queued");
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.wcs_ui.anchor_source = 1;
    st.wcs_ui.anchor_z = 2;
    assert!(!follow_z(&mut st), "a different source is not the cell's");
    settle(&mut st);
    assert_eq!(origin(&st), mid);
}

/// #8281, the issue's steps in the window state: SW at Top on the stock
/// box, then the Stock page grows the box about its centre. The origin
/// goes to the new corner in the same undo step, and the status line says
/// where it went from and to.
#[test]
fn a_cell_on_the_stock_box_follows_a_new_stock_in_one_undo_step() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    assert_eq!(origin(&st), corner);

    st.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 120.0, dy: 30.0, dz: 50.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    settle(&mut st);
    let grown = cell(&st, SW);
    assert!(grown[0] < corner[0] && grown[2] > corner[2], "the box grew: {grown:?} {corner:?}");
    assert_eq!(origin(&st), grown, "the origin is on the new SW top corner");
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
    assert_eq!(live_cell(&st), Some(SW), "the page's cell is still the origin's");

    assert!(st.history.undo(&st.world), "one undo step");
    st.sync_setup_ui();
    assert_eq!(origin(&st), corner, "undo returns stock and origin");
}

fn grow(st: &mut State, shape: camcraft_app::stock::StockShape) {
    st.pending.push_back(CommandKind::SetStock { shape, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
    settle(st);
}

fn bigger() -> camcraft_app::stock::StockShape {
    camcraft_app::stock::StockShape::Box { dx: 120.0, dy: 30.0, dz: 50.0 }
}

/// B1 (probe P7): the page's turn (a plain `SetWcs` at the same point with
/// new angles) keeps the cell's anchor, so the stock change still moves
/// the origin and the status line says so.
#[test]
fn a_turn_on_the_page_keeps_the_follow() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: corner, roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 90.0 });
    settle(&mut st);
    assert_eq!(origin(&st), corner);
    assert_eq!(live_cell(&st), Some(SW), "the turned origin is still on the cell");
    grow(&mut st, bigger());
    assert_eq!(origin(&st), cell(&st, SW), "the origin is on the new SW top corner: {}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

/// S5 (probe P8): the status line names the word the post writes (G57
/// here), not the WCS entity's name.
#[test]
fn the_status_names_the_posted_word() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    let cmd = camcraft_app::commands::SetSetupWorkOffset::for_context(&st.world, None, Some(3)).expect("G57");
    st.history.execute(&st.world, cmd);
    assert_eq!(camcraft_app::setup::wcs_name(&st.world, None), "G57");
    grow(&mut st, bigger());
    assert!(st.status.contains("G57 moved with the stock"), "{}", st.status);
    assert!(!st.status.contains("G54"), "{}", st.status);
}

/// S2: an anchored origin that something moved off its point stays on a
/// stock change, and the status line says so instead of nothing.
#[test]
fn an_origin_off_its_point_stays_and_the_status_says_so() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    let e = model::find_by_name(&st.world, "G54").expect("G54");
    let loc = camcraft_app::schema::Location { pos: camcraft_app::geometry::Point3::new(3.0, 4.0, 5.0), ..Default::default() };
    model::set_transform(&st.world, &e, loc);
    grow(&mut st, bigger());
    assert_eq!(origin(&st), [3.0, 4.0, 5.0], "the moved origin stays");
    assert!(st.status.contains("G54 stayed: moved off its point"), "{}", st.status);
    assert_eq!(live_cell(&st), None, "the page shows no cell for an origin off its point");
}

/// NIT 9: a corner anchor on a new cylinder goes to the corner of its
/// bounds, and the status line says so.
#[test]
fn a_corner_on_a_cylinder_is_named_as_its_bounds() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    grow(&mut st, camcraft_app::stock::StockShape::Cylinder { diameter: 60.0, height: 30.0 });
    assert!(st.status.contains("the corner of the cylinder's bounds"), "{}", st.status);
}

/// NIT 8 (mutation O6): a cell placed on the model bounds is not live
/// when a stock anchor placed the origin elsewhere since.
#[test]
fn a_model_bounds_cell_is_not_live_on_a_stock_anchor() {
    let mut st = with_stock();
    let part = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(-10.0, -10.0, 2.0),
        camcraft_app::geometry::Point3::new(10.0, 10.0, 8.0),
    );
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Part", part));
    st.wcs_ui.anchor_source = 1;
    settle(&mut st);
    let on_part = cell(&st, SW);
    place_cell(&mut st, SW, on_part);
    settle(&mut st);
    assert_eq!(origin(&st), on_part);
    assert_eq!(live_cell(&st), Some(SW), "the model-bounds cell placed it");
    let cmd = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, None, [0, 0, 2], camcraft_app::geometry::IDENTITY_Q)
        .expect("on the stock corner");
    st.history.execute(&st.world, cmd);
    settle(&mut st);
    assert_ne!(origin(&st), on_part);
    assert_eq!(live_cell(&st), None, "the origin is on the stock, not on the model-bounds cell");
}
