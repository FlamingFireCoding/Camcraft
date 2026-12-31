//! The user's start and exit points on the 2D Offset and the 2D Pocket
//! (#3325, the Offset and Pocket slices of #1448). The seat and the held
//! check serve both kinds: the refusal texts name the seam's kind
//! (`seam.kind`), which the entry of each kind sets. The level plan stays
//! the plan's: a pick never re-orders the rings (their order is the Pass
//! starts at law). It only seats what the plan has, as `level_seam` does
//! for the 3D Pocket:
//!
//! - **Start:** on each level, the first ring of the first pass starts at
//!   its point nearest the start pick, cuts its whole lap, runs back along
//!   its own cut to its old start, and the level goes on unchanged. Under
//!   a zigzag plan the first pass is an open row: the seat flips it to
//!   its nearer end, the 3D Pocket's law. The descent onto the level is
//!   the entry rule's, from the new start.
//! - **Exit:** on each level, the last ring of the last pass runs on along
//!   its own cut to its point nearest the exit pick. Under a zigzag plan
//!   the last pass is an open row: the seat flips it to its nearer end.
//!
//! What a pick cannot keep is refused by name, never moved: a first or
//! last pass that closes no ring there (a ring plan only - an open row
//! seats at its ends), a start farther than the reach from the first
//! ring, an entry that begins farther than the reach from the start, an
//! operation that ends farther than the reach from the exit.
//! The Arc entry is the exception on the third law, and only the Arc
//! entry (#3325 rework round 2, `Entry3D::Arc` - the descent's arc ladder
//! is its whole proof): it plunges in air, off the stock, and the pick
//! holds the point where its arc meets the ring. Under any other entry a
//! start farther than the reach is refused; a fitted ring's cutting arc
//! never stands in for an entry ladder the entry law never asked for.
//! The last two laws read the posted moves, so no entry rule or link can
//! move a pick unseen.
//!
//! Provenance: first principles - the closest point on a segment and the
//! rotation of a closed polyline's vertex list, as `level_seam`. The
//! chosen entry and exit position is the common vocabulary of published CAM
//! practice. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::machining3d::{LevelSeam, first_ring_end, last_ring_start, seam_reach, seat_level};
use crate::path_picks::PickRole;
use camcraft_sim::verify::AvoidSpec;

use super::corner_relief::CornerRelief;
use super::equal_steps::cut_levels_for;
use super::face::GenError;
use super::pass_start::StartSide;
use super::pocket::PocketParams;

/// The note of a pick whose Z the Offset does not read.
pub const OFFSET_PICK_Z_UNREAD: &str =
    "start / exit point: the 2D Offset reads the X and Y of a pick - each level descends at the start point and leaves at the exit point, so the pick's Z is not read";

/// Room for lattice rounding when a move's Z is compared with a level.
const Z_EPS: f64 = 1e-6;

/// The 2D Offset with the user's picks: the plain rings, or the rings
/// round "Do not touch" parts when `avoid` is given. No pick is the
/// automatic path, byte for byte.
///
/// # Errors
/// The ring planner's own refusals, and a pick that the path cannot hold,
/// by name.
pub fn offset_picked_on(
    region: &Region,
    p: &PocketParams,
    avoid: Option<&AvoidSpec>,
    relief: &CornerRelief,
    side: &StartSide,
    seam: &LevelSeam,
) -> Result<Toolpath, GenError> {
    let mut path = match avoid {
        Some(spec) => super::pocket_avoid::pocket_avoid_seated_on(region, p, &[], spec, relief, side, seam)?,
        None => super::pocket::pocket_seated_on(region, p, &[], relief, side, seam)?,
    };
    if seam.is_empty() {
        return Ok(path);
    }
    held(&path, p, seam).map_err(|e| e.with_ghost(&path))?;
    if seam.z_unread {
        path.notes.push(OFFSET_PICK_Z_UNREAD.to_owned());
    }
    Ok(path)
}

/// Seat one level's passes (cutter-centre XY walks, first to last) under
/// the picks. An empty seam leaves them as they are. `zigzag` marks the
/// plans whose first and last passes are open rows (the Zigzag and Auto
/// strategies): a row seats at its nearer end instead of the ring plan's
/// refusal, the 3D Pocket's law (`seat_plan` in `level_seam`). The
/// refusals name the seam's kind (#3325: "2D Offset" or "2D Pocket").
pub(super) fn seat(seam: &LevelSeam, passes: &mut [Vec<Point2>], z: f64, d: f64, zigzag: bool) -> Result<(), GenError> {
    if seam.is_empty() || passes.is_empty() {
        return Ok(());
    }
    if !zigzag {
        let open = |role: PickRole, q: Point2, which: &str| {
            GenError::Invalid(format!(
                "{}: the {which} pass of the {} at Z {z:.3} closes no ring there, so the point cannot be seated on it - \
                 change Pass starts at, or clear the {} point",
                named(role, q),
                seam.kind,
                role.word()
            ))
        };
        if let Some(s) = seam.start
            && passes.first().and_then(|p| first_ring_end(p)).is_none()
        {
            return Err(open(PickRole::Start, s, "first"));
        }
        if let Some(e) = seam.exit
            && passes.last().and_then(|p| last_ring_start(p)).is_none()
        {
            return Err(open(PickRole::Exit, e, "last"));
        }
    }
    // The only refusal of `seat_level` is the start's reach. Under a
    // zigzag plan the open rows seat at their nearer ends first.
    if seat_level(seam, passes, zigzag, z, d).is_err() {
        let s = seam.start.unwrap_or_default();
        let at = passes.first().and_then(|p| p.first()).copied().unwrap_or(s);
        let (what, law) = if zigzag {
            (
                "row",
                "each level descends at the end of its first zigzag rows nearest the pick; pick on or beside that end, \
                 change Pass starts at, or clear the start point",
            )
        } else {
            (
                "ring",
                "each level descends on its first ring (the core ring under Pass starts at Auto in a pocket, the \
                 island ring under Inside, the outer ring under Outside); pick on or beside that ring, change Pass \
                 starts at, or clear the start point",
            )
        };
        return Err(GenError::Invalid(format!(
            "{}: the first {what} of the {} at Z {z:.3} starts at ({:.3}, {:.3}), {:.3} mm from it, farther than the \
             {:.3} mm a start point may sit from it - {law}",
            named(PickRole::Start, s),
            seam.kind,
            at.x,
            at.y,
            dist(at, s),
            seam_reach(d)
        )));
    }
    Ok(())
}

/// The posted path keeps each pick: every level's entry begins within the
/// reach of the start, and the last cut ends within the reach of the exit.
/// The 2D Pocket's seat entry (#3325) reads it too; the refusal texts name
/// the seam's kind.
pub(super) fn held(path: &Toolpath, p: &PocketParams, seam: &LevelSeam) -> Result<(), GenError> {
    let lim = seam_reach(p.tool_diameter);
    if let Some(s) = seam.start {
        for z in cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)? {
            // A level that "Do not touch" blocks whole has no entry.
            let Some(at) = entry_of(path, z) else { continue };
            // Only the Arc entry (#3325 rework round 2, `Entry3D::Arc`)
            // reads the arc: its plunge stands in air, and the pick holds
            // the point where the flat arc meets the ring, not that plunge.
            // Any other entry that begins farther than the reach is refused
            // - no cutting arc of a fitted ring stands in for an entry
            // ladder the entry law never asked for.
            if dist(at, s) > lim && (p.entry != Entry3D::Arc || arc_meet(path, z).is_none_or(|j| dist(j, s) > lim)) {
                return Err(GenError::Invalid(format!(
                    "{}: the entry rule at Z {z:.3} begins its motion at ({:.3}, {:.3}), {:.3} mm from it, farther than \
                     the {lim:.3} mm a start point may sit from the entry - pick where the entry fits, change the entry, \
                     or clear the start point",
                    named(PickRole::Start, s),
                    at.x,
                    at.y,
                    dist(at, s)
                )));
            }
        }
    }
    if let Some(e) = seam.exit
        && let Some(end) = path.moves.iter().rev().find(|m| m.feed.is_some() && (m.from.z - m.to.z).abs() <= Z_EPS)
    {
        let at = Point2::new(end.to.x, end.to.y);
        if dist(at, e) > lim {
            return Err(GenError::Invalid(format!(
                "{}: the last pass of the {} ends at ({:.3}, {:.3}), {:.3} mm from it, farther than the {lim:.3} mm \
                 an exit point may sit from it - pick on or beside the last pass or clear the exit point",
                named(PickRole::Exit, e),
                seam.kind,
                at.x,
                at.y,
                dist(at, e)
            )));
        }
    }
    Ok(())
}

/// Where the descent that first reaches the plane `z` begins in XY: the
/// start of the unbroken run of falling moves that arrives there.
fn entry_of(path: &Toolpath, z: f64) -> Option<Point2> {
    let falls = |k: usize| path.moves.get(k).is_some_and(|m| m.to.z < m.from.z - Z_EPS);
    let mut k = path.moves.iter().position(|m| m.to.z <= z + Z_EPS && m.from.z > z + Z_EPS)?;
    while k > 0 && falls(k - 1) {
        k -= 1;
    }
    path.moves.get(k).map(|m| Point2::new(m.from.x, m.from.y))
}

/// Where an Arc entry's flat arc meets the ring at level `z`.
///
/// The posted shape is one vertical plunge (in air), an optional straight
/// lead at the plane, then one flat arc onto the pass start. Later arcs
/// are the ring. `None` for a plunge, a helix or a ramp: those begin at
/// the descent [`entry_of`] reads. [`held`] consults this only when the
/// operation's entry is the Arc entry (`Entry3D::Arc`, the descent's arc
/// ladder): a far start under any other entry is refused, and a fitted
/// ring's first cutting arc never stands in for the entry ladder.
fn arc_meet(path: &Toolpath, z: f64) -> Option<Point2> {
    let k = path.moves.iter().position(|m| {
        m.kind == MoveKind::Plunge
            && (m.to.z - z).abs() <= Z_EPS
            && m.from.z > z + Z_EPS
            && (m.from.x - m.to.x).abs() <= Z_EPS
            && (m.from.y - m.to.y).abs() <= Z_EPS
    })?;
    let mut n = k + 1;
    let lead = path.moves.get(n).is_some_and(|m| {
        m.arc.is_none() && (m.from.z - m.to.z).abs() <= Z_EPS && (m.to.z - z).abs() <= Z_EPS
    });
    if lead {
        n += 1;
    }
    let m = path.moves.get(n)?;
    (m.arc.is_some() && (m.from.z - m.to.z).abs() <= Z_EPS && (m.to.z - z).abs() <= Z_EPS)
        .then_some(Point2::new(m.to.x, m.to.y))
}

fn named(role: PickRole, q: Point2) -> String {
    format!("{} point ({:.3}, {:.3})", role.word(), q.x, q.y)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[cfg(test)]
mod held_arc_tests {
    //! #3325 rework round 2: `held` reads the arc meet only for the Arc
    //! entry (`Entry3D::Arc`). The bypass shape - a plunge far from the
    //! pick, a flat lead, then the first cutting arc of a fitted ring -
    //! is refused under any other entry.

    use super::*;
    use crate::cl::Move;
    use crate::geometry::Point3;
    use crate::machining2d::{Links, PocketStrategy};
    use crate::path_picks::{PathPick, PathPicks};

    /// The bypass shape the arc meet reads: one vertical plunge 60 mm out
    /// of the pocket, one flat straight lead onto the pass start, then one
    /// flat arc - the first cutting arc of a fitted ring - from (10, 10)
    /// to (12, 12). The start pick sits at (11, 10), within the reach of
    /// the arc meet and far from the plunge.
    fn far_entry_path() -> Toolpath {
        let plunge = Move::new(MoveKind::Plunge, Point3::new(60.0, 60.0, 10.0), Point3::new(60.0, 60.0, 0.0), None);
        let lead = Move::new(MoveKind::Feed, Point3::new(60.0, 60.0, 0.0), Point3::new(10.0, 10.0, 0.0), Some(600.0));
        let arc = Move::new(MoveKind::Feed, Point3::new(10.0, 10.0, 0.0), Point3::new(12.0, 12.0, 0.0), Some(600.0))
            .with_arc(Point2::new(10.0, 12.0), true);
        Toolpath::new(vec![plunge, lead, arc])
    }

    fn pocket(entry: Entry3D) -> PocketParams {
        // One level at Z 0: the path's plane. (Top Z is not itself a
        // level - the first cut is top - stepdown - so a 0/-2 ladder
        // would walk [-2] and the synthetic path would never be read.)
        PocketParams {
            tool_diameter: 6.0,
            stepover: 2.0,
            stock_to_leave: 0.0,
            clearance_z: 10.0,
            top_z: 0.0,
            bottom_z: 0.0,
            stepdown: 2.0,
            feed: 600.0,
            plunge_feed: 200.0,
            climb: true,
            strategy: PocketStrategy::Waterline,
            retract_z: None,
            entry,
            helix_radius: 1.5,
            optimal_load: 0.1,
            blend_turns: false,
            blend_radius: None,
            links: Links::PLANAR,
        }
    }

    fn pocket_seam() -> LevelSeam {
        LevelSeam::of(&PathPicks {
            start: vec![PathPick::xy(Point2::new(11.0, 10.0))],
            exit: vec![],
            tabs: vec![],
        })
        .with_kind("2D Pocket")
    }

    #[test]
    fn a_far_entry_is_refused_unless_the_entry_is_the_arc_entry() {
        let seam = pocket_seam();
        let why = held(&far_entry_path(), &pocket(Entry3D::Plunge), &seam).err().map(|e| e.to_string());
        assert!(
            why.as_deref().is_some_and(|w| w.contains("start point")),
            "the plunge entry far from the pick is refused by name: {why:?}"
        );
        assert!(
            held(&far_entry_path(), &pocket(Entry3D::Arc), &seam).is_ok(),
            "the Arc entry reads its arc meet, and the pick holds on the ring"
        );
    }
}
