//! #8124: the Face page states the stepover that a picked exit made of the
//! typed one, beside the typed one, for the path that is current only.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::GenerateOperation;
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::OpParams;
use camcraft_app::path_picks::PathPick;

use super::super::dialog_tests::{face, opened, page};
use super::super::op_tabs::{SEC_GEO, SEC_PASSES};
use super::super::test_harness::Harness;
use crate::state::State;

const LINE: &str = "stepover for the exit point: typed 3.000 mm, used 2.800 mm";

/// The default page's Face (60 mm of stock, a 4 mm tool, 20 rows at 3 mm)
/// from the low corner to an exit at `exit_x` on the far edge, generated.
fn generated(exit_x: f64) -> Harness<'static, State> {
    let mut params = face();
    if let OpParams::Face { picks, .. } = &mut params {
        picks.path.start = vec![PathPick::xy(Point2::new(-29.0, -29.0))];
        picks.path.exit = vec![PathPick::xy(Point2::new(exit_x, 29.0))];
    }
    let mut state = opened(params);
    let made = GenerateOperation::new(&state.world, "Op").expect("generates");
    state.history.execute(&state.world, made);
    state.doc_version += 1;
    state.sync_ops_ui();
    state.op_tab = SEC_PASSES;
    let mut h = page(state);
    h.run_steps(3);
    h
}

#[test]
fn the_passes_tab_states_the_typed_and_the_used_stepover() {
    // 20 rows end on the start's side: the exit across takes 21.
    let mut h = generated(29.0);
    assert_eq!(h.query_all_by_label_contains(LINE).count(), 1, "beside the typed stepover");
    assert_eq!(h.query_all_by_label_contains("20 rows end on the other side, 21 rows end on").count(), 1, "with the reason");
    // An edit that is not applied: the number belongs to the old path.
    if let OpParams::Face { stepover, .. } = &mut h.state_mut().op_ui.params {
        *stepover = 2.0;
    }
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains(LINE).count(), 0, "not beside an edited stepover");
}

#[test]
fn an_exit_that_the_typed_stepover_reaches_states_nothing() {
    let h = generated(-29.0);
    assert_eq!(h.query_all_by_label_contains("stepover for the exit point").count(), 0);
}

#[test]
fn a_path_that_is_not_current_states_nothing() {
    let mut h = generated(29.0);
    let stock = camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 50.0, dz: 20.0 };
    let st = h.state_mut();
    let set = camcraft_app::commands::SetStock::new(&st.world, stock, Default::default()).expect("stock");
    st.history.execute(&st.world, set);
    st.doc_version += 1;
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains(LINE).count(), 0, "the stock changed: the path is stale");
}

#[test]
fn the_exit_hint_says_what_an_exit_on_the_other_side_does() {
    let mut state = opened(face());
    state.op_tab = SEC_GEO;
    let mut h = page(state);
    h.run_steps(2);
    h.get_by_label("Choose the exit point").click();
    h.run_steps(3);
    let says = |t: Option<String>| t.is_some_and(|t| t.contains("takes one more row at a smaller stepover"));
    let said = h.query_all_by(|_| true).any(|n| says(n.accesskit_node().description()) || says(n.accesskit_node().label()));
    assert!(said, "the group says it");
}
