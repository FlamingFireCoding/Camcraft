//! The spindle nose against the stock while an upright tool works (#10179). A nose that is wider than the channel it goes down
//! into runs in the walls of that channel, and no part of the tool under it touches them.
//!
//! The nose is the cylinder that stands on the top of the assembly ([`super::way_out`]). It is read against a height field: the
//! stock that stands before the operation. The own cuts of the path are taken out of it move by move, because a path that clears
//! a wide floor makes the room that its nose goes down into.
//!
//! A cell of the field has one height. So the read has two radii: a column whose centre is under the nose is met, and one that
//! only its cell reaches is near ([`NoseRead`]). The caller asks a finer field where the answer is near.
//!
//! Not met here: the columns that the cutter itself is over on a feed. What stands there over the flutes is the word of the reach
//! laws ([`super::kerf_reach`]).
//!
//! Provenance: our own reading of the shop rule that the spindle stays clear of standing stock (machine-tool handbooks), over our
//! own height field; the reach of a disc on a straight run is plane geometry. No vendor material consulted.

use super::way_out::top;
use super::Cutter;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Aabb, Point3};
use crate::stock_sim::{check_ops, reach, subtract_moves, Dexel, SimOp};

/// The side of a block of columns that has one highest top.
const BLOCK: usize = 16;
/// A sloped run is read in parts that go down by no more than this, mm.
const DROP: f64 = 0.25;
/// The most parts of one run.
const MOST_PARTS: f64 = 256.0;

/// The chord error of an arc that is only read for its lowest point, mm.
const CHORD: f64 = 1e-3;

/// The nose over a tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nose {
    pub radius: f64,
    /// From the tip to the face of the nose, mm.
    pub foot: f64,
    /// How far it can go into the stock with no finding, mm. Under 0: the stock can be larger than its field.
    pub allow: f64,
}

/// What the tool of the path surely takes away: `lift` over the tip of each move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnCut {
    pub radius: f64,
    pub ball: bool,
    pub cone: Option<f64>,
    pub corner: Option<f64>,
    pub lift: f64,
}

/// Where the nose is in the stock: the first move, and how deep it goes at the deepest one, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoseHit {
    pub at: usize,
    pub deep: f64,
}

/// One read of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoseRead {
    Clear,
    /// The nose is closer to the stock than the cells can tell.
    Near(NoseHit),
    Meets(NoseHit),
}

impl Nose {
    /// The nose of `radius` that stands on the top of `cutter`.
    #[must_use]
    pub fn on(cutter: &Cutter, radius: f64, allow: f64) -> Self {
        Self { radius, foot: top(cutter), allow }
    }

    /// Does the face of the nose go under `z` on `path`? The path is upright. A number that is not finite counts.
    #[must_use]
    pub fn goes_under(&self, path: &Toolpath, z: f64) -> bool {
        let clear = |low: f64| low + self.foot + self.allow >= z;
        !start(path).is_none_or(|from| clear(from.z)) || !path.moves.iter().all(|m| match m.arc {
            // An arc in a vertical plane can go under its ends.
            Some(a) if !a.plane.is_xy() => m.segments3(CHORD).iter().all(|(a, b)| clear(a.z.min(b.z) - CHORD)),
            _ => clear(m.to.z),
        })
    }

    /// Can the nose of a path that leans be in `block`: the box round the nose of length `len` at the end of a move? It says only
    /// where a read is missing, and convicts nothing. A number that is not finite counts.
    #[must_use]
    pub fn leans_into(&self, path: &Toolpath, len: f64, block: &Aabb) -> bool {
        let (lo, hi) = corners(block);
        poses(path).any(|(tip, axis)| {
            (0..3).all(|k| {
                let (a, b) = (tip[k] + axis[k] * self.foot, tip[k] + axis[k] * (self.foot + len));
                let r = self.radius * (1.0 - axis[k] * axis[k]).max(0.0).sqrt();
                !(a.max(b) + r <= lo[k] || a.min(b) - r + self.allow >= hi[k])
            })
        })
    }

    /// Can a body whose width is not known be in `block`, where its face is at [`Self::foot`]? It is clear only where the whole block
    /// is on the tool side of the plane of that face: then no width reaches it. [`Self::goes_under`] says the same of an upright tool.
    #[must_use]
    pub fn any_width_leans_into(&self, path: &Toolpath, block: &Aabb) -> bool {
        let (lo, hi) = corners(block);
        poses(path).any(|(tip, axis)| {
            let far: f64 = (0..3).map(|k| (lo[k] * axis[k]).max(hi[k] * axis[k]) - tip[k] * axis[k]).sum();
            // No number is not clear.
            let clear = far <= self.foot + self.allow;
            !clear
        })
    }

    /// Read `path` over `stock`, the field that stands before it. `own`: what its tool cuts (`None`: nothing that counts).
    /// `None`: a move leans, or a number is not finite.
    #[must_use]
    pub fn read(&self, path: &Toolpath, own: Option<&OwnCut>, stock: &Dexel) -> Option<NoseRead> {
        let numbers = [self.radius, self.foot, self.allow, stock.cell];
        if !path.all_finite() || !numbers.iter().all(|n| n.is_finite()) || stock.cell <= 0.0 || path.moves.iter().any(leans) {
            return None;
        }
        let atom = own.map(|o| SimOp { moves: &[], radius: o.radius, ball: o.ball, cone: o.cone, corner: o.corner });
        if atom.is_some_and(|a| check_ops(&[a]).is_err()) || own.is_some_and(|o| !o.lift.is_finite()) {
            return None;
        }
        let blocks = Blocks::of(stock);
        let mut scan = Scan { nose: self, own, atom, left: stock.clone(), blocks, near: None, meets: None };
        let high = scan.blocks.highest();
        let mut cut = 0;
        for (i, m) in path.moves.iter().enumerate() {
            // The first rapid comes from a place that is not known: it is read at its end.
            let m = if i == 0 && m.kind == MoveKind::Rapid { Move { from: m.to, arc: None, ..*m } } else { *m };
            if m.from.z.min(m.to.z) + self.foot + self.allow >= high && m.arc.is_none_or(|a| a.plane.is_xy()) {
                continue;
            }
            for ahead in path.moves.get(cut..i).unwrap_or_default() {
                scan.cut(ahead);
            }
            cut = i + 1;
            for (a, b) in m.segments3(stock.cell * 0.25) {
                for (a, b) in parts(a, b) {
                    scan.run(i, m.kind, a, b)?;
                    scan.cut(&Move { arc: None, ..Move::new(m.kind, a, b, None) });
                }
            }
        }
        Some(match (scan.meets, scan.near) {
            (Some(hit), _) => NoseRead::Meets(hit),
            (None, Some(hit)) => NoseRead::Near(hit),
            (None, None) => NoseRead::Clear,
        })
    }
}

/// Where the first move starts. A first rapid comes from a place that is not known.
fn start(path: &Toolpath) -> Option<Point3> {
    path.moves.first().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.from)
}

/// The tip and the axis at the start of `path` and at the end of each move. A move with no axis keeps the one before it.
fn poses(path: &Toolpath) -> impl Iterator<Item = ([f64; 3], [f64; 3])> + '_ {
    let mut axis = [0.0, 0.0, 1.0];
    let first = start(path).and_then(|from| path.moves.first().map(|m| (from, m.axis)));
    first.into_iter().chain(path.moves.iter().map(|m| (m.to, m.axis))).map(move |(tip, a)| {
        axis = a.and_then(crate::cl::normalize_axis).unwrap_or(axis);
        ([tip.x, tip.y, tip.z], axis)
    })
}

fn corners(b: &Aabb) -> ([f64; 3], [f64; 3]) {
    ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z])
}

fn leans(m: &Move) -> bool {
    m.axis.is_some_and(|a| !super::upright::is_upright(&a))
}

/// `a` to `b` in parts: a run that goes down takes its own stock away before the nose is under it.
fn parts(a: Point3, b: Point3) -> impl Iterator<Item = (Point3, Point3)> {
    let level = (b.x - a.x).hypot(b.y - a.y) < 1e-9;
    let n = if level { 1.0 } else { ((b.z - a.z).abs() / DROP).ceil().clamp(1.0, MOST_PARTS) };
    let at = move |k: f64| {
        let t = k / n;
        Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
    };
    // `n` is a whole number up to MOST_PARTS.
    (0..n as usize).map(move |k| (at(k as f64), at(k as f64 + 1.0)))
}

struct Scan<'n> {
    nose: &'n Nose,
    own: Option<&'n OwnCut>,
    atom: Option<SimOp<'static>>,
    left: Dexel,
    blocks: Blocks,
    near: Option<NoseHit>,
    meets: Option<NoseHit>,
}

impl Scan<'_> {
    /// Take the cut of `m` out of the stock. A rapid takes nothing.
    fn cut(&mut self, m: &Move) {
        let (Some(atom), Some(own)) = (&self.atom, self.own) else { return };
        if m.kind == MoveKind::Rapid {
            return;
        }
        let mut m = *m;
        m.from.z += own.lift;
        m.to.z += own.lift;
        let chord_tol = self.left.cell * 0.25;
        subtract_moves(&mut self.left, atom, &[m], chord_tol);
        for (a, b) in m.segments3(chord_tol) {
            if let Some((x, y)) = window(&self.left, a, b, own.radius + 2.0 * self.left.cell) {
                self.blocks.lowered(x, y);
            }
        }
    }

    /// The nose on the straight run `a` to `b` of move `at`. `None`: a column has no height that is a number.
    fn run(&mut self, at: usize, kind: MoveKind, a: Point3, b: Point3) -> Option<()> {
        let (dx, dy, cell) = (b.x - a.x, b.y - a.y, self.left.cell);
        let foot = self.nose.foot;
        let wide = self.nose.radius - self.nose.allow;
        let reached = wide + cell * std::f64::consts::FRAC_1_SQRT_2;
        // On a feed the cutter is over these columns.
        let own = self.own.filter(|_| kind != MoveKind::Rapid).map(|o| o.radius);
        if wide <= 0.0 {
            return Some(());
        }
        let (x, y) = window(&self.left, a, b, reached)?;
        let around = reached + cell * BLOCK as f64;
        for (bx, by) in (y.0 / BLOCK..y.1.div_ceil(BLOCK)).flat_map(|by| (x.0 / BLOCK..x.1.div_ceil(BLOCK)).map(move |bx| (bx, by))) {
            // After a sure hit only a deeper one counts.
            let level = a.z.min(b.z) + foot + self.meets.map_or(self.nose.allow, |h| h.deep.max(self.nose.allow));
            let mid = self.left.center(bx * BLOCK + BLOCK / 2, by * BLOCK + BLOCK / 2);
            if self.blocks.top(bx, by) <= level || reach(mid.x - a.x, mid.y - a.y, dx, dy, around).is_none() || self.blocks.read(&self.left, bx, by) <= level {
                continue;
            }
            for iy in (by * BLOCK).max(y.0)..((by + 1) * BLOCK).min(y.1) {
                for ix in (bx * BLOCK).max(x.0)..((bx + 1) * BLOCK).min(x.1) {
                    let top = self.left.top_at(ix + iy * self.left.nx);
                    if top <= level {
                        continue;
                    }
                    let c = self.left.center(ix, iy);
                    let (wx, wy) = (c.x - a.x, c.y - a.y);
                    // The nose is lowest at one end of the part of the run where it is over the column.
                    let deep = |r: f64| {
                        reach(wx, wy, dx, dy, r).map(|(t0, t1)| top - foot - (a.z + (b.z - a.z) * t0).min(a.z + (b.z - a.z) * t1))
                    };
                    let Some(near) = deep(reached) else { continue };
                    if own.is_some_and(|r| reach(wx, wy, dx, dy, r).is_some()) {
                        continue;
                    }
                    if !top.is_finite() {
                        return None;
                    }
                    note(&mut self.near, at, near, self.nose.allow);
                    if let Some(deep) = deep(wide) {
                        note(&mut self.meets, at, deep, self.nose.allow);
                    }
                }
            }
        }
        Some(())
    }
}

fn note(hit: &mut Option<NoseHit>, at: usize, deep: f64, allow: f64) {
    if deep > allow {
        let first = hit.map_or(NoseHit { at, deep }, |h| NoseHit { deep: h.deep.max(deep), ..h });
        *hit = Some(first);
    }
}

/// The columns within `r` of the box round the run `a` to `b`, as (from, to) in X and in Y.
fn window(d: &Dexel, a: Point3, b: Point3, r: f64) -> Option<((usize, usize), (usize, usize))> {
    Some((span(a.x.min(b.x) - r, a.x.max(b.x) + r, d.x0, d.cell, d.nx)?, span(a.y.min(b.y) - r, a.y.max(b.y) + r, d.y0, d.cell, d.ny)?))
}

/// The columns `from..to` of one axis between `lo` and `hi`; `None` for a number that is not finite.
fn span(lo: f64, hi: f64, origin: f64, cell: f64, n: usize) -> Option<(usize, usize)> {
    let index = |v: f64| ((v - origin) / cell).floor();
    let (lo, hi) = (index(lo), index(hi) + 1.0);
    // The clamp keeps the two in the grid.
    (lo.is_finite() && hi.is_finite()).then(|| (lo.clamp(0.0, n as f64) as usize, hi.clamp(0.0, n as f64) as usize))
}

/// The highest top in each block of columns. A cut only lowers it, so a block that was cut since is read again when it counts.
struct Blocks {
    across: usize,
    tops: Vec<f64>,
    cut: Vec<bool>,
}

impl Blocks {
    fn of(d: &Dexel) -> Self {
        let (across, down) = (d.nx.div_ceil(BLOCK), d.ny.div_ceil(BLOCK));
        let mut all = Self { across, tops: vec![f64::INFINITY; across * down], cut: vec![true; across * down] };
        for by in 0..down {
            for bx in 0..across {
                all.read(d, bx, by);
            }
        }
        all
    }

    /// A block that is not in the field counts.
    fn top(&self, bx: usize, by: usize) -> f64 {
        self.tops.get(bx + by * self.across).copied().unwrap_or(f64::INFINITY)
    }

    fn lowered(&mut self, x: (usize, usize), y: (usize, usize)) {
        for by in y.0 / BLOCK..y.1.div_ceil(BLOCK) {
            for bx in x.0 / BLOCK..x.1.div_ceil(BLOCK) {
                if let Some(cut) = self.cut.get_mut(bx + by * self.across) {
                    *cut = true;
                }
            }
        }
    }

    /// [`Self::top`] as `d` is now.
    fn read(&mut self, d: &Dexel, bx: usize, by: usize) -> f64 {
        let k = bx + by * self.across;
        if self.cut.get(k) == Some(&true) {
            let rows = by * BLOCK..((by + 1) * BLOCK).min(d.ny);
            let tops = rows.flat_map(|iy| (bx * BLOCK..((bx + 1) * BLOCK).min(d.nx)).map(move |ix| d.top_at(ix + iy * d.nx)));
            // No number: the block is read column by column.
            let top = tops.fold(f64::NEG_INFINITY, |t, top| if top.is_nan() { f64::INFINITY } else { t.max(top) });
            if let (Some(t), Some(cut)) = (self.tops.get_mut(k), self.cut.get_mut(k)) {
                (*t, *cut) = (top, false);
            }
        }
        self.top(bx, by)
    }

    fn highest(&self) -> f64 {
        self.tops.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
}

#[cfg(test)]
#[path = "nose_cut_tests.rs"]
mod tests;
