//! #7882: the tab position pick over the page draft, without a window: the
//! count follows the list, each refusal changes nothing, the marks draw
//! only while the Passes group shows.
//! Provenance: our own tests over our own pick; no vendor material.

use super::*;
use camcraft_app::operation::Tilt;
use camcraft_app::path_picks::TAB_PICKS_MAX;
use camcraft_app::pick::PickTarget;

fn passes() -> State {
    let mut st = State::new();
    crate::egui_app::world::seed(&mut st);
    st.ui_target = UiTarget::Operation("Contour1".into());
    st.sync_ops_ui();
    show(&mut st, SEC_PASSES);
    st.properties_shown = true;
    st
}

fn show(st: &mut State, sec: usize) {
    st.op_tab = sec;
    st.op_groups.show_only(st.op_ui.params.kind(), sec);
}

fn hit(entity: &str, at: [f64; 3]) -> FeaturePick {
    FeaturePick { entity: entity.into(), target: PickTarget::Face { facet: 0, face: 0, sel: None }, at, surface: None }
}

fn tabs(p: &OpParams) -> (u32, Vec<[f64; 2]>) {
    let OpParams::Contour { picks, tab_count, .. } = p else { panic!("a Contour") };
    (*tab_count, picks.tabs.iter().map(|k| [k.xy.x, k.xy.y]).collect())
}

fn set_count(st: &mut State, n: u32) {
    if let OpParams::Contour { tab_count, .. } = &mut st.op_ui.params {
        *tab_count = n;
    }
}

/// Store the count `n` in the document, as Apply does, and draw the page.
fn store_count(st: &mut State, n: u32) {
    set_count(st, n);
    let params = st.op_ui.params.clone();
    st.run(crate::state::CommandKind::EditOperationParams { name: "Contour1".into(), params });
    st.sync_ops_ui();
    settle(st);
}

#[test]
fn each_click_adds_one_position_and_the_count_follows() {
    let mut st = passes();
    set_count(&mut st, 4);
    arm(&mut st);
    assert!(collecting(&st) && crate::op_picks::collecting(&st), "the armed Passes group collects");
    take(&mut st, &hit("Block", [60.0, 18.0, 15.0]));
    assert_eq!(tabs(&st.op_ui.params), (1, vec![[60.0, 18.0]]));
    assert!(st.status.contains("in place of the 4 evenly spaced"), "{}", *st.status);
    take(&mut st, &hit("Block", [18.0, 0.0, 15.0]));
    assert_eq!(tabs(&st.op_ui.params), (2, vec![[60.0, 18.0], [18.0, 0.0]]));
    assert!(st.status.starts_with("2D Contour tab 2") && !st.status.contains("in place of"), "{}", *st.status);
    assert!(collecting(&st), "it stays armed for the next tab");
}

#[test]
fn removing_and_clearing_without_a_known_count_keep_the_part_held() {
    let mut p = passes().op_ui.params;
    for x in [1.0, 2.0, 3.0] {
        add(&mut p, Point2::new(x, 0.0)).expect("taken");
    }
    remove(&mut p, 1, None);
    assert_eq!(tabs(&p), (2, vec![[1.0, 0.0], [3.0, 0.0]]));
    remove(&mut p, 9, None);
    assert_eq!(tabs(&p).0, 2, "no such position: nothing changes");
    let mut cleared = p.clone();
    clear(&mut cleared, None);
    assert_eq!(tabs(&cleared), (2, vec![]), "clear spaces the same number evenly");
    remove(&mut p, 0, None);
    remove(&mut p, 0, None);
    assert_eq!(tabs(&p), (1, vec![]), "an emptied list leaves one evenly spaced tab, never none");
}

#[test]
fn an_emptied_list_brings_the_count_before_it_back_and_says_so() {
    for (count, said) in [(4, "the Tab count is back to 4, spaced evenly"), (0, "the Tab count is back to 0, no tab holds the part")] {
        for by_clear in [false, true] {
            let mut st = passes();
            store_count(&mut st, count);
            add_typed(&mut st);
            assert_eq!(st.status.contains("in place of the 4 evenly spaced"), count == 4, "Add says it as the pick does: {}", *st.status);
            add_typed(&mut st);
            assert_eq!(tabs(&st.op_ui.params).0, 2);
            remove_said(&mut st, 0);
            assert_eq!(tabs(&st.op_ui.params).0, 1);
            assert!(st.status.contains("tab position 1 removed, 1 left"), "{}", *st.status);
            if by_clear { clear_said(&mut st) } else { remove_said(&mut st, 0) }
            assert_eq!(tabs(&st.op_ui.params), (count, vec![]));
            assert!(st.status.contains(said), "{}", *st.status);
        }
    }
}

#[test]
fn a_position_that_the_page_did_not_see_added_leaves_a_count_that_is_named() {
    let mut st = passes();
    for x in [1.0, 2.0] {
        add(&mut st.op_ui.params, Point2::new(x, 0.0)).expect("taken");
    }
    clear_said(&mut st);
    assert_eq!(tabs(&st.op_ui.params), (2, vec![]));
    assert!(st.status.contains("the Tab count is 2, spaced evenly"), "{}", *st.status);
}

#[test]
fn a_drawn_page_knows_the_count_before_positions_from_elsewhere() {
    let mut st = passes();
    store_count(&mut st, 4);
    // As a redo or an MCP edit brings them: not through the page.
    add(&mut st.op_ui.params, Point2::new(1.0, 0.0)).expect("taken");
    settle(&mut st);
    remove_said(&mut st, 0);
    assert_eq!(tabs(&st.op_ui.params), (4, vec![]));
}

#[test]
fn the_finish_sequence_is_named_and_a_count_beside_it_too() {
    let mut st = passes();
    store_count(&mut st, 4);
    add_typed(&mut st);
    if let OpParams::Contour { finish, .. } = &mut st.op_ui.params {
        *finish = Some(camcraft_app::machining2d::ContourFinish::DEFAULT);
    }
    assert!(refusal(&st.op_ui.params).is_some_and(|w| w.contains("the finish sequence takes no tabs")));
    clear_said(&mut st);
    assert!(st.status.contains("back to 4, but the finish sequence takes no tabs: set it to 0"), "{}", *st.status);
}

#[test]
fn an_armed_pick_takes_an_edge_and_a_corner_too() {
    let mut st = passes();
    st.geo_pick = crate::state::GeoPick::Face;
    let faces_only = crate::feature_click::ask(&st, Default::default()).kinds;
    assert!(faces_only.faces && !faces_only.edges && !faces_only.points);
    arm(&mut st);
    let kinds = crate::feature_click::ask(&st, Default::default()).kinds;
    assert!(kinds.faces && kinds.edges && kinds.points, "{kinds:?}");
}

#[test]
fn closing_the_page_stops_the_pick_and_clears_its_highlight() {
    let mut st = passes();
    arm(&mut st);
    st.hover = Some(crate::state::HoverHit { entity: "Block".into(), facet: 0, feature: None });
    st.close_property_editor();
    assert!(!st.op_ui.picks.contour_tabs);
    assert!(st.hover.is_none(), "a stopped pick leaves no highlight");
}

#[test]
fn a_refused_pick_says_why_and_changes_nothing() {
    let refused = |st: &mut State, found: FeaturePick, word: &str| {
        let before = st.op_ui.params.clone();
        arm(st);
        take(st, &found);
        assert!(st.status.contains(word), "{word}: {}", *st.status);
        assert_eq!(st.op_ui.params, before, "{word}: the draft is untouched");
    };
    let wall = || hit("Block", [60.0, 18.0, 15.0]);
    let mut st = passes();
    refused(&mut st, hit("Block", [f64::NAN, 18.0, 15.0]), "no finite position");
    refused(&mut st, hit("Block", [2.0e6, 18.0, 15.0]), "within 1 km");
    if let OpParams::Contour { picks, .. } = &mut st.op_ui.params {
        picks.start = vec![PathPick::xy(Point2::new(60.0, 30.0))];
    }
    refused(&mut st, wall(), "a start point is not taken with stated tab positions");
    let mut st = passes();
    if let OpParams::Contour { tilt, .. } = &mut st.op_ui.params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    refused(&mut st, wall(), "tilted");
    let mut st = passes();
    set_count(&mut st, 0);
    if let OpParams::Contour { finish, .. } = &mut st.op_ui.params {
        *finish = Some(camcraft_app::machining2d::ContourFinish::DEFAULT);
    }
    refused(&mut st, wall(), "the finish sequence takes no tabs");
    let mut st = passes();
    for k in 0..TAB_PICKS_MAX {
        add(&mut st.op_ui.params, Point2::new(k as f64, 0.0)).expect("within the limit");
    }
    refused(&mut st, wall(), "at most 64");
}

#[test]
fn another_kind_takes_no_position() {
    let mut p = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Pocket.ordinal());
    let before = p.clone();
    assert!(add(&mut p, Point2::new(1.0, 2.0)).unwrap_err().contains("2D Contour only"));
    assert_eq!(p, before);
}

#[test]
fn the_pick_stops_when_its_button_is_not_drawn() {
    let mut st = passes();
    arm(&mut st);
    settle(&mut st);
    assert!(st.op_ui.picks.contour_tabs, "the Passes group is open: still armed");
    show(&mut st, crate::egui_app::op_tabs::SEC_LEADS);
    assert!(!collecting(&st), "a folded Passes group collects nothing");
    settle(&mut st);
    assert!(!st.op_ui.picks.contour_tabs, "and the next draw stops the pick");
}

#[test]
fn a_diamond_marks_each_position_while_the_passes_group_shows() {
    let mut st = passes();
    assert!(marks(&st, 1.5).is_empty(), "no position, no mark");
    for x in [18.0, 42.0] {
        add(&mut st.op_ui.params, Point2::new(x, 0.0)).expect("taken");
    }
    assert_eq!(marks(&st, 1.5).len(), 8, "four strokes for each of the two");
    show(&mut st, crate::egui_app::op_tabs::SEC_LEADS);
    assert!(marks(&st, 1.5).is_empty(), "hidden with the group");
}
