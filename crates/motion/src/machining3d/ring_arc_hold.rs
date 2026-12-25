//! #8881: a ring arc of the 3-D rough that the verifier would convict as
//! cut past the finish surface posts as lines. The arc fit
//! (`fit_arcs_sided`) bounds each vertex's side and each chord's bow at
//! the fit tolerance, and that tolerance is the verifier's whole gouge
//! allowance (0.01 mm). Where a ring runs along a corner of the
//! cutter-centre area seen from outside it, the arc bows out of the area
//! toward the part. At stock to leave 0 that bow (0.009 mm on the issue's
//! boss) came on top of the offset's own round join chords (up to
//! 0.005 mm inside the true offset), so the cut reached 0.0136 mm past
//! the finish surface and `verify` held the program.
//!
//! The arcs that run beside the area's edge are read by `verify` itself,
//! with the level's model, footprint and leave and the tool's true tip.
//! An arc it convicts goes back to the lines of its own vertices: the
//! points the plan proved. Every arc it clears stays, so a program that
//! verified clean before keeps each of its arcs - also the wall ring of a
//! round pocket, which always bows past its mesh's chords.
//!
//! A verdict needs the tool. The 3D Pocket lays its judged tip and flute
//! over the parameters; Multi-Axis Rough and Rotary Offset run the same
//! ladder with no tool stated, and their own verdict is the swept ball's.
//! Read as a square end, a ball's arcs were convicted of cuts it never
//! makes, so with no tool stated no arc is read and none is held.
//!
//! Provenance: our own verifier (`camcraft_sim::verify`) and the distance
//! of a segment to a circle (elementary plane geometry); no vendor
//! material consulted.

use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

use super::params::Pocket3DParams;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, Seg};

/// How near the area's edge an arc is read, in mm: twice the fit's
/// tolerance. A fitted arc stands at most about 0.015 mm off its chords,
/// and the chords lie in the area, so an arc farther than this from each
/// edge lies in the area, where the plan proved every point. A radial
/// leave of this much holds the bow by itself.
const REACH: f64 = 2.0 * ARC_FIT_TOL;

/// What the verifier reads a level's arcs against.
pub(super) struct Finish<'a> {
    facets: &'a [Triangle],
    footprint: &'a Region,
    /// Its flute is infinite where the caller states no tool.
    tool: ToolGeom,
    corner: f64,
    leave: f64,
}

impl<'a> Finish<'a> {
    pub(super) fn new(facets: &'a [Triangle], footprint: &'a Region, p: &Pocket3DParams) -> Self {
        let r = p.tool_diameter * 0.5;
        // Only the cutting edge is read: no shank and no holder.
        let tool = ToolGeom {
            radius: r,
            nose_radius: 0.0,
            flute_len: p.links.approach.tool_flute,
            shank_radius: r,
            shank_len: 0.0,
            holder_radius: r,
            holder_len: 0.0,
        };
        Self { facets, footprint, tool, corner: p.links.approach.tool_corner, leave: p.stock_to_leave }
    }

    /// `runs` (the fit of `passes`, cut at `z` in the area `center`) with
    /// every arc the verifier convicts put back as the lines of its own
    /// vertices, each counted in `held`.
    pub(super) fn hold(&self, center: &Region, passes: &[Vec<Point2>], mut runs: Vec<Vec<Seg>>, z: f64, held: &mut usize) -> Vec<Vec<Seg>> {
        if self.leave >= REACH || !self.tool.flute_len.is_finite() {
            return runs;
        }
        let bad = self.convicted(center, passes, &runs, z);
        for (i, (run, pass)) in runs.iter_mut().zip(passes).enumerate() {
            let at: Vec<usize> = bad.iter().filter(|b| b.0 == i).map(|b| b.1).collect();
            if at.is_empty() {
                continue;
            }
            match unfit(pass, run, &at) {
                Some(lines) => {
                    *held += at.len();
                    *run = lines;
                }
                // The fit does not map back onto its pass (never
                // expected): the whole pass posts as its own vertices.
                None => {
                    *held += run.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
                    *run = vec![Seg::Line(pass.get(1..).unwrap_or(&[]).to_vec())];
                }
            }
        }
        runs
    }

    /// The arcs, as (pass, segment), that the verifier convicts of
    /// cutting past the finish surface at `z`; each arc read, when it
    /// cannot judge the level.
    fn convicted(&self, center: &Region, passes: &[Vec<Point2>], runs: &[Vec<Seg>], z: f64) -> Vec<(usize, usize)> {
        let p3 = |q: Point2| Point3::new(q.x, q.y, z);
        let mut b: Option<PathBuilder> = None;
        // Each arc read: its place in the runs and its move's index.
        let mut read: Vec<((usize, usize), usize)> = Vec::new();
        for (i, (run, pass)) in runs.iter().zip(passes).enumerate() {
            let Some(&start) = pass.first() else { continue };
            let mut at = start;
            for (k, seg) in run.iter().enumerate() {
                match seg {
                    Seg::Line(qs) => at = qs.last().copied().unwrap_or(at),
                    Seg::Arc { center: c, ccw, to } => {
                        if beside_edge(center, at, *c) {
                            let b = b.get_or_insert_with(|| PathBuilder::new(p3(at)));
                            b.push(MoveKind::Rapid, p3(at), None);
                            b.push_arc(MoveKind::Feed, p3(*to), Some(1.0), *c, *ccw);
                            read.push(((i, k), b.moves().len().saturating_sub(1)));
                        }
                        at = *to;
                    }
                }
            }
        }
        let Some(b) = b else { return Vec::new() };
        let path = b.finish();
        let warns = verify(
            &path,
            &VerifyContext {
                region: self.footprint,
                model: Some(self.facets),
                tool: &self.tool,
                cutter: Some(Cutter { corner_r: self.corner, ..Cutter::flat(&self.tool) }),
                mode: Mode::Area,
                stock_top_z: z,
                clearance_z: z,
                stock_to_leave: self.leave,
                gouge_tol: ARC_FIT_TOL,
                z_tol: 1e-6,
                ..Default::default()
            },
        );
        let unjudged = |w: &Warning| matches!(w, Warning::SectionUnjudged { .. } | Warning::EnvelopeUnjudged { .. } | Warning::NonFinite { .. });
        let all = warns.iter().any(unjudged);
        let gouged = |m: usize| warns.iter().any(|w| matches!(w, Warning::Gouge { at } if *at == m));
        read.into_iter().filter(|&(_, m)| all || gouged(m)).map(|(place, _)| place).collect()
    }
}

/// Whether the circle about `c` through `on` runs within [`REACH`] of an
/// edge of `center`. A reading that is not a number is beside it.
fn beside_edge(center: &Region, on: Point2, c: Point2) -> bool {
    let off = |p: Point2| (p.x - c.x).hypot(p.y - c.y);
    let r = off(on);
    let clear = |a: Point2, b: Point2| off(a).max(off(b)) < r - REACH || seg_dist(c, a, b) > r + REACH;
    !r.is_finite()
        || center.loops().iter().any(|l| {
            let pts = l.points();
            (0..pts.len()).any(|i| !clear(pts[i], pts[(i + 1) % pts.len()]))
        })
}

/// `run` (the fit of `pass`) with the arcs at the places `bad` put back as
/// the lines of their own vertices; None when a segment does not map back
/// onto the pass (an arc ends off it, a line leaves it, or the walk stops
/// short).
fn unfit(pass: &[Point2], run: &[Seg], bad: &[usize]) -> Option<Vec<Seg>> {
    let mut out = Vec::with_capacity(run.len());
    let mut at = 0usize;
    for (k, seg) in run.iter().enumerate() {
        let from = at + 1;
        match seg {
            Seg::Arc { to, .. } => at = (from..pass.len()).find(|&j| pass[j] == *to)?,
            Seg::Line(qs) => {
                at += qs.len();
                if pass.get(from..=at)? != qs.as_slice() {
                    return None;
                }
            }
        }
        out.push(if bad.contains(&k) { Seg::Line(pass.get(from..=at)?.to_vec()) } else { seg.clone() });
    }
    (at + 1 >= pass.len()).then_some(out)
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

#[cfg(test)]
#[path = "ring_arc_hold_tests.rs"]
mod tests;
