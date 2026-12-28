//! #8658: the flat turn that an extra pass of a helix ends on, beside a
//! "Do not touch" item. Split from `contour_avoid_start` (the 400-line law).
//! Provenance: our own plunge law for the orbit of `entry::helix_about`; no
//! vendor material consulted.

use camcraft_sim::verify::{AVOID_PAD, AvoidSpec, elevate_rapid_links};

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
/// - where it comes nearer to a "Do not touch" item than the whole path with
///   no turn does ([`AvoidSpec::gaps`], [`posted`]): over an item whose top is
///   under the plane, or under the holder, the sloped helix was higher. The
///   turn keeps the clearance there too, but the path with no turn keeps more;
/// - where it crosses another feed by law (a) ([`crossed`]). Two flat feeds
///   at one Z can cross where the sloped helix only grazed the plane, and a
///   later level's extra passes come back to the planes of the ones before.
///
/// A turn that the builder refuses is said in `notes`, never dropped
/// silently.
pub(in crate::machining2d) fn fly_flat(b: &mut PathBuilder, landings: &[usize], p: &ContourParams, avoid: &AvoidSpec, notes: &mut Vec<String>) {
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
    let gaps = avoid.gaps(&posted(b, p, avoid));
    let mut keep = vec![false; turns.len()];
    let mut moves = all.iter().zip(&owner);
    while let Some((&m, o)) = moves.next() {
        let Some(n) = *o else {
            flown.push(m);
            continue;
        };
        let arcs: Vec<Move> = std::iter::once(m).chain(moves.next().map(|(&m, _)| m)).collect();
        opened.read(&flown);
        let nearer = gaps.as_ref().is_none_or(|g| g.nearer(&arcs));
        if !nearer && one_step(&opened, &arcs, p) && !crossed(n, &pairs, &owner, &keep) {
            flown.extend(arcs);
            keep[n] = true;
        }
    }
    for (&k, _) in turns.iter().zip(&keep).rev().filter(|&(_, &kept)| kept) {
        lay(b, k);
    }
}

/// The moves that set the gaps of the path with no turn: from its first cut
/// on, the rapids raised over the items as `finalize_avoid` raises them. With
/// tabs only the cuts, since the tab lift raises more rapids after that.
fn posted(b: &PathBuilder, p: &ContourParams, avoid: &AvoidSpec) -> Vec<Move> {
    let mut path = Toolpath::new(b.moves().iter().skip_while(|m| m.kind == MoveKind::Rapid).copied().collect());
    if p.tab_count > 0 {
        path.moves.retain(|m| m.kind != MoveKind::Rapid);
    }
    let _ = elevate_rapid_links(&mut path, avoid, None, AVOID_PAD);
    path.moves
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
    use crate::geometry::Triangle;
    use camcraft_sim::verify::{AvoidItem, Cutter, ToolGeom};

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

    /// One item for each `(low corner, high corner)`: an upright box, as its
    /// lid's two facets and its four upright edges. The tool has a radius
    /// of 3 mm and a holder of 14 mm from 70 mm up.
    fn spec(boxes: &[([f64; 3], [f64; 3])]) -> AvoidSpec {
        let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 40.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 };
        let items = boxes.iter().map(|&(lo, hi)| {
            let at = |x: f64, y: f64| Point3::new(x, y, hi[2]);
            let c = [at(lo[0], lo[1]), at(hi[0], lo[1]), at(hi[0], hi[1]), at(lo[0], hi[1])];
            let tris = vec![Triangle::new(c[0], c[1], c[2]), Triangle::new(c[0], c[2], c[3])];
            AvoidItem { label: "item".into(), tris, edges: c.iter().map(|p| ([p.x, p.y, lo[2]], [p.x, p.y, p.z])).collect() }
        });
        AvoidSpec { items: items.collect(), cutter: Cutter::flat(&tool), clearance: 0.5 }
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
        fly_flat(&mut b, &at, &params(), &spec(&[]), &mut notes);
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
        fly_flat(&mut b, &at, &params(), &spec(&[]), &mut Vec::new());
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
        fly_flat(&mut b, &at, &params(), &spec(&[]), &mut Vec::new());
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
        fly_flat(&mut b, &at, &params(), &spec(&[]), &mut Vec::new());
        assert_eq!((b.moves_len(), &b.moves()[..=k]), (before.len() + 2, &before[..=k]));
        assert_eq!([b.moves()[k + 1].to, b.moves()[k + 2].to], [Point3::new(-5.0, 8.0, -4.0), Point3::new(5.0, 8.0, -4.0)]);
    }

    /// An item under the far side of the orbit of a pass, its top at Z-5: a
    /// flat turn is 1 mm over it, where main's sloped helix is 2.4 mm.
    const LOW: ([f64; 3], [f64; 3]) = ([-6.0, -1.0, -30.0], [-4.0, 1.0, -5.0]);

    /// Main's path is 0.5 mm beside a second item, nearer than the turn is
    /// to the first one. The turn comes nearer to the first one all the same.
    #[test]
    fn a_turn_nearer_to_an_item_than_main_is_left_out_and_says_nothing() {
        for items in [vec![LOW], vec![([15.5, -1.0, -30.0], [18.0, 1.0, 2.0]), LOW]] {
            let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
            let (before, mut notes) = (b.moves().to_vec(), Vec::new());
            fly_flat(&mut b, &at, &params(), &spec(&items), &mut notes);
            assert_eq!((at.len(), b.moves(), notes.len()), (1, &before[..], 0), "{items:?}");
        }
    }

    /// The holder's face is 1 mm over the first item on the turn, and 2 mm on
    /// the helix. The second item is only beside the flutes.
    #[test]
    fn a_turn_whose_holder_comes_nearer_to_an_item_is_left_out() {
        for (top, turns) in [(65.0, 0), (30.0, 1)] {
            let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
            let before = b.moves_len();
            fly_flat(&mut b, &at, &params(), &spec(&[([-16.0, -1.0, 20.0], [-14.0, 1.0, top])]), &mut Vec::new());
            assert_eq!(b.moves_len(), before + 2 * turns, "an item up to Z{top}");
        }
    }

    /// The turn is 1 mm over the item where the helix was higher. But main
    /// feeds over that same item 1 mm above it on its way out, so the turn
    /// makes nothing worse. The second item lies far from the turn, and main
    /// comes to 0.5 mm of it.
    #[test]
    fn a_turn_stays_where_main_comes_as_near_to_the_item_elsewhere() {
        let near = ([-1.0, 4.0, -30.0], [10.0, 6.0, -5.0]);
        let (mut b, at) = path(&[(0.0, -4.0, Point2::new(7.0, 5.0))]);
        b.push(MoveKind::Feed, Point3::new(12.0, 5.0, -4.0), Some(200.0));
        let before = b.moves_len();
        fly_flat(&mut b, &at, &params(), &spec(&[near, ([15.5, 4.0, -30.0], [18.0, 6.0, 2.0])]), &mut Vec::new());
        assert_eq!((at.len(), b.moves_len()), (1, before + 2));
    }

    /// Main's path flies over the item at `z` after its cut, or from a place
    /// over it before its first cut. How many turns stay?
    fn beside_a_flight(z: f64, before: bool, tabs: u32) -> usize {
        let mut b = PathBuilder::new(Point3::new(-5.0, 0.0, if before { z } else { 15.0 }));
        let at = Vec::from_iter(pass(&mut b, 0.0, (0.0, -4.0), OUT));
        if !before {
            b.push(MoveKind::Rapid, Point3::new(12.0, 0.0, z), None);
            b.push(MoveKind::Rapid, Point3::new(-12.0, 0.0, z), None);
        }
        let moves = b.moves_len();
        fly_flat(&mut b, &at, &ContourParams { tab_count: tabs, ..params() }, &spec(&[LOW]), &mut Vec::new());
        (b.moves_len() - moves) / 2
    }

    /// The turn is 1 mm over the item. A flight 0.8 mm over it stays as it
    /// is. One 0.3 mm over it is raised later to 1.02 mm, and with tabs each
    /// flight can be raised. The way to the first cut is no part of the post.
    #[test]
    fn a_turn_is_compared_with_the_flights_that_main_posts() {
        assert_eq!(beside_a_flight(-4.2, false, 0), 1, "0.8 mm over the item");
        assert_eq!(beside_a_flight(-4.7, false, 0), 0, "raised to 1.02 mm over it");
        assert_eq!(beside_a_flight(-4.2, false, 3), 0, "with tabs");
        assert_eq!(beside_a_flight(-4.2, true, 0), 0, "before the first cut");
    }

    #[test]
    fn a_turn_is_left_out_where_a_gap_cannot_be_read() {
        let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
        let before = b.moves_len();
        fly_flat(&mut b, &at, &params(), &spec(&[([30.0, 0.0, -30.0], [31.0, 1.0, f64::NAN])]), &mut Vec::new());
        assert_eq!((at.len(), b.moves_len()), (1, before));
    }

    /// The pose said after the landing is not the one the helix holds, so
    /// the builder refuses the turn: the path stays, and the notes say it.
    #[test]
    fn a_turn_the_builder_refuses_leaves_the_path_and_is_said() {
        let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
        let (before, mut notes) = (b.moves().to_vec(), Vec::new());
        b.set_axis(Some([0.0, 0.0, 1.0]));
        fly_flat(&mut b, &at, &params(), &spec(&[]), &mut notes);
        assert_eq!(b.moves(), &before[..]);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("the flat turn of the helix onto Z -4.000 at (5.000, 0.000) could not go in"), "{}", notes[0]);
    }
}
