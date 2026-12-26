//! #8908: the way that the setup probe really goes to its clearance, and what the
//! program does where that way is in stock.
//!
//! A path is made before a post is picked, so the clearance of the probe is the
//! same for each post. The motion is not. Of the eight posts that write this probe:
//! - Fanuc, Doosan DNM, Siemens 840D, Mazak, Mach4 and LinuxCNC go down to the
//!   clearance where the operation before the probe ended, and then straight
//!   across to the probe point. Between the two operations their programs move Z
//!   only ([`crosses_at_the_clearance`]).
//! - Tormach PathPilot goes the same way, but its tool change writes `G30`, which
//!   goes to a position that the program does not state. Its start is not known.
//! - Haas goes across at the top of the machine, and down at the probe point.
//!
//! So the stock that counts is the one under that way, and only on a post that is
//! known to go it.
//!
//! What is not known stays as it was before #8908: a start that the program does
//! not state (the first operation, a setup before it in another hold, a file for
//! each operation), a post that is not in the list, and stock that no simulation
//! gives. The assumption for a known start: a tool change moves Z only.
//!
//! Provenance: our own design; the motion of each post was read from its program
//! (pinned in `tests/setups/probe_clearance_way.rs`).

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::OpParams;
use crate::rest::Way;

/// A rapid that is less than this over a stock can post at the height of the stock,
/// mm: a program in inches states 0.0001 in, so it is wrong by up to 0.00127 mm.
pub(crate) const TOUCHES: f64 = 2e-3;

/// What is done with a setup probe whose way at its clearance is in stock, when the
/// Z stroke has no room for the margin of the probe over that stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoRoom {
    /// The program is held, and the message names the stock and the stroke.
    Hold,
    /// The probe goes to the end of the stroke when that is over the stock, with
    /// less than its margin. Else the program is held.
    #[allow(dead_code)] // not the answer of today; whole, and pinned by the tests
    StrokeEnd,
    /// The program posts the block that it posted before #8908.
    BlockAsBefore,
}

/// THE decision (#8908, open with the maintainer): one answer for the generator
/// and for the post. Each of the three is whole; change the word here.
pub(crate) const fn with_no_room() -> NoRoom {
    NoRoom::Hold
}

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
/// stock that it touches, where that is over the stock `beside` in all the setup.
/// In that stock, or on it, the margin over it when the stroke has room. With no
/// room, `answer` ([`with_no_room`]) says it: `asked` again, and the post then
/// judges the way that it really goes ([`held`]), or the end of the stroke.
pub(crate) fn clear_of(asked: f64, beside: Option<f64>, room: Room, answer: NoRoom) -> f64 {
    use super::OVER_STOCK;
    let Some(top) = beside.filter(|top| asked <= top + TOUCHES) else { return asked };
    match (room, answer) {
        _ if room.has(top + OVER_STOCK) => top + OVER_STOCK,
        (Room::Upto(end), NoRoom::StrokeEnd) if end > top + TOUCHES => end.max(asked),
        _ => asked,
    }
}

/// Whether the script `cps` is a built-in post that goes down to the clearance of a
/// section where the operation before it ended, and then across at that height.
/// `false` for a post that goes across at the top of the machine, for one whose
/// start is not known, and for a script that is none of these: nobody here read
/// its motion.
fn crosses_at_the_clearance(cps: &str) -> bool {
    ["Fanuc", "Doosan DNM", "Siemens 840D", "Mazak", "Mach4", "LinuxCNC"].iter().any(|name| crate::posting::builtin_post_text(name).is_ok_and(|text| text == cps))
}

fn is_setup_probe(world: &World, e: &Entity) -> bool {
    model::operation_meta_of(world, e).setup_work_offset_probe && model::operation_of(world, e).is_some_and(|op| matches!(op.params, OpParams::Probe { .. }))
}

/// The parts of the body of a probe: half the width of each, and how far over the
/// tip it starts. The stylus, then the shank and the holder where they are wider.
pub(crate) fn body(diameter: f64, flute: f64, shank: (f64, f64), holder: f64) -> Vec<(f64, f64)> {
    let mut parts = vec![(0.5 * diameter, 0.0)];
    for (width, up) in [(shank.0, flute), (holder, flute + shank.1)] {
        if parts.iter().all(|&(r, _)| 0.5 * width > r) && up.is_finite() {
            parts.push((0.5 * width, up.max(0.0)));
        }
    }
    parts
}

/// The way of the setup probe `name` to the point (x, y), for each part of its body
/// ([`body`]), when the program states where it starts: `before`, the operation
/// before it in the same file, ended in the same hold on the same machine, so the
/// tool is still over that point of the part.
pub(crate) fn way_of(world: &World, before: &str, name: &str, to: [f64; 2]) -> Option<Vec<(Way, f64)>> {
    let e = &model::find_by_name(world, before)?;
    let probe = model::find_by_name(world, name).and_then(|p| model::operation_of(world, &p))?;
    let (from, into) = (crate::setup::effective(world, model::operation_of(world, e)?.setup.as_deref())?, crate::setup::effective(world, probe.setup.as_deref())?);
    if from != into && (!crate::setup_stock::same_hold(world, &from, &into) || crate::stock_sim::carry::one_machine(world, &from, &into).is_err()) {
        return None;
    }
    let end = model::toolpath_of(world, e)?.path.end()?;
    let turn = crate::setup_relative::transform_between(world, &from, &into).ok()?;
    let end = crate::geometry::transform_point(end, turn.pos, turn.rot);
    let tool = model::find_by_name(world, &probe.tool).and_then(|t| model::tool_of(world, &t))?;
    let parts = body(tool.diameter.max(tool.tip_diameter), tool.flute_len, (tool.shank_d, tool.shank_len), tool.holder_d);
    let ways = parts.into_iter().map(|(radius, up)| (Way { from: [end.x, end.y], to, radius }, up)).collect::<Vec<_>>();
    (end.x.is_finite() && end.y.is_finite() && ways.iter().all(|(w, _)| w.radius.is_finite())).then_some(ways)
}

/// Why the post script `cps` holds the file of the operations `names`, in their
/// order: one of them is a setup probe whose body, on its way at its clearance, is
/// in the simulated stock or on it. Only a way that the program states is judged, on a post that goes it,
/// against stock that the simulation gives.
///
/// # Errors
/// The reason, for the operator.
pub(crate) fn held(world: &World, cps: &str, names: &[&str]) -> Result<(), String> {
    if !crosses_at_the_clearance(cps) || with_no_room() == NoRoom::BlockAsBefore {
        return Ok(());
    }
    // The first operation of a file starts where the program does not state.
    for (before, name) in names.iter().zip(names.iter().skip(1)) {
        let Some(e) = model::find_by_name(world, name).filter(|e| is_setup_probe(world, e)) else { continue };
        let Some(cache) = model::toolpath_of(world, &e) else { continue };
        let Some(start) = cache.path.start() else { continue };
        let Some(ways) = way_of(world, before, name, [start.x, start.y]) else { continue };
        let setup = model::operation_of(world, &e).and_then(|op| op.setup);
        let setup = setup.as_deref();
        // No stock of the simulation is over its uncut blocks: no simulation then.
        if !matches!(crate::rest::uncut_top(world, name, setup), Ok(Some(top)) if start.z <= top + TOUCHES) {
            continue;
        }
        let Ok(stands) = crate::rest::standing_stock(world, name, setup) else { continue };
        let Some(grid) = stands.grid.as_ref() else { continue };
        let mut struck: Option<f64> = None;
        for (way, up) in &ways {
            let Ok(top) = stands.highest(world, setup, Some((grid, None)), Some(way)) else { continue };
            struck = top.filter(|top| start.z + up <= top + TOUCHES).map_or(struck, |top| Some(struck.map_or(top, |s| s.max(top))));
        }
        let Some(top) = struck else { continue };
        let zero = crate::posting::wcs_context(world, setup).1[2];
        let low = cache.path.moves.iter().map(|m| m.to.z).fold(start.z, f64::min);
        // A new path goes over all the stock of the setup, when that is in the stroke.
        let all = stands.highest(world, setup, Some((grid, None)), None).ok().flatten().unwrap_or(top);
        let advice = match room(world, name, setup, low) {
            room if room.has(all + super::OVER_STOCK) => format!("generate {name} again and it goes {:.0} over the stock", super::OVER_STOCK),
            Room::Upto(end) if end > top + TOUCHES => format!("the Z stroke ends at {:.3}: set its clearance over that stock and in the stroke", end - zero),
            Room::Upto(end) => format!("the Z stroke ends at {:.3}, so the probe has no room over that stock", end - zero),
            _ => "set its clearance over that stock".to_owned(),
        };
        return Err(format!(
            "{name}: the probe goes down to Z{:.3} where {before} ends and across to its point, and the stock on that way stands to Z{:.3} - {advice}",
            start.z - zero,
            top - zero
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EACH: [NoRoom; 3] = [NoRoom::Hold, NoRoom::StrokeEnd, NoRoom::BlockAsBefore];

    /// A clearance over all the stock stays, to 0.002 over it. In the stock or on
    /// it, the probe goes 25 over the stock. No answer for "no room" changes that.
    #[test]
    fn a_clearance_over_the_stock_stays_and_one_on_it_goes_over_it() {
        for answer in EACH {
            for (asked, goes) in [(80.003, 80.003), (80.0021, 80.0021), (80.002, 105.0), (80.0, 105.0), (79.0, 105.0), (5.0, 105.0)] {
                assert_eq!(clear_of(asked, Some(80.0), Room::Free, answer), goes, "asked {asked}");
                assert_eq!(clear_of(asked, Some(80.0), Room::Upto(105.0), answer), goes, "asked {asked}, a stroke to 105");
            }
            assert_eq!(clear_of(79.0, None, Room::Free, answer), 79.0, "no stock beside");
            assert_eq!(clear_of(79.0, None, Room::Unknown, answer), 79.0, "no stock beside");
        }
    }

    /// The answer today is to hold. With no room for 25 over the stock, the
    /// clearance is the one of before, and the post judges its way.
    #[test]
    fn with_no_room_the_clearance_is_the_one_of_before() {
        assert_eq!(with_no_room(), NoRoom::Hold, "the open decision of #8908");
        for answer in [NoRoom::Hold, NoRoom::BlockAsBefore] {
            for room in [Room::Upto(104.999), Room::Upto(100.0), Room::Upto(80.0), Room::Unknown] {
                assert_eq!(clear_of(79.0, Some(80.0), room, answer), 79.0);
                assert_eq!(clear_of(5.0, Some(80.0), room, answer), 5.0);
            }
        }
    }

    /// The other answer that changes a path: the end of the stroke, where that is
    /// over the stock. The programs of the decision: a stock of 80 and a stroke to
    /// 100, a stock of 312 and a stroke to 336.55, and a stroke that ends on the
    /// stock.
    #[test]
    fn the_end_of_the_stroke_is_one_word_away() {
        let end = NoRoom::StrokeEnd;
        assert_eq!(clear_of(79.0, Some(80.0), Room::Upto(100.0), end), 100.0);
        assert_eq!(clear_of(40.0, Some(312.0), Room::Upto(336.55), end), 336.55);
        assert_eq!(clear_of(79.0, Some(80.0), Room::Upto(80.002), end), 79.0, "the stroke ends on the stock");
        assert_eq!(clear_of(79.0, Some(80.0), Room::Unknown, end), 79.0);
    }

    /// The stylus of the probe of the catalog is 4 wide. Its shank is 20 wide and
    /// starts 30 over the tip. It has no holder. A part that is no wider than the
    /// one under it is in its shadow.
    #[test]
    fn the_body_of_a_probe_is_its_stylus_and_what_is_wider_over_it() {
        assert_eq!(body(4.0, 30.0, (20.0, 40.0), 0.0), [(2.0, 0.0), (10.0, 30.0)]);
        assert_eq!(body(4.0, 30.0, (20.0, 40.0), 44.0), [(2.0, 0.0), (10.0, 30.0), (22.0, 70.0)]);
        assert_eq!(body(6.0, 12.0, (6.0, 40.0), 5.0), [(3.0, 0.0)]);
        assert_eq!(body(6.0, 12.0, (4.0, 40.0), 44.0), [(3.0, 0.0), (22.0, 52.0)]);
    }

    #[test]
    fn the_room_ends_at_the_end_of_the_stroke() {
        assert!(Room::Free.has(1e9) && Room::Upto(100.0).has(100.0) && !Room::Upto(100.0).has(100.001) && !Room::Unknown.has(0.0));
    }

    /// Six built-in posts are judged. Haas, which goes across at the top of the
    /// machine, and Tormach PathPilot, whose start is not known, are not, and no
    /// other script is.
    #[test]
    fn only_a_post_that_crosses_at_the_clearance_is_judged() {
        let judged: Vec<&str> = crate::posting::BUILTINS.iter().map(|(n, _)| *n).filter(|n| crate::posting::builtin_post_text(n).is_ok_and(crosses_at_the_clearance)).collect();
        assert_eq!(judged, ["Fanuc", "Siemens 840D", "Mazak", "LinuxCNC", "Doosan DNM", "Mach4"]);
        let own = format!("{}\n// changed", crate::posting::builtin_post_text("Fanuc").expect("fanuc"));
        assert!(!crosses_at_the_clearance(&own) && !crosses_at_the_clearance(""));
    }
}
