//! #8908: how high the setup probe can go on its machine, and the clearance that
//! it gets where stock stands higher beside the block that it touches.
//!
//! A clearance that is over all the stock of the setup, or on it, stays. A
//! clearance under that stock goes 25 over it when the Z travel and the Z stroke
//! of the machine have room for that ([`room`]). With no room it stays as the
//! user set it, and the post decides: the law of the first rapid (#9164) refuses
//! a probe that starts under the stock that stands. A clearance on the stock is
//! one that the post does not refuse, so it is not changed here (#9272).
//!
//! Provenance: our own design; the room is read by the two laws of
//! `machine::check_ops`.

use flecs_ecs::prelude::World;

use crate::model;

/// A clearance that is less than this from the top of a stock is on it, mm: a
/// program in inches states 0.0001 in, so it is wrong by up to 0.00127 mm.
pub(crate) const TOUCHES: f64 = 2e-3;

/// How high the path of a setup can go on its machine.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Room {
    /// No machine states an end of the Z stroke.
    Free,
    /// The end of the Z stroke, as the path states Z.
    Upto(f64),
    /// The machine judges Z in a way that is not read here: nothing is raised.
    Unknown,
}

impl Room {
    pub(crate) fn has(self, z: f64) -> bool {
        match self {
            Room::Free => true,
            Room::Upto(end) => z <= end,
            Room::Unknown => false,
        }
    }
}

/// The length of the tool `name` from the spindle nose to its tip, as
/// `machine::check_ops` measures it; `None` when nothing measures it.
fn gauge_length(world: &World, name: &str) -> Option<f64> {
    let e = model::find_by_name(world, name)?;
    let tool = crate::tool_body::judged(world, &e, model::tool_of(world, &e)?).ok()?.0;
    Some(tool.flute_len + tool.shank_len + tool.holder_len).filter(|l| l.is_finite() && *l > 0.0)
}

/// The [`Room`] of the path of the setup probe `name` in `setup`, by the two laws
/// of `machine::check_ops`: the Z travel of each position, and the Z stroke of the
/// span of the setup, which is the one of the gauge line (#5903). `low` is the
/// lowest point of the probe. The span is the one of the paths that are made now.
pub(crate) fn room(world: &World, name: &str, setup: Option<&str>, low: f64) -> Room {
    let (_, Some(machine)) = crate::machine::of_setup(world, setup) else { return Room::Free };
    let Some(z) = machine.axis(2) else { return Room::Free };
    if z.travel.is_none() && z.stroke.is_none() {
        return Room::Free;
    }
    if !z.direction.is_standard() || crate::setup_wcs_flip::of_setup(world, setup)[2] {
        return Room::Unknown;
    }
    let mut end = z.travel.map_or(f64::INFINITY, |(_, hi)| hi + crate::posting::wcs_context(world, setup).1[2]);
    if let Some(stroke) = z.stroke {
        let probe = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e));
        let Some(length) = probe.and_then(|op| gauge_length(world, &op.tool)) else { return Room::Unknown };
        let here = crate::setup::effective(world, setup);
        let mut lowest = low + length;
        for (other, e) in crate::active_program::membership(world).active {
            let Some(op) = model::operation_of(world, &e).filter(|op| other != name && crate::setup::effective(world, op.setup.as_deref()) == here) else { continue };
            let Some(cache) = model::toolpath_of(world, &e) else { continue };
            let Some(length) = gauge_length(world, &op.tool) else { return Room::Unknown };
            lowest = cache.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(lowest, |low, z| low.min(z + length));
        }
        end = end.min(lowest + stroke - length);
    }
    if end.is_finite() { Room::Upto(end) } else { Room::Unknown }
}

/// The clearance of the setup probe: `asked`, which is at least its margin over the
/// stock that it touches, where that is over the stock `beside` in all the setup
/// or on it. Under that stock, the margin over it when `room` has it. With no
/// room, `asked` again: the post then judges the first rapid of that path.
pub(crate) fn clear_of(asked: f64, beside: Option<f64>, room: Room) -> f64 {
    use super::OVER_STOCK;
    match beside.filter(|top| asked < top - TOUCHES) {
        Some(top) if room.has(top + OVER_STOCK) => top + OVER_STOCK,
        _ => asked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clearance over all the stock stays, and one on it, to 0.002 under it:
    /// the post does not refuse these (#9272). Under the stock, the probe goes 25
    /// over the stock.
    #[test]
    fn a_clearance_over_the_stock_or_on_it_stays_and_one_under_it_goes_over_it() {
        for (asked, goes) in [(80.003, 80.003), (80.002, 80.002), (80.0, 80.0), (79.998, 79.998), (79.9979, 105.0), (79.0, 105.0), (5.0, 105.0)] {
            assert_eq!(clear_of(asked, Some(80.0), Room::Free), goes, "asked {asked}");
            assert_eq!(clear_of(asked, Some(80.0), Room::Upto(105.0)), goes, "asked {asked}, a stroke to 105");
        }
        assert_eq!(clear_of(79.0, None, Room::Free), 79.0, "no stock beside");
        assert_eq!(clear_of(79.0, None, Room::Unknown), 79.0, "no stock beside");
    }

    /// With no room for 25 over the stock, the clearance is the one that was asked
    /// for: the end of the stroke is not taken in its place.
    #[test]
    fn with_no_room_the_clearance_is_the_one_that_was_asked_for() {
        for room in [Room::Upto(104.999), Room::Upto(100.0), Room::Upto(80.0), Room::Unknown] {
            assert_eq!(clear_of(79.0, Some(80.0), room), 79.0);
            assert_eq!(clear_of(5.0, Some(80.0), room), 5.0);
        }
    }

    #[test]
    fn the_room_ends_at_the_end_of_the_stroke() {
        assert!(Room::Free.has(1e9) && Room::Upto(100.0).has(100.0) && !Room::Upto(100.0).has(100.001) && !Room::Unknown.has(0.0));
    }
}
