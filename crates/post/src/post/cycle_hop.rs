//! The Z where the tool leaves a canned-cycle hole (#6547): the lift to the
//! hop plane that the chain makes after the cycle's own retract. A post that
//! can state it as a cycle parameter (the second set-up clearance of a
//! Heidenhain drilling cycle) reads it as `HopZ`. Original work over the
//! stream's own records; no external source.

use super::cnc::{CycleRec, Record};
use crate::cl::MoveKind;

/// How close (mm) a move's XY must be to the hole to belong to its chain.
const SAME_XY: f64 = 1e-6;

/// The Z of the first rapid above the cycle's R plane in the hole's own
/// column, or `None` when the chain makes no lift above R.
#[must_use]
pub fn hop_z(c: &CycleRec, after: &[Record]) -> Option<f64> {
    for rec in after {
        let Record::Move(m) = rec else { return None };
        if m.center.is_some() || (m.x - c.x).abs() > SAME_XY || (m.y - c.y).abs() > SAME_XY {
            return None;
        }
        if m.kind == MoveKind::Rapid && m.z.is_finite() && m.z > c.r_z + SAME_XY {
            return Some(m.z);
        }
    }
    None
}
