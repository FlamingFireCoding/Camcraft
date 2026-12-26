//! #7882: which tab count an emptied position list brings back, and the exit
//! point beside stated positions, in the whole window. The count is the one that
//! this draft showed before its first position, else one that the document had
//! for this very operation: never the count of a dropped draft or of a deleted
//! operation with the same name.
//! Provenance: our own tests over our own page; no vendor material.

use camcraft_app::path_picks::PathPick;

use super::*;

type Window = Harness<'static, ShellUi>;

const COPY: &str = "Contour1 Copy";

fn run(h: &mut Window, c: CommandKind) {
    h.state_mut().state.pending.push_back(c);
    h.state_mut().state.drain_actions();
    h.run_steps(2);
}

fn set(h: &mut Window, f: impl FnOnce(&mut u32, &mut camcraft_app::path_picks::PathPicks)) {
    if let OpParams::Contour { picks, tab_count, .. } = &mut h.state_mut().state.op_ui.params {
        f(tab_count, picks);
    }
    h.run_steps(2);
}

/// Contour1 as it is stored, with two stated positions.
fn two_stated(h: &Window) -> camcraft_app::schema::Operation {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("Contour1");
    let mut op = model::operation_of(&st.world, &e).expect("an operation");
    if let OpParams::Contour { picks, tab_count, .. } = &mut op.params {
        picks.tabs = vec![PathPick::xy(Point2::new(60.0, 18.0)), PathPick::xy(Point2::new(18.0, 0.0))];
        *tab_count = 2;
    }
    op
}

/// Paste the two-position contour as [`COPY`] and open its Passes group: the
/// page never showed it without positions.
fn paste_copy(h: &mut Window) {
    let operation = two_stated(h);
    run(h, CommandKind::PasteOperation { name: COPY.into(), operation, needs_review: Vec::new() });
    show(h, COPY);
    assert_eq!(draft(h).0, 2, "{}", *h.state().state.status);
}

fn show(h: &mut Window, name: &str) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(name.into()));
    h.run_steps(3);
}

fn show_section(h: &mut Window, sec: usize) {
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(st.op_ui.params.kind(), sec);
    st.op_tab = sec;
    h.run_steps(2);
}

fn stated_count(h: &Window, name: &str) -> (u32, usize) {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, name).expect("the operation");
    let (n, at) = stated(&model::operation_of(&st.world, &e).expect("an operation").params);
    (n, at.len())
}

/// The count is not known: Clear keeps the number of positions.
fn clear_keeps_two(h: &mut Window) {
    press(h, "Clear tab positions");
    assert_eq!(draft(h), (2, vec![]), "{}", *h.state().state.status);
    assert!(h.state().state.status.contains("the Tab count is 2, spaced evenly"), "{}", *h.state().state.status);
}

#[test]
fn a_count_typed_in_a_dropped_draft_is_not_brought_back() {
    let mut h = open_passes();
    paste_copy(&mut h);
    clear_keeps_two(&mut h);
    set(&mut h, |n, _| *n = 0);
    h.state_mut().state.close_property_editor();
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    show(&mut h, COPY);
    assert_eq!(draft(&h).1.len(), 2, "the draft was dropped");
    clear_keeps_two(&mut h);
    // The same with a position added over the typed 0 before the Close.
    set(&mut h, |n, _| *n = 0);
    press(&mut h, "Add tab position");
    h.state_mut().state.close_property_editor();
    h.state_mut().state.drain_actions();
    h.run_steps(2);
    show(&mut h, COPY);
    clear_keeps_two(&mut h);
}

#[test]
fn a_count_typed_in_this_draft_comes_back_by_clear_and_by_the_last_remove() {
    for (applied, typed) in [(0, 4), (4, 6), (4, 0)] {
        for button in ["Clear tab positions", "Remove tab position 1"] {
            let mut h = open_passes();
            set(&mut h, |n, _| *n = applied);
            commit(&mut h, "Apply");
            set(&mut h, |n, _| *n = typed);
            press(&mut h, "Add tab position");
            press(&mut h, button);
            assert_eq!(draft(&h), (typed, vec![]), "{applied} applied, {typed} typed, {button}");
            assert!(h.state().state.status.contains(&format!("the Tab count is back to {typed}, ")), "{}", *h.state().state.status);
        }
    }
}

#[test]
fn a_new_operation_with_the_name_of_a_deleted_one_has_no_count_yet() {
    let mut h = open_passes();
    paste_copy(&mut h);
    press(&mut h, "Clear tab positions");
    set(&mut h, |n, _| *n = 0);
    commit(&mut h, "Apply");
    assert_eq!(stated_count(&h, COPY), (0, 0));
    run(&mut h, CommandKind::DeleteOperation(COPY.into()));
    paste_copy(&mut h);
    clear_keeps_two(&mut h);
}

#[test]
fn applied_positions_bring_back_the_last_applied_count() {
    let mut h = open_passes();
    set(&mut h, |n, _| *n = 4);
    commit(&mut h, "Apply");
    set(&mut h, |n, _| *n = 6);
    press(&mut h, "Add tab position");
    commit(&mut h, "Apply");
    press(&mut h, "Clear tab positions");
    assert_eq!(draft(&h), (4, vec![]), "the draft that showed 6 is gone, and the document never had 6");
    // An applied 0, then Undo back to the positions: 0 is the last count
    // that the document had without a position, not the 4 before them.
    press(&mut h, "Add tab position");
    commit(&mut h, "Apply");
    set(&mut h, |n, picks| (*n, picks.tabs) = (0, Vec::new()));
    commit(&mut h, "Apply");
    run(&mut h, CommandKind::Undo);
    assert_eq!(draft(&h).0, 1);
    press(&mut h, "Remove tab position 1");
    assert_eq!(draft(&h), (0, vec![]));
    assert!(h.state().state.status.contains("the Tab count is back to 0, no tab holds the part"), "{}", *h.state().state.status);
}

#[test]
fn an_exit_point_is_refused_beside_stated_tabs_by_click_and_named_when_typed() {
    let mut h = open_passes();
    let (px, _) = visible_side_wall(h.state());
    let why = "an exit point is not taken with tabs yet";
    press(&mut h, "Add tab position");
    show_section(&mut h, SEC_LEADS);
    press(&mut h, "Pick exit");
    click_viewport(&mut h, px);
    assert_eq!(points_of(&h.state().state.op_ui.params).1, None, "the click is refused");
    assert!(h.state().state.status.contains(why), "{}", *h.state().state.status);

    *h.state_mut().state.status = String::new();
    set(&mut h, |_, picks| {
        picks.tabs[0].xy = Point2::new(60.0, 18.0);
        picks.exit = vec![PathPick::xy(Point2::new(18.0, 0.0))];
    });
    assert!(h.query_by_label_contains(why).is_some(), "the lead page names a typed one");
    assert!(h.query_by_label_contains("a start point is not taken").is_none(), "and only that one");
    show_section(&mut h, SEC_PASSES);
    assert!(h.query_by_label_contains(why).is_some(), "and so does the Passes group");
    press(&mut h, "Add tab position");
    assert_eq!(draft(&h).1.len(), 1, "no position is added beside it");
    assert!(h.state().state.status.contains(why), "{}", *h.state().state.status);

    // The page says what the kernel does.
    commit(&mut h, "Apply");
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("Contour1");
    let op = model::operation_of(&st.world, &e).expect("an operation");
    let refused = camcraft_app::operation::generate(&st.world, &op, "Contour1").expect_err("the kernel refuses it");
    assert!(format!("{refused:?}").contains("a picked exit is not taken with tabs yet"), "{refused:?}");
}

#[test]
fn a_cleared_list_beside_an_exit_point_says_that_the_count_must_be_0() {
    let mut h = open_passes();
    set(&mut h, |n, _| *n = 4);
    commit(&mut h, "Apply");
    press(&mut h, "Add tab position");
    set(&mut h, |_, picks| picks.exit = vec![PathPick::xy(Point2::new(18.0, 0.0))]);
    press(&mut h, "Clear tab positions");
    assert_eq!(draft(&h), (4, vec![]));
    let said = "back to 4, but an exit point takes no tabs: set it to 0, or clear the exit point";
    assert!(h.state().state.status.contains(said), "{}", *h.state().state.status);
}
