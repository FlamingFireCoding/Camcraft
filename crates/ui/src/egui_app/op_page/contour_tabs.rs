//! The Tab positions group of the 2D Contour's Passes group (#7882): the
//! stated positions, each with its X and Y and a remove button, the Pick
//! tabs button of the viewport pick (`crate::contour_tab_pick`), a typed
//! add and a clear. With no position the tabs are evenly spaced by the Tab
//! count and this group says so. Every row edits the page draft; Apply
//! commits it.
//!
//! Provenance: our own UI over general CAM practice (tabs hold a profiled
//! part in its stock); no vendor material or text.

use camcraft_app::operation::OpParams;
use camcraft_app::path_picks::{PathPicks, PickRole};
use egui::Ui;

use crate::contour_tab_pick as pick;
use crate::sheet_tab_pick::{PICK_TABS, STOP_PICKING_TABS};
use crate::state::State;

use super::super::fields::num;
use super::super::layout::{consequence, group, hint, prop_row, small_button};
use super::super::pick_button::pick_button;

/// The group's title, as its tests find it.
pub(crate) const TITLE: &str = "Tab positions";
pub(crate) const ADD: &str = "Add tab position";
pub(crate) const CLEAR: &str = "Clear tab positions";
/// What the group says while no position is stated.
pub(crate) const EVEN: &str = "none stated: the Tab count tabs are spaced evenly round each closed ring";
/// The same with a Tab count of 0: nothing is spaced.
pub(crate) const NONE: &str = "none stated, and the Tab count is 0: no tab holds the part";

/// Under the Start point or the Exit point group: why that point is refused
/// beside the stated positions.
pub(in crate::egui_app) fn beside(ui: &mut Ui, picks: &PathPicks, role: PickRole) {
    if let Some(why) = pick::point_beside(picks, role) {
        consequence(ui, &why);
    }
}

/// Draw the group for a Contour draft; other kinds draw nothing.
pub(super) fn rows(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    if !matches!(state.op_ui.params, OpParams::Contour { .. }) {
        return;
    }
    group(ui, TITLE, None, |ui| {
        let armed = state.op_ui.picks.contour_tabs;
        let help = "click the wall in the viewport where a tab must stand: each click adds one position";
        if pick_button(ui, armed, if armed { STOP_PICKING_TABS } else { PICK_TABS }).on_hover_text(help).clicked() {
            pick::toggle(state);
        }
        let mut remove = None;
        if let OpParams::Contour { picks, .. } = &mut state.op_ui.params {
            for (k, p) in picks.tabs.iter_mut().enumerate() {
                let n = k + 1;
                prop_row(ui, &format!("Tab {n} X"), |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, &format!("Tab {n} Y"), |ui| num(ui, u, &mut p.xy.y));
                if small_button(ui, format!("Remove tab position {n}")).clicked() {
                    remove = Some(k);
                }
            }
        }
        if let Some(k) = remove {
            pick::remove_said(state, k);
        }
        if small_button(ui, ADD).on_hover_text("add a position to type: it starts at the last one, or at X0 Y0").clicked() {
            pick::add_typed(state);
        }
        if state.op_ui.params.path_picks().tabs.is_empty() {
            let none = matches!(state.op_ui.params, OpParams::Contour { tab_count: 0, .. });
            consequence(ui, if none { NONE } else { EVEN });
            return;
        }
        if small_button(ui, CLEAR).on_hover_text("drop every position: the Tab count goes back to the last one applied without a position").clicked() {
            pick::clear_said(state);
            return;
        }
        hint(ui, "one tab is centred on the closed ring nearest each point; every ring cut under the tab top needs one, and a point that cannot hold a tab is refused by name - no tab is moved or dropped");
        if let Some(why) = pick::refusal(&state.op_ui.params).or_else(|| pick::refusal_beside(state)) {
            consequence(ui, &why);
        }
    });
}
