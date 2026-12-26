//! The viewport pick of the 2D Contour's stated tab positions (#7882).
//! Armed from the Contour page's Passes group, each click on a part or
//! stock face, edge or corner adds one position, the click's model
//! `(x, y)`, to the page draft (`picks.tabs`). The tab count is the number
//! of stated positions, so every edit here keeps the two equal. When
//! the list is empty again, the count that this draft showed before its first
//! position comes back (`OpUi::tabs_before`), else the one that the document
//! last held without a position (`OpGroups::even_tabs`). Apply /
//! Generate commit the draft through `EditOperationParams`, undoable like
//! any parameter edit, as the start and exit points of the same page do.
//!
//! What a position means stays the kernel's law
//! (`machining2d::contour_tab_at`): the operation is refused by name at
//! Generate when a position cannot hold a tab. The pick itself refuses only
//! what is refused whatever the geometry (a start point, an exit point or the
//! finish sequence beside stated tabs, a tilted contour, more than 64 positions, a
//! coordinate out of range), and then changes nothing.
//!
//! Provenance: our own viewport pick over general CAM practice (tabs hold a
//! profiled part in its stock); no vendor material consulted.

use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams};
use camcraft_app::path_picks::{PathPick, PathPicks, PickRole};
use camcraft_app::pick::FeaturePick;
use camcraft_app::units;

use crate::egui_app::op_tabs::SEC_PASSES;
use crate::start_exit_pick::Seg;
use crate::state::{State, UiTarget};

/// Arm the pick; every other viewport collector stands down.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::ContourTabs);
    state.op_ui.picks.contour_tabs = true;
    *state.status = "Picking tab positions: click the wall in the viewport where a tab must stand".into();
}

/// Disarm the pick. Only an armed pick had a highlight to clear (#6366).
pub fn disarm(state: &mut State) {
    if std::mem::take(&mut state.op_ui.picks.contour_tabs) {
        state.clear_pick_highlight();
    }
}

/// The page's button: arm, or stop.
pub fn toggle(state: &mut State) {
    if state.op_ui.picks.contour_tabs {
        disarm(state);
        *state.status = "Stopped picking tab positions".into();
    } else {
        arm(state);
    }
}

/// Is a Contour page open in the pane with its Passes group open?
fn page_shown(state: &State) -> bool {
    matches!(state.op_ui.params, OpParams::Contour { .. })
        && !state.op_ui.name.is_empty()
        && state.panels_open.properties
        && state.properties_shown
        && state.section_shown(SEC_PASSES)
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
}

/// Whether viewport clicks route to the tab position pick now.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.op_ui.picks.contour_tabs && page_shown(state)
}

/// Each draw of an operation page: a pick whose button is not drawn (the
/// group folded, another kind) is stopped, never left armed out of sight.
/// An operation without a stated position has its tab count noted.
pub(crate) fn settle(state: &mut State) {
    note_even(state);
    if !(matches!(state.op_ui.params, OpParams::Contour { .. }) && state.section_shown(SEC_PASSES)) {
        disarm(state);
    }
}

/// Keep the tab count of the shown contour while the document states no
/// position for it, for [`emptied`]: view state of this session, never in
/// the project. The document's count, not the draft's: a draft can be
/// dropped, and "is back to" must name a count that the operation had.
fn note_even(state: &mut State) {
    if !matches!(state.op_ui.params, OpParams::Contour { .. }) {
        return;
    }
    if let Some(e) = model::find_by_name(&state.world, &state.op_ui.name)
        && let Some(op) = model::operation_of(&state.world, &e)
        && let OpParams::Contour { picks, tab_count, .. } = &op.params
        && picks.tabs.is_empty()
    {
        state.op_groups.even_tabs.insert(e, *tab_count);
    }
}

/// The tab count that an emptied list brings back: the one that this draft
/// showed before its first position, else the one that [`note_even`] kept.
fn even_of(state: &State) -> Option<u32> {
    if state.op_ui.tabs_before.is_some() {
        return state.op_ui.tabs_before;
    }
    let e = model::find_by_name(&state.world, &state.op_ui.name)?;
    state.op_groups.even_tabs.get(&e).copied()
}

/// Why the draft's stated positions are refused whatever the geometry, in
/// the kernel's own words where it has them; `None` when the door is open.
#[must_use]
pub fn refusal(params: &OpParams) -> Option<String> {
    let OpParams::Contour { picks, tab_count, tilt, finish, .. } = params else {
        return None;
    };
    if picks.tabs.is_empty() {
        return None;
    }
    if tilt.is_some() {
        return Some("a tab position is not taken on a tilted (3+2) contour yet - clear it or the tilt".into());
    }
    // `generate.rs` refuses it on any tab count over 0.
    if finish.is_some() {
        return Some("the finish sequence takes no tabs - turn 'Finish in this operation' off, or clear the tab positions and set the Tab count to 0".into());
    }
    picks
        .refusal()
        .or_else(|| camcraft_app::machining2d::tab_positions_refusal(*tab_count, picks))
        .or_else(|| point_beside(picks, PickRole::Exit))
}

/// Why the start or the exit point of `picks` is refused beside its stated
/// tab positions; `None` without such a point or without a position.
#[must_use]
pub(crate) fn point_beside(picks: &PathPicks, role: PickRole) -> Option<String> {
    if role == PickRole::Start {
        return camcraft_app::machining2d::tab_positions_refusal(count_of(picks), picks);
    }
    // The kernel's `pick_exit` refuses it on any tab count over 0.
    (!picks.tabs.is_empty() && !picks.exit.is_empty())
        .then(|| "an exit point is not taken with tabs yet - clear the exit point, or clear the tab positions and set the Tab count to 0".into())
}

/// What is refused beside stated positions but is not in the parameters:
/// the kernel takes none with 'Do not touch' items or on a DXF sketch.
#[must_use]
pub(crate) fn refusal_beside(state: &State) -> Option<String> {
    if !state.op_ui.area.do_not_touch.picks.is_empty() {
        return Some("tab positions are not taken beside 'Do not touch' items yet - clear one of the two".into());
    }
    let on_sketch = !operation::sketch_chain_infos(&state.world, &state.op_ui.src()).is_empty();
    on_sketch.then(|| "tab positions are not taken on a DXF sketch source yet - clear them and use the Tab count".into())
}

/// The tab count of a draft with `picks`: the number of its positions.
fn count_of(picks: &PathPicks) -> u32 {
    u32::try_from(picks.tabs.len()).unwrap_or(u32::MAX)
}

/// Add the position `at` to a contour draft; the tab count follows. The
/// answer is the count of evenly spaced tabs that the first position
/// replaced. A refusal changes nothing.
pub fn add(params: &mut OpParams, at: Point2) -> Result<Option<u32>, String> {
    let mut next = params.clone();
    let OpParams::Contour { picks, tab_count, .. } = &mut next else {
        return Err(format!("{}: a tab position is taken by the 2D Contour only", params.kind().info().label));
    };
    let replaced = (picks.tabs.is_empty() && *tab_count > 0).then_some(*tab_count);
    picks.tabs.push(PathPick::xy(at));
    *tab_count = count_of(picks);
    if let Some(why) = refusal(&next) {
        return Err(why);
    }
    *params = next;
    Ok(replaced)
}

/// Remove position `k` (0-based); the tab count follows. Removing the last
/// one brings back `even`, the count without a position; where it is not
/// known the count stays 1, so that the part is still held.
pub fn remove(params: &mut OpParams, k: usize, even: Option<u32>) {
    if let OpParams::Contour { picks, tab_count, .. } = params
        && k < picks.tabs.len()
    {
        picks.tabs.remove(k);
        *tab_count = if picks.tabs.is_empty() { even.unwrap_or(1) } else { count_of(picks) };
    }
}

/// Drop every position and bring back `even`, the count without
/// one; where it is not known the same number is spaced evenly.
pub fn clear(params: &mut OpParams, even: Option<u32>) {
    if let OpParams::Contour { picks, tab_count, .. } = params {
        picks.tabs.clear();
        *tab_count = even.unwrap_or(*tab_count);
    }
}

/// Add `at` to the draft and say it: a click names what it was `on`, the
/// page's typed add has none.
fn add_said(state: &mut State, at: Point2, on: Option<&str>) {
    let label = state.op_ui.params.kind().info().label;
    let before = match &state.op_ui.params {
        OpParams::Contour { picks, tab_count, .. } if picks.tabs.is_empty() => Some(*tab_count),
        _ => state.op_ui.tabs_before,
    };
    let replaced = match add(&mut state.op_ui.params, at) {
        Ok(replaced) => replaced,
        Err(why) => return state.refuse_drop(format!("{label}: {why}")),
    };
    state.op_ui.tabs_before = before;
    let u = state.units();
    let n = state.op_ui.params.path_picks().tabs.len();
    let on = on.map_or_else(String::new, |e| format!(" on '{e}'"));
    let instead = replaced.map_or_else(String::new, |c| format!(", in place of the {c} evenly spaced"));
    *state.status = format!(
        "{label} tab {n}: ({} {u}, {} {u}){on}{instead} - Apply or Generate to commit",
        units::len(at.x, u, 3),
        units::len(at.y, u, 3),
        u = u.as_str(),
    );
}

/// The page's **Add tab position**: one position to type, at the last one,
/// or at X0 Y0.
pub(crate) fn add_typed(state: &mut State) {
    let last = state.op_ui.params.path_picks().tabs.last().map(|p| p.xy);
    add_said(state, last.unwrap_or(Point2::new(0.0, 0.0)), None);
}

/// The page's **Remove tab position**: position `k` (0-based), said.
pub(crate) fn remove_said(state: &mut State, k: usize) {
    let even = even_of(state);
    remove(&mut state.op_ui.params, k, even);
    let left = state.op_ui.params.path_picks().tabs.len();
    if left == 0 {
        return emptied(state, even);
    }
    let label = state.op_ui.params.kind().info().label;
    *state.status = format!("{label}: tab position {} removed, {left} left - Apply or Generate to commit", k + 1);
}

/// The page's **Clear tab positions**, said.
pub(crate) fn clear_said(state: &mut State) {
    let even = even_of(state);
    clear(&mut state.op_ui.params, even);
    emptied(state, even);
}

/// Say the tab count that an emptied list leaves.
fn emptied(state: &mut State, even: Option<u32>) {
    let OpParams::Contour { picks, tab_count, finish, .. } = &state.op_ui.params else {
        return;
    };
    let verb = if even.is_some() { "is back to" } else { "is" };
    let what = match (*tab_count, finish.is_some()) {
        (0, _) => "no tab holds the part",
        (_, true) => "but the finish sequence takes no tabs: set it to 0, or turn 'Finish in this operation' off",
        _ if !picks.exit.is_empty() => "but an exit point takes no tabs: set it to 0, or clear the exit point",
        _ => "spaced evenly",
    };
    let label = state.op_ui.params.kind().info().label;
    *state.status = format!("{label}: no tab position is stated, the Tab count {verb} {tab_count}, {what} - Apply or Generate to commit");
}

/// Consume one viewport hit as a new tab position of the draft, or refuse
/// it by name and change nothing.
pub fn take(state: &mut State, found: &FeaturePick) {
    if !state.op_ui.picks.contour_tabs {
        return;
    }
    let at = match crate::start_exit_pick::model_point(state, found, "tab position") {
        Ok(at) => at,
        Err(why) => return state.refuse_drop(why),
    };
    add_said(state, at, Some(&found.entity));
}

/// The screen-space marks of the draft's tab positions, a diamond each, at
/// the operation's Top while the Passes group shows.
#[must_use]
pub(crate) fn marks(state: &State, aspect: f64) -> Vec<Seg> {
    let mut segs = Vec::new();
    let OpParams::Contour { picks, top_z, tilt: None, .. } = &state.op_ui.params else {
        return segs;
    };
    if picks.tabs.is_empty() || !page_shown(state) {
        return segs;
    }
    let Some(op) = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)) else {
        return segs;
    };
    // A display read (#3161), as the start and exit marks read it.
    let Some(z) = operation::display_heights(|| operation::resolve_height(&state.world, op.setup.as_deref(), Some(&op.src), *top_z)) else {
        return segs;
    };
    let mvp = state.cam.mvp(aspect);
    for p in picks.tabs.iter().map(|k| k.xy).filter(|p| p.x.is_finite() && p.y.is_finite()) {
        crate::vertex_pick::vertex_marker(&mvp, [p.x, p.y, z], aspect, &mut segs);
    }
    segs
}

#[cfg(test)]
#[path = "contour_tab_pick_tests.rs"]
mod tests;
