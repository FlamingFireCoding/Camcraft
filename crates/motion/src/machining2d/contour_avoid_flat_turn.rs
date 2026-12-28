//! #8658: the flat turn that an extra pass of a helix ends on, beside a
//! "Do not touch" item. Split from `contour_avoid_start` (the 400-line law).
//! Provenance: our own plunge law for the orbit of `entry::helix_about`; no
//! vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath, lattice};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::super::arcs::ARC_FIT_TOL;
use super::super::contour::ContourParams;
use super::super::contour_arc_lane::stock_ceiling;
use super::super::contour_avoid_stock::{Opened, stock_planes};
use super::super::contour_entry::say;

/// Where the helix of a pass lands on its plane `z`: the last helix arc onto
/// it among the moves from `n0` on. `None` where the pass flew no helix.
pub(super) fn landing(b: &PathBuilder, n0: usize, z: f64) -> Option<usize> {
    let new = b.moves().get(n0..)?;
    new.iter().rposition(|m| lands(m) && m.to.z == z).map(|k| n0 + k)
}

/// A helix arc that goes down.
fn lands(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.to.z < m.from.z && m.arc.is_some_and(|a| a.plane.is_xy())
}

/// Lay the flat turn in after the landing `k`: the orbit flown once more at
/// the plane, in the helix's own sense. `false`, and nothing changed, where
/// `k` is no landing or the builder refuses.
fn lay(b: &mut PathBuilder, k: usize) -> bool {
    let Some((d, feed, arc)) = b.moves().get(k).filter(|m| lands(m)).and_then(|m| Some((m.to, m.feed, m.arc?))) else {
        return false;
    };
    let far = Point3::new(lattice(2.0 * arc.center.x - d.x), lattice(2.0 * arc.center.y - d.y), d.z);
    b.splice_after(k, |b| {
        b.push_arc(MoveKind::Feed, far, feed, arc.center, arc.ccw);
        b.push_arc(MoveKind::Feed, d, feed, arc.center, arc.ccw);
    })
}

/// #8658: the helix of a pass lands on its plane with no flat turn, so the
/// floor under its orbit slopes up toward the plane above. The next level's
/// helix can start lower on that orbit (the fed stand-in of `start_plane`),
/// and then it cuts under the slope deeper than a stepdown. Thus the orbit
/// is flown once more, flat, right where the helix lands: the moves after
/// the landing follow as they were, so the tool never flies back to it.
///
/// This runs once, on the whole path, and `landings` are the places in it.
/// No plan of a level thus reads a turn: the path is main's path, and the
/// turns that are safe in it. A turn is left out, and main's helix stands,
/// - where a turn left out before leaves its own slope standing, so that
///   this one would cut deeper than a stepdown ([`one_step`]);
/// - where it crosses another feed by law (a) ([`crossed`]). Two flat feeds
///   at one Z can cross where the sloped helix only grazed the plane, and a
///   later level's extra passes come back to the planes of the ones before.
///
/// A turn that the builder refuses is said in `notes`, never dropped
/// silently.
pub(in crate::machining2d) fn fly_flat(b: &mut PathBuilder, landings: &[usize], p: &ContourParams, notes: &mut Vec<String>) {
    let (mut all, mut turns) = (b.clone(), Vec::new());
    for &k in landings.iter().rev() {
        if lay(&mut all, k) {
            turns.push(k);
        } else if let Some(m) = b.moves().get(k) {
            say(notes, format!("entry: the flat turn of the helix onto Z {:.3} at ({:.3}, {:.3}) could not go in where the helix lands - that level's floor under the orbit may slope", m.to.z, m.to.x, m.to.y));
        }
    }
    if turns.is_empty() {
        return;
    }
    turns.reverse();
    let all = all.moves();
    let pairs = crate::verify::crossed_pairs(&Toolpath::new(all.to_vec()), ARC_FIT_TOL);
    let mut owner = vec![None; all.len()];
    for (n, &k) in turns.iter().enumerate() {
        // Each turn before this one moved it two moves on.
        owner.iter_mut().skip(k + 1 + 2 * n).take(2).for_each(|o| *o = Some(n));
    }
    let (mut flown, mut opened) = (Vec::with_capacity(all.len()), Opened::default());
    let mut keep = vec![false; turns.len()];
    let mut moves = all.iter().zip(&owner);
    while let Some((&m, o)) = moves.next() {
        let Some(n) = *o else {
            flown.push(m);
            continue;
        };
        let arcs: Vec<Move> = std::iter::once(m).chain(moves.next().map(|(&m, _)| m)).collect();
        opened.read(&flown);
        if one_step(&opened, &arcs, p) && !crossed(n, &pairs, &owner, &keep) {
            flown.extend(arcs);
            keep[n] = true;
        }
    }
    for (&k, _) in turns.iter().zip(&keep).rev().filter(|&(_, &kept)| kept) {
        lay(b, k);
    }
}

/// Does the turn cut at most one stepdown into the stock that the path
/// before it left? A sloped cut is read at its higher end, so the slope of
/// a pass that kept no turn counts as standing.
fn one_step(opened: &Opened, arcs: &[Move], p: &ContourParams) -> bool {
    let orbit: Vec<Point2> = arcs.iter().flat_map(super::polyline).collect();
    let z = arcs.iter().fold(f64::INFINITY, |z, m| z.min(m.to.z));
    stock_planes(opened, stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &[&orbit], z).len() <= 1
}

/// Is turn `n` in a crossing pair with a move of main's path or with a turn
/// that stays? A pair with a later turn is judged when that one's place
/// comes. [`crate::verify::crossed_pairs`] is the exact law: the verifier
/// takes only touches at a joint out of it, so it reports no pair more.
fn crossed(n: usize, pairs: &[[usize; 2]], owner: &[Option<usize>], keep: &[bool]) -> bool {
    let of = |i: usize| owner.get(i).copied().flatten();
    let stays = |o: Option<usize>| o.is_none_or(|m| m == n || keep.get(m).is_some_and(|&k| k));
    pairs.iter().any(|&[i, j]| of(i) == Some(n) && stays(of(j)) || of(j) == Some(n) && stays(of(i)))
}

#[cfg(test)]
mod tests {
    use super::super::super::contour::{Lead, Side};
    use super::*;
    use crate::entry::{Entry3D, helix_about};
    use crate::links::Links;

    /// Tool radius 3 mm, stepdown 4 mm, the stock's top at Z0.
    fn params() -> ContourParams {
        ContourParams {
            tool_diameter: 6.0,
            stock_to_leave: 0.0,
            clearance_z: 15.0,
            retract_z: 5.0,
            top_z: 0.0,
            bottom_z: -12.0,
            stepdown: 4.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            side: Side::Inside,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 0.0,
            tab_height: 0.0,
            entry: Entry3D::Helix,
            helix_radius: 5.0,
            blend_turns: false,
            blend_radius: None,
            links: Links::PLANAR,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        }
    }

    const OUT: Point2 = Point2 { x: 12.0, y: 0.0 };
    const THROUGH: Point2 = Point2 { x: -12.0, y: 1.0 };

    /// One pass: a turn of a helix, radius 5 mm about (0, `y`), from `z0`
    /// onto `z`, then a link to `to`. Returns its landing.
    fn pass(b: &mut PathBuilder, y: f64, (z0, z): (f64, f64), to: Point2) -> Option<usize> {
        let (n0, start) = (b.moves_len(), Point2::new(5.0, y));
        b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, 15.0), None);
        b.push(MoveKind::Rapid, Point3::new(start.x, start.y, 15.0), None);
        b.push(MoveKind::Rapid, Point3::new(start.x, start.y, z0), None);
        helix_about(b, start, Point2::new(0.0, y), z0, z, 1.0, 200.0, true);
        b.push(MoveKind::Feed, Point3::new(to.x, to.y, z), Some(200.0));
        assert_eq!(landing(b, n0, z - 1.0), None, "no helix lands on another plane");
        landing(b, n0, z)
    }

    /// The path of the passes `(z0, z, link)` and its landings.
    fn path(passes: &[(f64, f64, Point2)]) -> (PathBuilder, Vec<usize>) {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 15.0));
        let at = passes.iter().filter_map(|&(z0, z, to)| pass(&mut b, 0.0, (z0, z), to)).collect();
        (b, at)
    }

    #[test]
    fn a_turn_goes_in_at_each_landing_and_says_nothing() {
        let (mut b, at) = path(&[(0.0, -4.0, OUT), (-1.0, -8.0, OUT)]);
        let (before, mut notes) = (b.moves().to_vec(), Vec::new());
        fly_flat(&mut b, &at, &params(), &mut notes);
        assert_eq!((at.len(), b.moves_len(), notes.len()), (2, before.len() + 4, 0));
        for (n, z) in [(0, -4.0), (1, -8.0)] {
            let k = at[n] + 2 * n;
            let (d, far) = (Point3::new(5.0, 0.0, z), Point3::new(-5.0, 0.0, z));
            assert_eq!([b.moves()[k].to, b.moves()[k + 1].to, b.moves()[k + 2].to], [d, far, d]);
        }
    }

    /// The link of the first pass runs through its orbit, so that pass keeps
    /// no turn. A turn of the second one would then cut up to 7 mm, through
    /// the slope that the first helix left.
    #[test]
    fn no_turn_cuts_through_the_slope_of_a_pass_that_kept_none() {
        let (mut b, at) = path(&[(0.0, -4.0, THROUGH), (-1.0, -8.0, OUT)]);
        let before = b.moves().to_vec();
        fly_flat(&mut b, &at, &params(), &mut Vec::new());
        assert_eq!((at.len(), b.moves()), (2, &before[..]));
    }

    /// A later level's extra passes come back to the plane of this one.
    #[test]
    fn a_turn_that_a_later_feed_crosses_is_left_out() {
        let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
        for (kind, x, z) in [(MoveKind::Rapid, 12.0, 15.0), (MoveKind::Rapid, -12.0, 15.0), (MoveKind::Rapid, -12.0, -4.0), (MoveKind::Feed, 12.0, -4.0)] {
            b.push(kind, Point3::new(x, if x < 0.0 { 1.0 } else { b.at().y }, z), Some(200.0));
        }
        let before = b.moves().to_vec();
        fly_flat(&mut b, &at, &params(), &mut Vec::new());
        assert_eq!((at.len(), b.moves()), (1, &before[..]));
    }

    /// The link of the first pass runs through its orbit, so that pass keeps
    /// no turn. The orbit of the second one, on the same plane, crosses only
    /// the turn that is not there: it keeps its own.
    #[test]
    fn a_turn_that_was_left_out_leaves_out_no_other() {
        let (mut b, mut at) = path(&[(0.0, -4.0, THROUGH)]);
        at.extend(pass(&mut b, 8.0, (0.0, -4.0), Point2::new(12.0, 8.0)));
        let (before, k) = (b.moves().to_vec(), at[1]);
        fly_flat(&mut b, &at, &params(), &mut Vec::new());
        assert_eq!((b.moves_len(), &b.moves()[..=k]), (before.len() + 2, &before[..=k]));
        assert_eq!([b.moves()[k + 1].to, b.moves()[k + 2].to], [Point3::new(-5.0, 8.0, -4.0), Point3::new(5.0, 8.0, -4.0)]);
    }

    /// The pose said after the landing is not the one the helix holds, so
    /// the builder refuses the turn: the path stays, and the notes say it.
    #[test]
    fn a_turn_the_builder_refuses_leaves_the_path_and_is_said() {
        let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
        let (before, mut notes) = (b.moves().to_vec(), Vec::new());
        b.set_axis(Some([0.0, 0.0, 1.0]));
        fly_flat(&mut b, &at, &params(), &mut notes);
        assert_eq!(b.moves(), &before[..]);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("the flat turn of the helix onto Z -4.000 at (5.000, 0.000) could not go in"), "{}", notes[0]);
    }
}
