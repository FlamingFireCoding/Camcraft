//! #7665: the WCS page's Z level follows the compass cell that placed the
//! origin. A cell (a page button or a viewport marker) places the WCS at
//! one of the nine box points of the chosen Z level; the page remembers
//! that cell. When the user then changes the Z level, the same cell is
//! placed again at the new level (one more undoable `SetWcs`), so the
//! origin, the triad and the readouts follow the level the page shows.
//! When the origin was placed some other way (typed, turned, picked), it
//! stays where it is and the page says that a cell click applies the level.
//! Provenance: our own page behaviour over our own commands; no vendor
//! material.

use camcraft_app::{model, setup};

use crate::interact;
use crate::state::{CommandKind, State};

/// How far apart, in mm, the placed origin and the cell's point can be and
/// still count as "the cell placed it" (the command stores the point as is).
const SAME_MM: f64 = 1e-6;

/// The compass cell that placed the WCS last. Display memory only, never a
/// document field: the world stores the origin, and [`live_cell`] checks
/// the world before the memory is used.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CellPlace {
    /// Row-major cell index, as `interact::anchor_points` numbers it.
    cell: usize,
    /// The anchor source the cell was on (0 stock box, 1 model bounds).
    source: usize,
    /// The setup whose WCS the cell placed.
    setup: Option<String>,
    /// The point the cell placed the origin at.
    pos: [f64; 3],
}

/// Places the WCS at cell `k`, point `pos`, with the drafted angles, as
/// one `SetWcs`, and remembers the cell.
pub(crate) fn place_cell(state: &mut State, k: usize, pos: [f64; 3]) {
    let w = &mut state.wcs_ui;
    w.anchor_xy = k;
    [w.x, w.y, w.z] = pos;
    w.cell_place = Some(CellPlace { cell: k, source: w.anchor_source.min(1), setup: setup::active(&state.world), pos });
    let (roll_deg, pitch_deg, yaw_deg) = (w.roll_deg, w.pitch_deg, w.yaw_deg);
    // #8281: a cell on the stock box anchors the origin there, so a later
    // stock change moves it with the box; on the model bounds it is fixed.
    let on_stock = interact::anchor_reference(state).is_some_and(|(_, what)| what == interact::STOCK_BOX);
    state.pending.push_back(if on_stock {
        CommandKind::SetWcsStockCell { cell: [k % 3, 2 - (k / 3).min(2), state.wcs_ui.anchor_z.min(2)], roll_deg, pitch_deg, yaw_deg }
    } else {
        CommandKind::SetWcs { pos, roll_deg, pitch_deg, yaw_deg }
    });
}

/// The remembered cell, if its placement is still the active setup's WCS
/// origin and the page still anchors on the same source.
pub(crate) fn live_cell(state: &State) -> Option<usize> {
    let rec = state.wcs_ui.cell_place.as_ref()?;
    let active = setup::active(&state.world);
    if rec.source != state.wcs_ui.anchor_source.min(1) || rec.setup != active {
        return None;
    }
    // #8281: a cell on the stock box is stored with the origin, which then
    // follows the stock: the stored point, not the remembered one, says it.
    if let Some(a) = camcraft_app::wcs_stock_anchor::of_setup(&state.world, active.as_deref()) {
        let k = usize::from(a.cell[0]) + 3 * (2 - usize::from(a.cell[1]).min(2));
        return (rec.source == 0 && k == rec.cell).then_some(k);
    }
    let loc = setup::wcs_entity(&state.world, active.as_deref()).and_then(|e| model::transform_of(&state.world, &e))?;
    let at = [loc.pos.x, loc.pos.y, loc.pos.z];
    at.iter().zip(rec.pos).all(|(a, b)| (a - b).abs() <= SAME_MM).then_some(rec.cell)
}

/// Call after the Z level changed: places the live cell again at the new
/// level. `false` when no live cell placed the origin, which then stays.
pub(crate) fn follow_z(state: &mut State) -> bool {
    let Some(k) = live_cell(state) else { return false };
    let Some((pos, _)) = interact::anchor_points(state).get(k).copied() else { return false };
    place_cell(state, k, pos);
    true
}

/// The note the page shows under the Z level, or `None` when the level
/// shown is the one in use. `changed` says the level changed this frame.
pub(crate) fn z_level_note(state: &mut State, changed: bool) -> Option<&'static str> {
    let linked = (changed && follow_z(state)) || live_cell(state).is_some();
    (state.wcs_ui.placed && !linked).then_some("The origin was not placed from a cell: click a cell to place it at this Z level.")
}
