//! #9295: the Drill page's "Chip-break retract" group - how far the tool backs off at each
//! chip break of the Peck cycle - on the kit group of the layout helpers (a header switch).
//! It is drawn for the Peck cycle and for Auto (whose holes may get the Peck cycle), and while
//! a retract is stated, so that it can be cleared. The value edits the page draft; Apply rides
//! the command history, and the command refuses by name a value that makes no chain.
//!
//! Provenance: our own widget over the model's record (`camcraft_app::cl::ChipBreak`).

use super::*;
use super::super::layout::group_open;
use camcraft_app::cl::{ChipBreak, CHIP_BREAK_DEFAULT_RETRACT};
use camcraft_app::drilling::CycleChoice;

/// The group's title: the one place that names it.
pub(crate) const TITLE: &str = "Chip-break retract";
/// The row of the stated length.
pub(crate) const ROW: &str = "Retract at chip break";

/// What the switch writes on: the hop that the path has always shown.
pub(crate) const SEED: f64 = CHIP_BREAK_DEFAULT_RETRACT;

pub(super) fn rows(ui: &mut Ui, u: Unit, cycle: &CycleChoice, chip: &mut ChipBreak) {
    if !matches!(cycle, CycleChoice::Peck | CycleChoice::Auto) && !chip.stated() {
        return;
    }
    let mut on = chip.stated();
    group_open(ui, TITLE, Some(&mut on), true, |ui| match chip.retract.as_mut() {
        Some(r) => {
            prop_row_hint(ui, ROW, "how far each chip-break hop of the Peck cycle goes up", |ui| num(ui, u, r));
            hint(ui, "the hole is posted as plain moves, so every control makes this hop");
        }
        None => hint(ui, "off: the control's own chip-break cycle, with the back-off that the control sets"),
    });
    if on != chip.stated() {
        chip.retract = on.then_some(SEED);
    }
}
