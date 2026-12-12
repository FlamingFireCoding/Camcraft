//! The plasma path rules under control compensation (#5054). Under
//! G41/G42 the post writes the programmed part contour, not the kerf
//! path the computer walked, so the rules are read where the control is
//! told to go: the corners are the part contour's own vertices, and the
//! distances (before and after a corner, before the cut end, an action
//! point's length) run along the part contour. The programmed contour is
//! split at the rule boundaries and each piece takes its feed factor;
//! each boundary is carried to the kerf path at the point the control's
//! offset puts the torch there, the kerf path is split there with the
//! same marks, and each programmed move is anchored to the last kerf
//! move of its stretch, so the post places the THC lock and the signal
//! records between the right programmed moves.
//!
//! Two laws keep the control able to offset what it is given:
//! - the engage (G41/G42) and cancel (G40) blocks are never split - a
//!   rule stretch that reaches into one covers it whole (the stretch
//!   grows, never shrinks), and the notes say so;
//! - a boundary whose offset does not fall on the kerf path (inside the
//!   corner of a part contour where the offset runs past the point, an
//!   inside corner closer than the kerf radius) is refused by name: the
//!   control would be given a block it offsets to nothing.
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 (the offset stands on
//! the left or right of the programmed path, normal to its travel; an
//! inside corner is cut at the meeting of the two offset edges); the
//! rules themselves are `crate::sheet::rules` (LinuxCNC Plasma Primer,
//! SheetCam plasma manual, behaviour only). Our own code.

use crate::cl::{CompSide, Move, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::sheet::lead::{push_piece, Piece};
use crate::sheet::nest::Contour;
use crate::sheet::rules_apply::{piece_len, split, Interval, Marked, Stretch};
use crate::sheet::Voice;

use super::emit::Plan;
use super::path_rules::Planned;
use super::{PlasmaParams, KERF_TOL};

/// A boundary closer than this to another (mm) is the same boundary.
const EPS: f64 = 1e-3;

/// One compensated contour's marks: the programmed pieces with their
/// marks, and the stretch (segment) of each programmed and kerf piece.
pub(super) struct CompMarks {
    prog: Vec<Marked>,
    prog_seg: Vec<usize>,
    centre_seg: Vec<usize>,
}

/// Does the rule set read the programmed contour of `plan`?
fn ruled(plan: &Plan, p: &PlasmaParams) -> bool {
    plan.comp.is_some() && !p.rules.is_empty()
}

/// What the rules read of `plan`: under G41/G42 (with a rule) the
/// programmed contour - the engage, the part contour, the cancel - and
/// the part contour's lap; otherwise the kerf path, as before.
pub(super) fn planned<'a>(id: u32, plan: &'a Plan, c: &'a Contour, p: &PlasmaParams) -> Planned<'a> {
    let mut q = Planned {
        id,
        pierce: plan.pierce,
        lit: &plan.lit,
        n_in: plan.n_in,
        n_out: plan.n_out,
        small: plan.small.is_some(),
        lap: plan.lap,
        contour: plan.under.as_ref().unwrap_or(c),
        detours: &plan.detours,
    };
    if let Some((_, prog)) = plan.comp.as_ref().filter(|_| ruled(plan, p)) {
        let n = c.pts.len();
        q.lit = prog;
        (q.n_in, q.n_out) = (1, 1);
        q.lap = (0..n).map(|i| crate::sheet::ring::dist(c.pts[i], c.pts[(i + 1) % n])).sum();
    }
    q
}

fn ends(start: Point2, pieces: &[Marked]) -> Vec<f64> {
    let mut at = start;
    let mut s = 0.0;
    pieces
        .iter()
        .map(|m| {
            s += piece_len(at, m.piece);
            at = m.piece.to();
            s
        })
        .collect()
}

fn same(a: &Marked, b: &Marked) -> bool {
    a.feed == b.feed && a.thc == b.thc && a.signals == b.signals
}

/// Merge the pieces `range` of the straight engage or cancel block back
/// into one, with the slowest feed, the lock and every signal of them.
fn whole(ms: &mut Vec<Marked>, range: std::ops::Range<usize>) -> bool {
    if range.len() < 2 {
        return false;
    }
    let mut one = ms[range.start].clone();
    for m in &ms[range.clone()] {
        one.feed = one.feed.min(m.feed);
        one.thc |= m.thc;
        one.signals.extend(m.signals.iter().cloned());
    }
    one.signals.sort();
    one.signals.dedup();
    one.piece = Piece::Line(ms[range.end - 1].piece.to());
    ms.splice(range, [one]);
    true
}

/// The unit tangent at the end of `q` (from `from`).
fn tangent(from: Point2, q: Piece) -> Option<Point2> {
    let (x, y) = match q {
        Piece::Line(to) => (to.x - from.x, to.y - from.y),
        Piece::Arc { to, center, ccw } => {
            let (rx, ry) = (to.x - center.x, to.y - center.y);
            if ccw { (-ry, rx) } else { (ry, -rx) }
        }
    };
    let l = x.hypot(y);
    (l > 1e-12).then(|| Point2::new(x / l, y / l))
}

fn offset(b: Point2, t: Point2, side: CompSide, r: f64) -> Point2 {
    let (nx, ny) = match side {
        CompSide::Left => (-t.y, t.x),
        CompSide::Right => (t.y, -t.x),
    };
    Point2::new(b.x + r * nx, b.y + r * ny)
}

/// Where two offset edges meet at a vertex (an inside corner).
fn meet(b: Point2, t1: Point2, t2: Point2, side: CompSide, r: f64) -> Option<Point2> {
    let (p1, p2) = (offset(b, t1, side, r), offset(b, t2, side, r));
    let den = t1.x * t2.y - t1.y * t2.x;
    if den.abs() < 1e-9 {
        return None;
    }
    let s = ((p2.x - p1.x) * t2.y - (p2.y - p1.y) * t2.x) / den;
    Some(Point2::new(p1.x + s * t1.x, p1.y + s * t1.y))
}

/// Split each compensated contour's kerf path at the programmed
/// contour's rule boundaries. `marked` holds, for a compensated contour
/// with a rule, the programmed pieces [`planned`] handed the rules; it
/// comes back with the kerf pieces, and the programmed marks beside.
pub(super) fn carry(
    plans: &[(u32, &Plan)],
    marked: &mut [Vec<Marked>],
    p: &PlasmaParams,
    notes: &mut Vec<String>,
) -> Result<Vec<Option<CompMarks>>, GenError> {
    let mut out = Vec::with_capacity(plans.len());
    for ((id, plan), ms) in plans.iter().zip(marked.iter_mut()) {
        match plan.comp.as_ref().filter(|_| ruled(plan, p)) {
            Some((side, _)) => {
                let (centre, cm) = carry_one(*id, plan, std::mem::take(ms), *side, p, notes)?;
                *ms = centre;
                out.push(Some(cm));
            }
            None => out.push(None),
        }
    }
    Ok(out)
}

fn carry_one(
    id: u32,
    plan: &Plan,
    mut prog: Vec<Marked>,
    side: CompSide,
    p: &PlasmaParams,
    notes: &mut Vec<String>,
) -> Result<(Vec<Marked>, CompMarks), GenError> {
    let r = p.kerf * 0.5;
    let refuse = |at: Point2, why: &str| {
        Voice::PLASMA.invalid(format!(
            "contour C{id}: under control compensation (G41/G42) a path rule stretch starts or ends at X{:.3} Y{:.3} on the part contour, {why} - change the rule's distances or the action point there, or compensate in the computer",
            at.x, at.y
        ))
    };
    // The engage and cancel blocks stay whole (they carry G41/G42 and
    // G40): the pieces that end inside one are merged back into it.
    let orig = plan.comp.as_ref().map_or(&[][..], |c| c.1.as_slice());
    let (Some(engage), [.., c0, c1]) = (orig.first(), orig) else {
        return Err(refuse(plan.pierce, "on a contour with no programmed contour"));
    };
    let x_in = crate::sheet::ring::dist(plan.pierce, engage.to());
    let x_out = ends(plan.pierce, &prog).last().copied().unwrap_or(0.0) - crate::sheet::ring::dist(c0.to(), c1.to());
    let end_in = ends(plan.pierce, &prog).iter().take_while(|s| **s <= x_in + EPS).count();
    if whole(&mut prog, 0..end_in) {
        notes.push(format!("plasma: contour C{id} - a path rule stretch reaches into the G41/G42 engage block, so it covers the whole lead-in"));
    }
    let cancel_from = ends(plan.pierce, &prog).iter().take_while(|s| **s <= x_out + EPS).count();
    let n = prog.len();
    if whole(&mut prog, cancel_from..n) {
        notes.push(format!("plasma: contour C{id} - a path rule stretch reaches into the G40 cancel block, so it covers the whole lead-out"));
    }
    let lens = ends(plan.pierce, &prog);
    // The stretches: runs of programmed pieces with the same marks.
    let mut prog_seg = Vec::with_capacity(prog.len());
    let mut seg = 0usize;
    for k in 0..prog.len() {
        if k > 0 && !same(&prog[k - 1], &prog[k]) {
            seg += 1;
        }
        prog_seg.push(seg);
    }
    // The kerf path, and where its ride starts and ends.
    let c_lens: Vec<f64> = {
        let mut at = plan.pierce;
        plan.lit
            .iter()
            .map(|q| {
                let l = piece_len(at, *q);
                at = q.to();
                l
            })
            .collect()
    };
    let c_total: f64 = c_lens.iter().sum();
    let r0: f64 = c_lens.iter().take(plan.n_in).sum();
    let r1 = c_total - c_lens.iter().rev().take(plan.n_out).sum::<f64>();
    let st = Stretch {
        start: plan.pierce,
        pieces: &plan.lit,
        ride: (r0, r1),
        small: false,
        nominal: &[],
        closed: true,
        lap: plan.lap,
        detours: Vec::new(),
    };
    // Each stretch's end on the kerf path.
    let mut ys: Vec<f64> = Vec::new();
    let mut lo: f64 = 0.0;
    for k in 0..prog.len().saturating_sub(1) {
        if prog_seg[k] == prog_seg[k + 1] {
            continue;
        }
        let x = lens[k];
        let b = prog[k].piece.to();
        let y = if (x - x_in).abs() <= EPS {
            r0
        } else if (x - x_out).abs() <= EPS {
            r1
        } else {
            let from = if k == 0 { plan.pierce } else { prog[k - 1].piece.to() };
            let t1 = tangent(from, prog[k].piece).ok_or_else(|| refuse(b, "at a piece of no length"))?;
            let t2 = tangent(b, prog[k + 1].piece).filter(|_| matches!(prog[k + 1].piece, Piece::Line(_)));
            // The offset of the point (a straight edge, or the end of
            // the edge into an outside corner), else the meeting of the
            // two offset edges (an inside corner's vertex).
            let tries = [Some(offset(b, t1, side, r)), t2.and_then(|t2| meet(b, t1, t2, side, r))];
            let found = tries.into_iter().flatten().find_map(|c| st.project(c, (lo.max(r0), r1)).filter(|(_, d)| *d <= KERF_TOL));
            found.map(|(y, _)| y).ok_or_else(|| refuse(b, "where the control's offset of the part contour does not pass (an inside corner closer than the kerf radius)"))?
        };
        if y <= lo + EPS || y >= c_total - EPS {
            return Err(refuse(b, "a stretch the kerf path runs over in less than a micron"));
        }
        ys.push(y);
        lo = y;
    }
    ys.push(c_total);
    // The kerf path, split at those ends and marked the same.
    let mut ivs = Vec::new();
    let mut from = 0.0;
    for (j, to) in ys.iter().enumerate() {
        let Some(m) = prog_seg.iter().position(|s| *s == j).and_then(|k| prog.get(k)) else { continue };
        ivs.push(Interval { from, to: *to, feed: m.feed, thc: m.thc, signal: None });
        for s in &m.signals {
            ivs.push(Interval { from, to: *to, feed: 1.0, thc: false, signal: Some(s.clone()) });
        }
        from = *to;
    }
    let centre = split(&st, &ivs);
    let mid_of = ends(plan.pierce, &centre);
    let mut at = 0.0;
    let centre_seg = mid_of
        .iter()
        .map(|e| {
            let mid = (at + e) * 0.5;
            at = *e;
            ys.iter().position(|y| mid <= *y).unwrap_or(ys.len() - 1)
        })
        .collect();
    Ok((centre, CompMarks { prog, prog_seg, centre_seg }))
}

/// The programmed moves of one compensated contour, from `pierce` at the
/// cut plane, and their anchors: `laid` pairs each kerf piece laid with
/// the moves `[first, end)` it laid down. With no marks (no rule) the
/// moves ride `feed` and the anchors are the old law (empty).
pub(super) fn programmed(
    pierce: Point2,
    prog: &[Piece],
    marks: Option<&CompMarks>,
    laid: &[(usize, usize)],
    p: &PlasmaParams,
    feed: Option<f64>,
) -> Result<(Vec<Move>, Vec<usize>), GenError> {
    let mut pb = PathBuilder::new(Point3::new(pierce.x, pierce.y, p.cut_z));
    let Some(m) = marks else {
        for q in prog {
            push_piece(&mut pb, *q, p.cut_z, feed, None);
        }
        return Ok((pb.finish().moves, Vec::new()));
    };
    // The last kerf move of each stretch.
    let mut last: Vec<Option<usize>> = vec![None; m.prog_seg.last().map_or(0, |s| s + 1)];
    for (&(first, end), s) in laid.iter().zip(&m.centre_seg) {
        if end > first
            && let Some(slot) = last.get_mut(*s)
        {
            *slot = Some(slot.map_or(end - 1, |v: usize| v.max(end - 1)));
        }
    }
    let mut anchors = Vec::new();
    for (q, s) in m.prog.iter().zip(&m.prog_seg) {
        let Some(a) = last.get(*s).copied().flatten() else {
            return Err(Voice::PLASMA.invalid(
                "a path rule stretch under control compensation (G41/G42) lays no move on the kerf path - refused".into(),
            ));
        };
        let before = pb.moves_len();
        push_piece(&mut pb, q.piece, p.cut_z, p.feed.map(|f| f * q.feed), None);
        anchors.extend(std::iter::repeat_n(a, pb.moves_len() - before));
    }
    Ok((pb.finish().moves, anchors))
}

#[cfg(test)]
#[path = "comp_rules_tests.rs"]
mod tests;
