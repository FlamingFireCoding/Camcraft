//! #8658: the flat turn that an extra pass of a helix ends on, beside a
//! "Do not touch" item. Split from `contour_avoid_start` (the 400-line law).
//! Provenance: our own plunge law for the orbit of `entry::helix_about`; no
//! vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder, lattice};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::super::contour_entry::say;

/// #8658: the helix of a pass lands on its plane `z` with no flat turn, so
/// the floor under its orbit slopes up toward the plane above. The next
/// level's helix can start lower on that orbit (the fed stand-in of
/// `start_plane`), and then it cuts under the slope deeper than a stepdown.
/// Thus the orbit is flown once more, flat at `z` and in the helix's own
/// sense, right where the helix lands: the moves the pass posted after
/// the landing (a link to the lead-in, the leads, the walk) follow it as
/// they were, so the tool never flies back over the part to the orbit.
/// Nothing is posted where the pass flew no helix onto `z`; a turn the
/// builder refuses is said in `notes`, never dropped silently.
pub(super) fn flat_turn(b: &mut PathBuilder, n0: usize, z: f64, notes: &mut Vec<String>) {
    let new = b.moves().get(n0..).unwrap_or_default();
    let landed = new.iter().enumerate().rev().find_map(|(k, m)| {
        let arc = m.arc.filter(|a| a.plane.is_xy() && m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.z == z)?;
        Some((n0 + k, Point2::new(m.to.x, m.to.y), arc, m.feed))
    });
    let Some((k, d, arc, feed)) = landed else {
        return;
    };
    let far = Point2::new(lattice(2.0 * arc.center.x - d.x), lattice(2.0 * arc.center.y - d.y));
    let mut trial = b.clone();
    let went = trial.splice_after(k, |b| {
        b.push_arc(MoveKind::Feed, Point3::new(far.x, far.y, z), feed, arc.center, arc.ccw);
        b.push_arc(MoveKind::Feed, Point3::new(d.x, d.y, z), feed, arc.center, arc.ccw);
    });
    if !went {
        say(notes, format!("entry: the flat turn of the helix onto Z {z:.3} at ({:.3}, {:.3}) could not go in where the helix lands - that level's floor under the orbit may slope", d.x, d.y));
    } else if !crosses(trial.moves(), k + 1) {
        *b = trial;
    }
}

/// #8807: whether the flat turn at moves `t` and `t + 1` crosses another
/// feed by law (a). Two flat feeds at one Z can cross where the sloped
/// helix of main only grazed the plane: a link, a lead or a ring of this
/// pass or of a level before at `z` through the orbit's circle. Such a
/// turn is not posted, so the pass keeps main's helix and the path holds
/// no crossing main does not. Only the moves posted so far are read: a
/// later pass steps below the planes before it, and the probe of #8807
/// found none that comes back to `z`.
fn crosses(moves: &[Move], t: usize) -> bool {
    let path = crate::cl::Toolpath::new(moves.to_vec());
    let ours = |i: usize| i == t || i == t + 1;
    crate::verify::crossed_pairs(&path, super::super::arcs::ARC_FIT_TOL).iter().any(|&[i, j]| ours(i) || ours(j))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::helix_about;

    /// One turn of a helix, radius 5 mm about the origin, from Z0 onto Z-4,
    /// then the pass's link away from the orbit.
    fn pass() -> PathBuilder {
        let start = Point2::new(5.0, 0.0);
        let mut b = PathBuilder::new(Point3::new(5.0, 0.0, 0.0));
        helix_about(&mut b, start, Point2::new(0.0, 0.0), 0.0, -4.0, 1.0, 200.0, true);
        b.push(MoveKind::Feed, Point3::new(12.0, 0.0, -4.0), Some(200.0));
        b
    }

    #[test]
    fn a_turn_the_builder_takes_goes_in_at_the_landing_and_says_nothing() {
        let (mut b, mut notes) = (pass(), Vec::new());
        flat_turn(&mut b, 0, -4.0, &mut notes);
        assert_eq!((b.moves_len(), notes.len()), (5, 0));
        let landing = Point3::new(5.0, 0.0, -4.0);
        assert_eq!((b.moves()[1].to, b.moves()[3].to), (landing, landing));
        assert_eq!(b.moves()[2].to, Point3::new(-5.0, 0.0, -4.0));
    }

    /// The pose said after the landing is not the one the helix holds, so
    /// the builder refuses the turn: the path stays, and the notes say it.
    #[test]
    fn a_turn_the_builder_refuses_leaves_the_path_and_is_said() {
        let (mut b, mut notes) = (pass(), Vec::new());
        let before = b.moves().to_vec();
        b.set_axis(Some([0.0, 0.0, 1.0]));
        flat_turn(&mut b, 0, -4.0, &mut notes);
        assert_eq!(b.moves(), &before[..]);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("the flat turn of the helix onto Z -4.000 at (5.000, 0.000) could not go in"), "{}", notes[0]);
    }
}
