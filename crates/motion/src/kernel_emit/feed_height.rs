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
/// Refusal reason: a cutter radius that is not a positive finite number.
pub const BAD_FOOTPRINT: &str = "the feed height needs the positive finite cutter radius that the floor of the column is read over";
/// Refusal reason: a part read under an entry's column above the height the
/// tool comes in at, whether the other parts are read or not.
pub const COLUMN_BLOCKED: &str =
    "a part read under an entry's column stands above the height the tool comes in at: the column is blocked, and the rapid over it would touch";

/// What the caller read over one column, for each part of the tool: the
/// lowest setup Z that the tool TIP may reach on the straight way down with
/// that part touching nothing. Each part is read over its own full disc,
/// the maximum over the disc, never the value at its centre; the shank and
/// the holder are wider and higher, so their obstacle is lowered by their
/// height above the tip.
///
/// For each part: `None` or NaN is "not proved" (a height that could not be
/// read included), `-inf` is "read, and nothing is there", and `+inf` is
/// "no height is free". A caller with no reading for a part must say `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnFloors {
    /// The cutter over the stock that is left after the earlier operations.
    pub stock: Option<f64>,
    /// The cutter over the jaws and the clamps.
    pub fixture: Option<f64>,
    /// The shank over that stock, the jaws and the clamps.
    pub shank: Option<f64>,
    /// The holder over that stock, the jaws and the clamps.
    pub holder: Option<f64>,
}

impl ColumnFloors {
    /// The parts, a NaN as `None`: not proved.
    fn parts(&self) -> [Option<f64>; 4] {
        let Self { stock, fixture, shank, holder } = *self;
        [stock, fixture, shank, holder].map(|part| part.filter(|z| !z.is_nan()))
    }

    /// The floor of the whole tool: the highest of the parts. `None` when
    /// any part is not proved, whatever the other parts say: a part that is
    /// not read never drops out of the maximum. `Some(-inf)` means "each part
    /// is read, and nothing is there"; it does not mean "proved free", and
    /// the converter gives such a column no rapid down.
    #[must_use]
    pub fn floor(&self) -> Option<f64> {
        self.parts().into_iter().try_fold(f64::NEG_INFINITY, |high, part| part.map(|z| high.max(z)))
    }

    /// The highest part that is read (`-inf` when none is): the floor of the
    /// whole tool is there or higher, whatever the unread parts are.
    fn highest_read(&self) -> f64 {
        self.parts().into_iter().flatten().fold(f64::NEG_INFINITY, f64::max)
    }
}

/// The proof of the columns under the entries, given by the caller.
///
/// `floor_at(xy, r)` reads the column over `xy`, one floor for each part of
/// the tool ([`ColumnFloors`]). `r` is the cutter radius given to
/// [`FreeColumns::new`]; it must be the full radius of the tool that the
/// plan was built for: the converter cannot check it (the entry does not
/// keep its tool), and a smaller radius is a wrong proof.
///
/// The proof covers the rapid down of an entry, and nothing else:
/// - The way under the feed height is fed, through the floor when the plan
///   goes under it. Under a stock floor that is cutting; under a floor that
///   a jaw or a clamp sets it is a collision at feed. The converter cannot
///   tell the two apart and does not check it: the caller must check the
///   fed part (the approach, the descent and the cuts) against the fixtures.
/// - It is read under the first point of the entry only. A floor under a
///   later approach point is not read.
///
/// One part above the height the tool comes in at (the clearance height, or
/// the exit height of the level before when that is higher), `+inf`
/// included, says that the column is blocked, also when another part is not
/// proved: that part can only make the floor higher. "Above" is by more than
/// `EMIT_TOL`, for the rounding of a floor that the caller lowered by a
/// height above the tip; a floor inside that margin gives no rapid down. The entry is refused by
/// name ([`COLUMN_BLOCKED`]). Else, when any part is not proved, or no part
/// has anything under it (`-inf`: an empty reading is also what a reader
/// gives outside its model), the column is not proved, and the entry gets
/// the moves without the proof. Over a proved column the rapid down ends `gap`
/// above the floor, never under the first point of the entry nor under the
/// stock top; the rest of the way down, the approach included, is fed.
pub struct FreeColumns<'a> {
    floor_at: &'a dyn Fn(Point2, f64) -> ColumnFloors,
    radius: f64,
    gap: f64,
}

impl<'a> FreeColumns<'a> {
    /// The proof with the cutter radius `radius` that `floor_at` reads
    /// over, and the gap of the feed height above the floor.
    pub fn new(floor_at: &'a dyn Fn(Point2, f64) -> ColumnFloors, radius: f64, gap: f64) -> Result<Self, EmitRefusal> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(EmitRefusal::new(BAD_FOOTPRINT));
        }
        if !(gap.is_finite() && gap > 0.0) {
            return Err(EmitRefusal::new(BAD_FEED_GAP));
        }
        Ok(Self { floor_at, radius, gap })
    }

    #[must_use]
    pub fn gap(&self) -> f64 {
        self.gap
    }

    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The column under the entry's first point `first`, with the tool at
    /// `at` straight over it and the stock top at `top`. Not proved: `None`.
    /// Proved: `Some(stop)`, where `stop` is where the rapid down ends
    /// (`gap` above the floor, never under `first` nor under `top`), or
    /// `None` when that is not under `at`; the rest is fed. A read part
    /// above `at` by more than `EMIT_TOL`, `+inf` included, is refused by
    /// name first.
    pub(super) fn column(&self, at: Point3, first: Point3, top: f64) -> Result<Option<Option<f64>>, EmitRefusal> {
        let floors = (self.floor_at)(Point2::new(first.x, first.y), self.radius);
        if floors.highest_read() > at.z + EMIT_TOL {
            return Err(EmitRefusal::new(COLUMN_BLOCKED));
        }
        let Some(floor) = floors.floor().filter(|f| *f > f64::NEG_INFINITY) else {
            return Ok(None);
        };
        let z = (floor + self.gap).max(first.z).max(top);
        Ok(Some((z.is_finite() && z < at.z - EMIT_TOL).then_some(z)))
    }
}
