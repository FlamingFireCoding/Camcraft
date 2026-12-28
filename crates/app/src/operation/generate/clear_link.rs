//! #8650: a 3D Pocket that is held because a straight feed crosses an arc
//! of its own level is planned a second time with those arcs known.
//!
//! The link from a dive to the pass start is proved against the points of
//! the level's passes, and the passes are walked on arcs that bow past
//! them. **The first plan is the answer** wherever the post takes it: it is
//! not asked again and not changed. Only where every finding that holds it
//! is such a crossing ([`crossed_arcs`] reads it off the finished moves) is
//! the operation made again, with its dive spots and open sides kept off
//! the arcs that were posted (`machining3d::keep_off`). The second path is
//! taken only if it is better ([`better`]): the post takes it, it brings no
//! finding and no note that the first one does not have (a note that names
//! another spot is the same note), and it leaves the same stock. Else the first one stays, with its hold.
//!
//! Provenance: our own design (the two runs of `member`, #9212, and the
//! kept decision of `shadow`, #8351).

use std::collections::HashMap;

use super::*;
use crate::cl::{Move, MoveKind};
use crate::machining2d::PocketStrategy;
use crate::machining3d::keep_off;
use crate::stock_sim::{bull_corner, simulate, Dexel, SimOp};
use crate::tools::{Tool, ToolKind};

/// Two heights (mm) nearer than this are one plane.
const SAME_PLANE: f64 = 1e-6;
/// Surfaces of the two paths nearer than this (mm) are the same stock: the verifier's own gouge tolerance.
const SAME_STOCK: f64 = GOUGE_TOL;

/// Whether the levels of `params` can be walked on arcs that their links are not proved against:
/// off the shell, on rings or on the Adaptive plan.
fn walks_arcs(params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket3D { strategy: PocketStrategy::OffsetRings | PocketStrategy::Waterline | PocketStrategy::Adaptive, shell: false, .. })
}

/// Read the world a second time for `job` and for the operation in no folder that it carries. No stock is simulated here.
pub(super) fn stage(world: &World, op: &Operation, op_name: &str, job: &mut GenJob) {
    if !walks_arcs(&op.params) {
        return;
    }
    let Ok(mut again) = crate::operation::collect_job(world, op, op_name) else { return };
    if let (Some(first), Some(second)) = (&mut job.alone, again.alone.take()) {
        first.again = Some(second);
    }
    job.again = Some(Box::new(again));
}

/// Run `job`; where a link of it crosses an arc, run it again off the arcs and keep the better path.
pub(super) fn dispatch(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let Some(mut again) = job.again.take() else { return v2::dispatch(job) };
    let (tool, yaw) = (job.tool.clone(), job.wcs_yaw);
    if let Some(Ok(prior)) = &job.prior {
        again.prior = Some(Ok(std::sync::Arc::clone(prior)));
        again.prior_staged = None;
    }
    let first = v2::dispatch(job)?;
    let Some(arcs) = crossed_arcs(&first.0, &first.1) else { return Ok(first) };
    camcraft_motion::cancel::check()?;
    // The path is in the setup's frame; a turned work offset is planned in its own.
    let _arcs = keep_off::Scope::install(match yaw { Some(yw) => yw.enter_moves(&arcs), None => arcs });
    again.settle_prior();
    match v2::dispatch(*again) {
        Ok(second) if better(&first, &second, &tool) => Ok(second),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        _ => Ok(first),
    }
}

/// A cut that stays on one plane.
fn flat(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.axis.is_none() && (m.from.z - m.to.z).abs() <= SAME_PLANE && m.arc.is_none_or(|a| a.plane.is_xy())
}

/// The arcs on the planes where a straight feed of `path` crosses one; `None` when the post takes the path, or when anything
/// else holds it too.
fn crossed_arcs(path: &Toolpath, warns: &[Warning]) -> Option<Vec<Move>> {
    let mut planes = Vec::new();
    for w in warns.iter().filter(|w| w.blocks_post()) {
        let Warning::Crossing { moves: [a, b] } = w else { return None };
        let (a, b) = (path.moves.get(*a)?, path.moves.get(*b)?);
        if !(flat(a) && flat(b)) || a.arc.is_some() == b.arc.is_some() || (a.to.z - b.to.z).abs() > SAME_PLANE {
            return None;
        }
        planes.push(a.to.z);
    }
    let on_one = |m: &&Move| m.arc.is_some() && flat(m) && planes.iter().any(|z| (m.to.z - z).abs() <= SAME_PLANE);
    let arcs: Vec<Move> = path.moves.iter().filter(on_one).copied().collect();
    (!arcs.is_empty()).then_some(arcs)
}

/// Whether the `second` path of an operation is to be posted in place of the held `first` one.
fn better(first: &(Toolpath, Vec<Warning>), second: &(Toolpath, Vec<Warning>), tool: &Tool) -> bool {
    !second.1.iter().any(Warning::blocks_post)
        && none_new(first.1.iter().map(std::mem::discriminant), second.1.iter().map(std::mem::discriminant))
        && none_new(first.0.notes.iter().map(no_place), second.0.notes.iter().map(no_place))
        && same_stock(&first.0, &second.0, tool)
}

/// Whether `second` has nothing that `first` does not have at least as many times.
fn none_new<T: std::hash::Hash + Eq>(first: impl Iterator<Item = T>, second: impl Iterator<Item = T>) -> bool {
    let mut left: HashMap<T, usize> = HashMap::new();
    for t in first {
        *left.entry(t).or_default() += 1;
    }
    second.into_iter().all(|t| left.get_mut(&t).is_some_and(|n| n.checked_sub(1).map(|less| *n = less).is_some()))
}

/// `note` with each place "(x, y)" of it left out: a dive that stands at another spot for the same reason says nothing new.
fn no_place(note: &String) -> String {
    let place = |at: &str| at.split_once(", ").is_some_and(|(x, y)| x.parse::<f64>().is_ok() && y.parse::<f64>().is_ok());
    let mut parts = note.split('(');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| match part.split_once(')') {
        Some((at, rest)) if place(at) => text + "()" + rest,
        _ => text + "(" + part,
    })
}

/// Whether the two paths leave the same stock under the cuts that only one of them has: nothing deeper, nothing left. The
/// tool stands upright, so where every column is the same the cutter was no nearer to anything either.
fn same_stock(first: &Toolpath, second: &Toolpath, tool: &Tool) -> bool {
    let cuts = |p: &Toolpath| p.moves.iter().filter(|m| m.kind != MoveKind::Rapid).copied().collect::<Vec<Move>>();
    let (a, b) = (cuts(first), cuts(second));
    let only: Vec<&Move> = only_in(&a, &b).chain(only_in(&b, &a)).collect();
    if only.is_empty() {
        return true;
    }
    let r = tool.diameter * 0.5;
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for m in only {
        // An arc stays within its radius of its centre.
        let round = m.arc.map(|c| (c.center, (m.from.x - c.center.x).hypot(m.from.y - c.center.y)));
        let ends = [(m.from.x, m.from.y, r), (m.to.x, m.to.y, r)];
        for (x, y, reach) in ends.into_iter().chain(round.map(|(c, rr)| (c.x, c.y, rr + r))) {
            lo = [lo[0].min(x - reach), lo[1].min(y - reach)];
            hi = [hi[0].max(x + reach), hi[1].max(y + reach)];
        }
    }
    let top = a.iter().chain(&b).map(|m| m.from.z.max(m.to.z)).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let cell = (r / 32.0).max((hi[0] - lo[0]).max(hi[1] - lo[1]) / 1000.0);
    let left = |moves: &[Move], radius: f64| {
        let mut dex = Dexel::block(lo[0], lo[1], hi[0], hi[1], top, cell).ok()?;
        let op = SimOp { moves, radius, ball: tool.kind == ToolKind::BallNose, cone: None, corner: bull_corner(tool).ok()?.map(|c| c.min(radius)) };
        simulate(&mut dex, &[op]).ok().map(|()| dex)
    };
    let no_deeper = |a: &Dexel, b: &Dexel| a.tops().zip(b.tops()).all(|(a, b)| a >= b - SAME_STOCK);
    let same = || {
        let (full_a, full_b) = (left(&a, r)?, left(&b, r)?);
        // A column beside a steep wall is cut or left by a hair of XY: there the cutter less the tolerance must cut no deeper.
        let within = |full: &Dexel, other: &Dexel, moves: &[Move]| Some(no_deeper(other, full) || no_deeper(&left(moves, r - SAME_STOCK)?, full));
        Some(within(&full_a, &full_b, &b)? && within(&full_b, &full_a, &a)?)
    };
    same().unwrap_or(false)
}

/// The moves of `a` that `b` does not have.
fn only_in<'a>(a: &'a [Move], b: &[Move]) -> impl Iterator<Item = &'a Move> {
    let key = |m: &Move| {
        let p = |q: Point3| [q.x.to_bits(), q.y.to_bits(), q.z.to_bits()];
        (p(m.from), p(m.to), m.arc.map(|c| (c.center.x.to_bits(), c.center.y.to_bits(), c.ccw)))
    };
    let have: std::collections::HashSet<_> = b.iter().map(key).collect();
    a.iter().filter(move |m| !have.contains(&key(m)))
}

#[cfg(test)]
#[path = "clear_link_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "clear_link_jobs.rs"]
mod jobs;
