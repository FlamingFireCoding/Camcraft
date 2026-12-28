//! The chip-break hop of the Peck cycle's chain (#9295): the stated
//! retract, or the hop the chain has always shown when none is stated.
//!
//! Provenance: our own law over the chip-break peck of the public RS-274
//! vocabulary (G73) and general machining practice. No vendor material.
//!
//! The law, with the depth `t` a peck has reached, the R plane `r_z`, the
//! bottom and the hop H ([`crate::cl::ChipBreak::hop`]):
//! 1. After each peck but the last the tool rapids up to `min(t + H, r_z)`:
//!    never above the R plane, and above the depth it has just cut (H is
//!    above zero by the door below).
//! 2. A stated H is refused by name when it is not above zero, not finite,
//!    or under the posted resolution, and on a cycle other than Peck or
//!    Auto (a stated number that no chain reads must not ride along).
//! 3. A stated H that is not less than the hole's travel from R to the
//!    bottom is refused at that hole: every hop would end at R, which is
//!    the Deep cycle.
//! 4. A canned hole right before a hole with a stated H on the same axis is
//!    posted as plain moves too ([`crate::cl::plain_holes`]). Plain moves make
//!    no dwell, so with a stated dwell that hole is refused by name: the dwell
//!    is never dropped, and neither is a hole.
//! 5. With a retract stated the path opens with a rapid that ends over its
//!    first hole on R, also when the clearance plane is not over R and the
//!    rapid has no length (the approach law of #697,
//!    [`crate::cl::PathBuilder::approached`]). A post writes where a move ends:
//!    with no such rapid the first block of the operation would be the feed of
//!    the first peck, slantwise out of the place where the tool stands. A first
//!    hole that keeps its canned cycle needs it too: a control that returns to
//!    the initial level (G98) returns to that place, and the next hole's plain
//!    moves would begin there and not on R.

use super::hole::{CycleChoice, CycleParams};
use crate::cl::{plain_holes, ChipBreak, Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::units::Unit;

/// The generator's own door for the stated retract (law 2).
pub(super) fn door(p: &CycleParams, unit: Unit) -> Result<(), GenError> {
    if !p.chip_break.stated() {
        return Ok(());
    }
    if !matches!(p.cycle, CycleChoice::Peck | CycleChoice::Auto) {
        return Err(GenError::Invalid("a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle".into()));
    }
    p.chip_break.refusal_in(unit).map_or(Ok(()), |why| Err(GenError::Invalid(why)))
}

/// Law 3 at one Peck hole (`n` is 1-based), `mouth` where the refusal points.
pub(super) fn fits(cb: &ChipBreak, r_z: f64, bottom: f64, n: usize, mouth: Point3, unit: Unit) -> Result<(), GenError> {
    cb.too_long_in(r_z - bottom, unit).map_or(Ok(()), |why| Err(GenError::invalid_at(format!("hole {n}: {why}"), mouth)))
}

/// Law 1: where the hop after a peck to `t` ends.
pub(super) fn hop_to(cb: &ChipBreak, t: f64, r_z: f64) -> f64 {
    (t + cb.hop()).min(r_z)
}

/// Law 4 over the finished path `t`: nothing is lost by a hole that is posted as plain moves.
pub(super) fn nothing_lost(t: &Toolpath) -> Result<(), GenError> {
    for (i, (c, _)) in t.cycles.iter().zip(plain_holes(&t.cycles)).enumerate().filter(|(_, (_, plain))| *plain) {
        if let Some(what) = c.lost_as_plain() {
            return Err(GenError::invalid_at(
                format!(
                    "hole {n}: it stands on the axis of hole {next}, whose stated chip-break retract is posted as plain moves, \
                     so hole {n} is posted as plain moves too and would lose {what} - set the dwell to 0, clear the chip-break \
                     retract, or drill hole {n} in an operation of its own",
                    n = i + 1,
                    next = i + 2,
                ),
                Point3::new(c.xy.x, c.xy.y, c.entry_z),
            ));
        }
    }
    Ok(())
}

/// Law 5 over the finished path `t`. With no retract stated the path stays as it is: `main`'s paths
/// have the same want of an approach (#9651).
pub(super) fn open_over_the_hole(p: &CycleParams, t: &mut Toolpath) {
    let start = t.moves.first().filter(|m| p.chip_break.stated() && m.kind != MoveKind::Rapid).map(|m| m.from);
    if let Some(start) = start {
        t.moves.insert(0, Move::new(MoveKind::Rapid, start, start, None));
        for c in &mut t.cycles {
            c.first_move += 1;
        }
    }
}
