//! #9295: the Drill page's "Chip-break retract" group - how far the tool backs off at each
//! chip break of the Peck cycle - on the kit group of the layout helpers (a header switch).
//! It is drawn for the Peck cycle and for Auto (whose holes may get the Peck cycle), and while
//! a retract is stated, so that it can be cleared. The value edits the page draft; Apply rides
//! the command history, and the command refuses by name a value that makes no chain.
//!
//! Provenance: our own widget over the model's record (`camcraft_app::cl::ChipBreak`).

use super::*;
use super::super::layout::{consequence, group_tip};
use camcraft_app::cl::{ChipBreak, CHIP_BREAK_DEFAULT_RETRACT};
use camcraft_app::drilling::CycleChoice;

/// The group's title: the one place that names it.
pub(crate) const TITLE: &str = "Chip-break retract";
/// The row of the stated length.
pub(crate) const ROW: &str = "Retract at chip break";

/// The tip of the header switch: what off and on mean.
pub(crate) const SWITCH_TIP: &str = "off: the control's own chip-break cycle, with the back-off that the control sets; on: the hole is posted as plain moves with the hop stated here";

/// What a stated retract does to a hole that Auto drills right before a pecked one on the same
/// axis (the generator refuses it there when it has a dwell). It stands on the page while a dwell
/// is stated, and is the row's hover text while none is. With cycle Peck every hole is pecked.
pub(crate) const AXIS_HINT: &str =
    "a hole on the same axis right before a pecked one is posted as plain moves too, which make no dwell: set its dwell to 0, or drill it in an operation of its own";

/// What the switch writes on: the hop that the path has always shown.
pub(crate) const SEED: f64 = CHIP_BREAK_DEFAULT_RETRACT;

pub(super) fn rows(ui: &mut Ui, u: Unit, cycle: &CycleChoice, dwell: f64, chip: &mut ChipBreak) {
    if !matches!(cycle, CycleChoice::Peck | CycleChoice::Auto) && !chip.stated() {
        return;
    }
    let mut on = chip.stated();
    // The body of a switched group is drawn only while its switch is on, so
    // what "off" means is the switch's own tip.
    group_tip(ui, TITLE, Some(&mut on), SWITCH_TIP, |ui| {
        if let Some(r) = chip.retract.as_mut() {
            prop_row_hint(ui, ROW, "how far each chip-break hop of the Peck cycle goes up", |ui| num(ui, u, r));
            hint(ui, "the hole is posted as plain moves, so every control makes this hop");
            match cycle {
                CycleChoice::Auto if dwell > 0.0 => consequence(ui, AXIS_HINT),
                CycleChoice::Auto => hint(ui, AXIS_HINT),
                _ => {}
            }
        }
    });
    if on != chip.stated() {
        chip.retract = on.then_some(SEED);
    }
}
