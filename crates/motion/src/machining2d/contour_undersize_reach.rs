//! #8172: an undersize wall (a negative stock to leave) on PICKED rings or
//! runs of a part cuts the picked wall only. The depth ladder and the
//! open-run clearance hold the tool `r + leave` off every wall they read,
//! so alone they would let the undersize cut any other wall of the part
//! within the tool's reach as well - a wall that was never picked, and
//! that the gouge check (which grants the undersize to every wall) does
//! not see. Main refused every negative stock on a model source; here the
//! tool must still stay its full radius off all part material except the
//! picked wall's own skin (the material within the undersize of the picked
//! rings and runs). Anything else within reach is refused by name, at any
//! height the path goes, the same pick at 0 mm empty or not.
//!
//! Provenance: our own region law (2D disc sweeps, polygon booleans and
//! the part's overhead section); no vendor source.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::geometry::slice::{SliceError, material_overhead_of};
use crate::geometry::{Point3, Triangle};

use super::face::GenError;

/// How far the cutter may graze a wall that is not picked: a reach within
/// this of the tool radius is no cut (float and chord noise).
const GRAZE: f64 = 0.002;
/// The picked wall's skin beyond the undersize: polygon flattening of the
/// rings and of the disc sweeps.
const SKIN_SLACK: f64 = 0.01;
/// A cut smaller than this (mm^2) is flattening noise.
const CUT_AREA: f64 = 1e-4;
/// Chord sagitta for arcs, mm.
const CHORD: f64 = 0.002;
/// A sloped move is read in pieces no taller than this, each at its own
/// lowest height.
const PIECE_RISE: f64 = 0.25;

/// The picked wall's skin: the material within the undersize `under` of the
/// picked `paths` (closed rings repeat their first point).
fn skin(paths: &[Vec<Point2>], under: f64) -> Result<Region, GenError> {
    Ok(Region::sweep(paths, under + SKIN_SLACK)?)
}

fn refused(leave: f64, r: f64, z: f64, cut: &Region, near: Point2) -> GenError {
    // A corner of the largest piece cut: a point of the cut itself, never
    // the middle of a box around two separate cuts.
    let at = cut.loops().iter().max_by(|a, b| a.area().total_cmp(&b.area())).and_then(|l| l.points().first().copied());
    let Point2 { x, y } = at.unwrap_or(near);
    GenError::invalid_at(
        format!(
            "undersize wall: at stock_to_leave {leave} mm the tool would cut the part beyond the picked wall at Z {z:.3} \
             near ({x:.3}, {y:.3}) - an undersize cuts the picked wall only, and the tool must stay its radius {r} mm off \
             every other wall; set stock_to_leave to 0 or more, pick that wall too, or use a smaller tool"
        ),
        Point3::new(x, y, z),
    )
}

/// The open run's clearance at an undersize: the tool swept along `ride`
/// (radius `r`) must not reach material at any of `levels` beyond the
/// run's own skin. Nothing is read at 0 or more.
pub(super) fn open_run_beyond_pick(run: &[Point2], ride: &[Point2], r: f64, leave: f64, levels: &[(f64, Region)]) -> Result<(), GenError> {
    if leave.is_nan() || leave >= 0.0 || r <= GRAZE || levels.is_empty() {
        return Ok(());
    }
    let skin = skin(&[run.to_vec()], -leave)?;
    let tool = Region::sweep(&[ride.to_vec()], r - GRAZE)?;
    for (z, region) in levels {
        let cut = tool.intersect(region)?.difference(&skin)?;
        if cut.area() > CUT_AREA {
            return Err(refused(leave, r, *z, &cut, ride[0]));
        }
    }
    Ok(())
}

fn from_slice(e: SliceError) -> GenError {
    match e {
        SliceError::Geo(g) => GenError::Geo(g),
        e @ (SliceError::Open { .. } | SliceError::NonManifold { .. }) => GenError::Model(e.to_string()),
        other => GenError::Invalid(other.to_string()),
    }
}

/// The whole generated `path` of picked `rings` (closed) and `runs` (open)
/// on the part `facets` at the negative stock `leave`, tool radius `r`:
/// every move, at every height it goes, holds the tool's column (radius
/// `r`, from its tip up) clear of all part material above that height but
/// the picked wall's skin. Leads, links, ramps, rapids and every finish
/// band are read with the rings. `Ok` at 0 or more without a read.
pub fn undersize_pick_refusal(
    path: &Toolpath,
    rings: &[Vec<Point2>],
    runs: &[Vec<Point2>],
    facets: &[Triangle],
    bodies: &[Range<usize>],
    r: f64,
    leave: f64,
) -> Result<(), GenError> {
    beyond(path, (rings, runs), (facets, bodies), r, leave, refused)
}

/// #8172: a whole-model `path` at the negative stock `leave` holds its
/// tool (radius `r`) clear of the kept or neighbour part `facets` at every
/// height it goes: every wall of the source is its own, none of theirs.
pub fn undersize_whole_refusal(path: &Toolpath, facets: &[Triangle], r: f64, leave: f64) -> Result<(), GenError> {
    beyond(path, (&[], &[]), (facets, &[]), r, leave, |leave, r, z, cut, near| {
        let at = cut.loops().iter().max_by(|a, b| a.area().total_cmp(&b.area())).and_then(|l| l.points().first().copied());
        let Point2 { x, y } = at.unwrap_or(near);
        GenError::invalid_at(
            format!(
                "undersize wall: at stock_to_leave {leave} mm the whole-model contour would cut another part at Z {z:.3} near \
                 ({x:.3}, {y:.3}) - an undersize cuts the source's own walls only, and the tool must stay its radius {r} mm off \
                 every kept or neighbour part; set stock_to_leave to 0 or more, or keep the other part out of the Boundary"
            ),
            Point3::new(x, y, z),
        )
    })
}

type Refuse = fn(f64, f64, f64, &Region, Point2) -> GenError;

fn beyond(
    path: &Toolpath,
    (rings, runs): (&[Vec<Point2>], &[Vec<Point2>]),
    (facets, bodies): (&[Triangle], &[Range<usize>]),
    r: f64,
    leave: f64,
    refused: Refuse,
) -> Result<(), GenError> {
    if leave.is_nan() || leave >= 0.0 || facets.is_empty() || r <= GRAZE {
        return Ok(());
    }
    let mut picked: Vec<Vec<Point2>> = Vec::with_capacity(rings.len() + runs.len());
    for ring in rings {
        let mut closed = ring.clone();
        if let (Some(&a), Some(&b)) = (ring.first(), ring.last())
            && (a.x != b.x || a.y != b.y)
        {
            closed.push(a);
        }
        picked.push(closed);
    }
    picked.extend(runs.iter().cloned());
    let skin = skin(&picked, -leave)?;
    let top = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    // Every piece of travel by the height its column starts at.
    let mut at: BTreeMap<u64, (f64, Vec<Vec<Point2>>)> = BTreeMap::new();
    for m in &path.moves {
        if !(m.from.is_finite() && m.to.is_finite()) {
            continue; // the NonFinite law owns it
        }
        for (a, b) in m.segments3(CHORD) {
            if a.z.min(b.z) >= top {
                continue; // over the part: no material above it
            }
            // A plumb piece's column from its lowest point holds all of it.
            let plumb = (b.x - a.x).hypot(b.y - a.y) <= 1e-9;
            let n = if plumb { 1 } else { (((a.z - b.z).abs() / PIECE_RISE).ceil() as usize).clamp(1, 4096) };
            for k in 0..n {
                let (s, t) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                let p = |f: f64| Point3::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f);
                let (p, q) = (p(s), p(t));
                let z = p.z.min(q.z);
                at.entry(z.to_bits()).or_insert_with(|| (z, Vec::new())).1.push(vec![Point2::new(p.x, p.y), Point2::new(q.x, q.y)]);
            }
        }
    }
    for (z, travel) in at.values() {
        let material = material_overhead_of(facets, bodies, *z).map_err(from_slice)?;
        if material.is_empty() {
            continue;
        }
        let tool = Region::sweep(travel, r - GRAZE)?;
        let cut = tool.intersect(&material)?.difference(&skin)?;
        if cut.area() > CUT_AREA {
            return Err(refused(leave, r, *z, &cut, travel[0][0]));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};

    /// An axis-aligned box, its faces turned out.
    fn block(lo: [f64; 3], hi: [f64; 3], f: &mut Vec<Triangle>) {
        let p = |i: usize| Point3::new([lo[0], hi[0]][i & 1], [lo[1], hi[1]][(i >> 1) & 1], [lo[2], hi[2]][(i >> 2) & 1]);
        for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            f.push(Triangle::new(p(q[0]), p(q[1]), p(q[2])));
            f.push(Triangle::new(p(q[0]), p(q[2]), p(q[3])));
        }
    }

    /// A x [-20, 0] to Z 10 (picked: its top outline) and B x [5.5, 25.5]
    /// to Z 6; a Ø6 tool at -0.3 rides x 2.7 and reaches 5.7.
    fn judge(moves: Vec<Move>) -> Result<(), GenError> {
        judge_b(5.5, moves)
    }

    /// [`judge`] with B's west wall at `bx`.
    fn judge_b(bx: f64, moves: Vec<Move>) -> Result<(), GenError> {
        let mut f = Vec::new();
        block([-20.0, -20.0, 0.0], [0.0, 20.0, 10.0], &mut f);
        block([bx, -20.0, 0.0], [bx + 20.0, 20.0, 6.0], &mut f);
        let a = vec![Point2::new(-20.0, -20.0), Point2::new(0.0, -20.0), Point2::new(0.0, 20.0), Point2::new(-20.0, 20.0)];
        let path = Toolpath { moves, ..Toolpath::default() };
        undersize_pick_refusal(&path, &[a], &[], &f, &[], 3.0, -0.3)
    }

    fn feed(from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
        Move::new(MoveKind::Feed, Point3::new(from.0, from.1, from.2), Point3::new(to.0, to.1, to.2), Some(500.0))
    }

    #[test]
    fn the_path_may_cut_the_picked_wall_only() {
        // Beside A over B's top: A's own skin only.
        assert!(judge(vec![feed((2.7, -20.0, 7.0), (2.7, 20.0, 7.0))]).is_ok());
        // Under B's top: B is cut by 0.2 mm, refused by name.
        let e = judge(vec![feed((2.7, -20.0, 3.0), (2.7, 20.0, 3.0))]).expect_err("B is cut");
        assert!(e.to_string().contains("beyond the picked wall at Z 3.000"), "{e}");
        // 0.3 mm nearer A it cuts A's wall past the undersize: refused too.
        assert!(judge(vec![feed((2.4, -20.0, 7.0), (2.4, 20.0, 7.0))]).is_err());
        // A ramp that ends 0.1 mm under B's top is read at its low end.
        assert!(judge(vec![feed((2.7, -20.0, 6.2), (2.7, 0.0, 5.9))]).is_err(), "the ramp's low piece cuts B");
        // A plunge beside B, and the same over it.
        assert!(judge(vec![feed((2.7, 0.0, 9.0), (2.7, 0.0, 4.0))]).is_err());
        assert!(judge(vec![feed((2.7, 0.0, 9.0), (2.7, 0.0, 6.5))]).is_ok());
        // A rapid is read as a feed is: low beside B, it cuts B.
        let rapid = Move::new(MoveKind::Rapid, Point3::new(2.7, -20.0, 3.0), Point3::new(2.7, 20.0, 3.0), None);
        assert!(judge(vec![rapid]).is_err(), "a low rapid beside B cuts B");
        // Nothing is read at 0 or more.
        let mut f = Vec::new();
        block([-20.0, -20.0, 0.0], [0.0, 20.0, 10.0], &mut f);
        let path = Toolpath { moves: vec![feed((0.5, -20.0, 3.0), (0.5, 20.0, 3.0))], ..Toolpath::default() };
        assert!(undersize_pick_refusal(&path, &[], &[], &f, &[], 3.0, 0.0).is_ok());
    }

    #[test]
    fn a_graze_of_two_microns_is_no_cut_and_more_is_refused() {
        // The tool reaches x 5.7 under B's top; GRAZE (0.002 mm) is no cut,
        // and a cut of 0.003 mm is refused.
        let pass = || vec![feed((2.7, -20.0, 3.0), (2.7, 20.0, 3.0))];
        for (bx, cut) in [(5.699, false), (5.697, true), (5.695, true), (5.685, true), (5.6, true)] {
            assert_eq!(judge_b(bx, pass()).is_err(), cut, "B at x {bx}");
        }
    }

    #[test]
    fn the_refusal_names_a_point_of_the_cut() {
        // Two separate cuts of B, at y -15 and y 15: the box around both
        // centres on y 0, where nothing is cut.
        let e = judge(vec![feed((2.7, -16.0, 3.0), (2.7, -14.0, 3.0)), feed((2.7, 14.0, 3.0), (2.7, 16.0, 3.0))]).expect_err("B is cut");
        let at = e.to_string();
        let near = at.split("near (").nth(1).and_then(|t| t.split(')').next()).expect("a point");
        let xy: Vec<f64> = near.split(", ").map(|v| v.parse().expect("a number")).collect();
        assert!((5.5..=5.7 + 1e-3).contains(&xy[0]), "{at}");
        assert!(xy[1].abs() >= 14.0 - 3.0 && xy[1].abs() <= 16.0 + 3.0, "{at}");
    }
}
