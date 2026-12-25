//! #8647: the bore side's traverse over the carried core. Where no chord
//! cut the core away, a lower level's traverse to its lead-in rises over
//! the stock's top plus the plunge height first (`over_core`), crosses
//! there, and the arm comes down on the lead-in's start.
//! Provenance: our own law (a rapid stays over the stock it crosses); no
//! vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arcs::Seg;
use super::contour_bore::{BoreStep, bore_entry};
use super::contour_entry::{Engage, OpenedArc};
use super::contour_wall_ramp::zig_segs_onto;

/// The plane a lower level's traverse to its lead-in crosses the bore's
/// core at (#8647): the bore side cuts only its ring, so where no chord
/// cut the core away it stands at the stock's top (`entry_top`, the
/// carried stock's where one is stated). The traverse runs at that
/// top plus the plunge height, never above the clearance plane, and never
/// under the level link's plane `tz`. This is #8496's `hop`:
/// `Approach::validate` refuses a negative plunge height, so the
/// `.max(0.0)` changes nothing on a valid input and only guards a caller
/// that skips that check. On the path's first engagement `tz` is the
/// clearance plane, so it stands. A ring after another one at its level
/// crosses at it too (`contour_step::engage_level`).
pub(super) fn over_core(p: &super::ContourParams, tz: f64) -> f64 {
    tz.max((p.entry_top() + p.links.approach.plunge_height.max(0.0)).min(p.clearance_z))
}

/// The Ramp arm's zig-zag on a lower level (`contour_bore::bore_entry`):
/// where `hop` stands over the tool and the lead-in's start is elsewhere,
/// the tool rises straight up to `hop` first and the zig-zag traverses
/// there; elsewhere it traverses at `tz`. Nothing is posted where the
/// zig-zag does not fit.
#[allow(clippy::too_many_arguments)]
pub(super) fn zig_over_core(
    b: &mut PathBuilder,
    hop: f64,
    e2: Point2,
    lead: &[Seg],
    walk: &[Seg],
    leg: Point2,
    tz: f64,
    zf: f64,
    z: f64,
    angle: f64,
    max_len: f64,
    tol: f64,
    fd: f64,
) -> bool {
    let cur = b.at();
    if hop > cur.z && (leg.x != e2.x || leg.y != e2.y) {
        let mut t = b.clone();
        t.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, hop), None);
        let ok = zig_segs_onto(&mut t, e2, lead, walk, leg, hop, zf, z, angle, max_len, tol, fd);
        if ok {
            *b = t;
        }
        ok
    } else {
        zig_segs_onto(b, e2, lead, walk, leg, tz, zf, z, angle, max_len, tol, fd)
    }
}

/// The bore side's arm after a ring-to-ring traverse that crossed the core
/// at `s.tz`, over the level link's plane `s.link_tz` (#8647). The arm
/// starts from the crossing plane, so a helix orbit, an arc lead or a
/// substituted dive that starts off the lead-in's start traverses on over
/// the core instead of coming down across it in one diagonal rapid. The
/// arm's own start plane rises with it, and a longer drop may no longer
/// fit: where the arm from the crossing plane states a note that the arm
/// from the link's plane does not (a substituted dive, a refusal), the
/// arm keeps the link's plane, as before.
pub(super) fn bore_entry_over(
    b: &mut PathBuilder,
    eng: &Engage,
    s: &BoreStep,
    lead: &[Seg],
    walk: &[Seg],
    arc_opened: &mut Option<OpenedArc>,
    zigged: &mut bool,
) -> Option<Point2> {
    if s.tz <= s.link_tz {
        return bore_entry(b, eng, s, lead, walk, arc_opened, zigged);
    }
    let n = b.notes().len();
    let attempt = |s: &BoreStep| {
        let (mut t, mut arc, mut zig) = (b.clone(), *arc_opened, *zigged);
        let link = bore_entry(&mut t, eng, s, lead, walk, &mut arc, &mut zig);
        (t, arc, zig, link)
    };
    let high = attempt(s);
    let low = attempt(&BoreStep { tz: s.link_tz, ..*s });
    let quiet = high.0.notes()[n..].iter().all(|m| low.0.notes()[n..].contains(m));
    let (t, arc, zig, link) = if quiet { high } else { low };
    (*b, *arc_opened, *zigged) = (t, arc, zig);
    link
}
