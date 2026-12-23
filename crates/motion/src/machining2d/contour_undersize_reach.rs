//! #8172: what an undersize wall on PICKED rings says about the rest of
//! the part. The depth ladder reads one wall clearance, `r + leave`, for
//! every wall a ring meets: the picked one and any other wall of the part
//! within the tool's reach. So a negative stock to leave also cuts those
//! other walls, by up to the undersize, and a ring the part stops at 0 mm
//! can go deeper. That is said, never silent: the ladder of the same rings
//! at 0 mm is read beside it, and a deeper floor is named in the notes.
//! At 0 or more nothing is read and nothing is said.

use std::ops::Range;

use crate::geo2d::Region;
use crate::geometry::Triangle;

use super::contour::{ContourParams, prepare_band};
use super::contour_depth::{Ladder, ladder_picked};

/// The note for `lad`, the ladder of rings picked on `part` at `p`'s
/// negative stock to leave, when it goes deeper than the same pick at 0 mm
/// would: `None` at 0 or more, at the same depth, or when the pick has no
/// rings at 0 mm (a feature only the undersize makes room for is its own).
pub(super) fn reach_note(region: &Region, p: &ContourParams, part: (&[Triangle], &[Range<usize>]), lad: &Ladder) -> Option<String> {
    if p.stock_to_leave >= 0.0 {
        return None;
    }
    let deepest = |l: &Ladder| l.zs.iter().copied().fold(f64::INFINITY, f64::min);
    let mut at0 = p.clone();
    at0.stock_to_leave = 0.0;
    let band = prepare_band(region, &at0).ok()?;
    let flat = at0.ring_levels().ok()?;
    let lad0 = ladder_picked(&band.plan, part.0, part.1, &flat, at0.top_z, at0.tool_diameter * 0.5, 0.0, &mut Vec::new());
    let (z, z0) = (deepest(lad), deepest(&lad0));
    (z0.is_finite() && z < z0 - 1e-9).then(|| {
        format!(
            "undersize wall: at 0 mm these rings end at Z {z0:.3}, at {:.3} mm they go on to Z {z:.3} - a negative stock to leave \
             cuts every wall of the part within the tool's reach by up to {:.3} mm, picked or not",
            p.stock_to_leave, -p.stock_to_leave
        )
    })
}
