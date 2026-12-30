//! How high the earlier cuts of a path leave the stock, for the two capsule
//! reads of a rapid: [`super::rapids_capsule`] (#9318, #9658) in the outline of
//! the stock, [`super::sliced_stock`] (#9590) past it.
//!
//! **The law.** A cut leaves the stock at a point as high as its cutter stands
//! there: the tip of the cut plus [`Cutter::lift_at`] of the distance to its
//! centre line. A flat end leaves its tip plane, a ball or the round corner of
//! a bull nose leaves more toward the rim.
//!
//! **Which way a value must err.** Both reads drop a square of the plan as
//! clear when one cut took all that the rapid could meet in it. That is true
//! when the highest that the cut leaves the stock in the square is not over
//! the lowest that the cutter of the rapid stands in it. So
//!
//! - the height of the cut errs **high**: the highest tip near the square and
//!   the lift at the farthest point of it. Too low a height (the lift at the
//!   middle of the square, or none) drops a square with a peak in it, and the
//!   rapid goes through the peak;
//! - the height of the rapid errs **low**: the lift at the nearest point of the
//!   square ([`Over::min_tip`]);
//! - neither is final. A square that is not dropped is split, so a height that
//!   is too high costs time. In the smallest square of the read past the
//!   outline it refuses the rapid. That is safe, but it can refuse a good one.
//!
//! The lift never falls toward the rim, for a flat end (0), a bull nose (0, then
//! the arc of its corner), a ball (the arc from the axis) and a point. So the
//! lift at the farthest distance holds for each nearer one, and the clamp to
//! the radius is no loss: past it a cut clears nothing.
//!
//! **Beside its own cut.** Near the rim of a ball the lift rises so fast that
//! the two bounds stand far apart in the smallest square too. A rapid back
//! through the slot that its own cutter cut would never be proved. But there
//! no two bounds are necessary: where the centre line of the cut is within `m`
//! of the rapid, each point is at most `m` farther from the cut than from the
//! rapid. When the cut is read `m` or more wider ([`CutRead::wider`]), its
//! profile is thus nowhere over that of the rapid, and the two tips decide.
//!
//! Provenance: our own conservative rest-model geometry (the triangle
//! inequality on the distances to two segments); no vendor material consulted.

use super::laws::dist2_seg;
use super::probe::Cutter;
use super::rest::{Cut, Rest};

use crate::geo2d::Point2;

/// Two distances nearer than this (mm) are one.
const SAME: f64 = 1e-9;
/// Two heights nearer than this (mm) are one: a rapid at the height of its own cut
/// is not under it by the last digit of a square root.
pub(super) const LEVEL: f64 = 1e-6;

/// The cuts of a path and the cutter that made them.
#[derive(Clone, Copy)]
pub(super) struct CutRead<'r> {
    pub(super) cuts: &'r [Cut],
    pub(super) cutter: &'r Cutter,
    /// The radius of the cutter, without slack.
    pub(super) radius: f64,
    /// How much wider (mm) than the cutter a cut is at each height of its
    /// profile, not at its rim alone. The read in the outline asks for the exact
    /// profile: 0. The read past the outline refuses each smallest square that no
    /// one cut covers, so it gives a cut the gouge tolerance that it always gave
    /// the rim (the slack of [`super::rapids_capsule`]). What that hides is
    /// narrower than the tolerance, as at the rim of a flat end.
    pub(super) wider: f64,
}

/// A square of the plan under a rapid: the disc of radius `hd` about `p` holds it.
#[derive(Clone, Copy)]
pub(super) struct Over {
    pub(super) p: Point2,
    pub(super) hd: f64,
    /// The tip height of the rapid.
    pub(super) low: f64,
    /// The lowest that the cutter of the rapid stands over the square.
    pub(super) min_tip: f64,
}

impl<'r> CutRead<'r> {
    /// No point within `hd` of `p` and within `rho` of the centre line of `c` is
    /// left higher than this by the cut.
    fn left(&self, c: &Cut, p: Point2, hd: f64, rho: f64) -> f64 {
        c.z_hi_within(p, hd) + self.cutter.lift_at((rho - self.wider).min(self.radius))
    }

    /// The highest cut that reaches all of the square (`reach2` is the square of
    /// the largest distance from `p`) and leaves nothing in it over `min_tip`.
    ///
    /// It alone decides: the chords ascend in Z, and a part island only shrinks as
    /// Z rises, so where this cut leaves an island each deeper one does too. A 3D
    /// path has a plane of its own for almost each chord, and this reads one of
    /// them for each square.
    pub(super) fn highest(&self, chords: &[usize], at: &Over, reach2: f64) -> Option<&'r Cut> {
        chords.iter().rev().filter_map(|&k| self.cuts.get(k)).find(|c| {
            let d2 = dist2_seg(at.p, c.a, c.b);
            d2 <= reach2 && self.left(c, at.p, at.hd, d2.sqrt() + at.hd) <= at.min_tip + LEVEL
        })
    }

    /// The highest cut whose centre line stays within `margin` of the whole
    /// `piece` of the rapid and that leaves nothing over the rapid there. The
    /// distance to a segment is convex, so the two ends decide. A point within
    /// `d` of the piece is then within `d + margin` of the cut: with `margin = r - d`
    /// the cut clears it. `max_rho` is the largest distance to the cut of a point
    /// that is in the square and in the capsule.
    pub(super) fn along_cut(&self, chords: &[usize], at: &Over, piece: (Point2, Point2), margin: f64, max_rho: f64) -> Option<&'r Cut> {
        if margin <= 0.0 {
            return None;
        }
        chords.iter().rev().filter_map(|&k| self.cuts.get(k)).find(|c| {
            let beside2 = dist2_seg(piece.0, c.a, c.b).max(dist2_seg(piece.1, c.a, c.b));
            if beside2.is_nan() || beside2 > margin * margin {
                return false;
            }
            if beside2.sqrt() <= self.wider + SAME && c.z_hi_within(at.p, at.hd) <= at.low {
                return true; // the module text, "Beside its own cut"
            }
            let rho = (dist2_seg(at.p, c.a, c.b).sqrt() + at.hd).min(max_rho);
            self.left(c, at.p, at.hd, rho) <= at.min_tip + LEVEL
        })
    }

    /// The top of the stock that `chords` leave, `top` before the first one: at the
    /// point `q` for `hd` = 0, else no point within `hd` of it is higher. `reach2`
    /// is the square of the largest distance from `q` at which a cut counts. With a
    /// round end the lowest tip is not always the lowest surface, so each cut whose
    /// tip is under the best one is read.
    pub(super) fn column<'q>(&self, rest: &Rest, chords: impl Iterator<Item = &'q Cut>, (q, hd): (Point2, f64), top: f64, reach2: f64) -> f64 {
        let mut best = top;
        for c in chords {
            if c.z_min() >= best {
                break; // the chords ascend in Z, and no lift is negative
            }
            let d2 = dist2_seg(q, c.a, c.b);
            if d2 > reach2 || d2.is_nan() {
                continue;
            }
            let z = self.left(c, q, hd, d2.sqrt() + hd);
            if z < best && rest.cx().model.is_none_or(|f| !rest.island_holds(f, c.z_at(q), q, c.move_idx)) {
                best = z;
            }
        }
        best
    }
}

#[cfg(test)]
#[path = "cut_read_tests.rs"]
mod tests;
