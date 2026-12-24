//! The feed height of an entry (#8782): the caller's proof of the column
//! under each entry, and the height down to which the converter may go in
//! rapid. Without the proof, or where it does not hold, the descent is fed
//! from the clearance height as before.
//! Provenance: our own design (`docs/decisions/8782-proved-feed-height.md`);
//! the rapid-to-feed-height-then-feed descent of general machining practice.

use super::{EmitRefusal, pen::EMIT_TOL};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// Refusal reason: a feed gap that is not a positive finite number.
pub const BAD_FEED_GAP: &str = "the feed height needs a positive finite gap above the proved floor of the column";

/// The proof of the columns under the entries, given by the caller.
///
/// `floor_at(xy)` is the lowest setup Z that the tool tip may reach on the
/// straight way down over `xy` with no part of the tool (cutter, shank,
/// holder) touching anything: the stock that is left after the earlier
/// operations, the jaws and the clamps. `None` means "not proved" for that
/// column. The rapid ends `gap` above that floor, and never under the
/// first point of the entry; the rest of the way down is fed.
pub struct FreeColumns<'a> {
    floor_at: &'a dyn Fn(Point2) -> Option<f64>,
    gap: f64,
}

impl<'a> FreeColumns<'a> {
    pub fn new(floor_at: &'a dyn Fn(Point2) -> Option<f64>, gap: f64) -> Result<Self, EmitRefusal> {
        if !(gap.is_finite() && gap > 0.0) {
            return Err(EmitRefusal::new(BAD_FEED_GAP));
        }
        Ok(Self { floor_at, gap })
    }

    #[must_use]
    pub fn gap(&self) -> f64 {
        self.gap
    }

    /// The Z where a rapid down from `at` toward `first` (straight under
    /// `at`) may end: `gap` above the proved floor under `first`, never
    /// under `first`, and only when it is under `at`. `None` when the
    /// column is not proved or the rapid would not go down.
    pub(super) fn rapid_stop(&self, at: Point3, first: Point3) -> Option<f64> {
        let floor = (self.floor_at)(Point2::new(first.x, first.y))?;
        if !floor.is_finite() {
            return None;
        }
        let z = (floor + self.gap).max(first.z);
        (z.is_finite() && z < at.z - EMIT_TOL).then_some(z)
    }
}
