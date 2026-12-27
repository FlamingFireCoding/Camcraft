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

use super::hole::{CycleChoice, CycleParams};
use crate::cl::ChipBreak;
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
