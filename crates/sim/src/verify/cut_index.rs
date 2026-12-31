//! Uniform-grid broad phase over the rest model's cutting chords (M13.7 cut order) - the uniform-grid technique of Franklin 1989 ("Uniform grids: a technique for intersection detection on serial and parallel machines", Auto-Carto 9), the same public source as the crossing law's grid; our own conservative filing rule.
//!
//! A column query asks "which chords pass within the tool radius of q",
//! and with cut order it can no longer stop at the first in-reach chord
//! (that chord may come AFTER the judged move). The grid keeps the walk
//! local: a chord is filed in every cell whose centre lies within
//! `r + half-diagonal` of it - any q in that cell within `r` of the
//! chord passes that test by the triangle inequality, so no clearing
//! chord is ever missed. A chord whose box covers more than [`WIDE`]
//! cells rides the always-tested `wide` list instead. Both lists hold
//! indices into the z-sorted cut array, ascending, and are merged in
//! that order, so a query walks candidates deepest plane first - the
//! order every reader of [`super::rest::Rest`] relies on.

use super::laws::dist2_seg;

use crate::cl::Move;
use crate::geo2d::Point2;

/// A column's cut-order staircase (M13.7): `(move index, height)` steps,
/// index ascending and height strictly descending - the column's surface
/// once every chord of a move index below `upto` has cut is the last
/// step whose index is below `upto`, capped at the stock top.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Steps {
    pub(super) steps: Vec<(usize, f64)>,
    pub(super) top: f64,
}

impl Steps {
    /// The column surface before move `upto` - exactly what
    /// [`super::rest::Rest::surface_before`] answers for the same column.
    pub(super) fn before(&self, upto: usize) -> f64 {
        let k = self.steps.partition_point(|s| s.0 < upto);
        let z = match k.checked_sub(1).and_then(|j| self.steps.get(j)) {
            Some(s) => s.1,
            None => f64::INFINITY,
        };
        z.min(self.top)
    }
}

/// A cutting chord: its XY ends, tip heights at those ends, and move index.
/// `sure` says that the height of the cutter over a point of a slope is known: the
/// tool stands upright and its tip is stated. Where it is not, the cut leaves
/// nothing lower than its higher end, as each slope was read before #9658.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cut {
    pub(super) a: Point2,
    pub(super) b: Point2,
    pub(super) za: f64,
    pub(super) zb: f64,
    pub(super) move_idx: usize,
    pub(super) sure: bool,
}

impl Cut {
    pub(super) fn flat(a: Point2, b: Point2, z: f64, move_idx: usize) -> Self {
        Self { a, b, za: z, zb: z, move_idx, sure: true }
    }

    pub(super) fn sloped(a: Point2, b: Point2, za: f64, zb: f64, move_idx: usize) -> Self {
        Self { a, b, za, zb, move_idx, sure: true }
    }

    pub(super) fn z_min(&self) -> f64 {
        self.za.min(self.zb)
    }

    pub(super) fn z_max(&self) -> f64 {
        self.za.max(self.zb)
    }

    /// Tip height at the closest point of `a -> b` to `q`.
    pub(super) fn z_at(&self, q: Point2) -> f64 {
        if self.za == self.zb {
            return self.za;
        }
        let (abx, aby) = (self.b.x - self.a.x, self.b.y - self.a.y);
        let len2 = abx * abx + aby * aby;
        if len2 <= 0.0 {
            return self.z_max();
        }
        let t = (((q.x - self.a.x) * abx + (q.y - self.a.y) * aby) / len2).clamp(0.0, 1.0);
        self.za + t * (self.zb - self.za)
    }

    /// The height that the cut leaves with its tip at `z` and its cutter `lift` over the tip.
    pub(super) fn leaves(&self, z: f64, lift: f64) -> f64 {
        if self.sure { z + lift } else { (z + lift).max(self.z_max()) }
    }

    /// The bounds of `z_at(q)` for every `q` within `hd` of `p`, the lower one first.
    pub(super) fn z_within(&self, p: Point2, hd: f64) -> (f64, f64) {
        if self.za == self.zb {
            return (self.za, self.za);
        }
        let (abx, aby) = (self.b.x - self.a.x, self.b.y - self.a.y);
        let len2 = abx * abx + aby * aby;
        if len2 <= 0.0 {
            return (self.z_max(), self.z_max());
        }
        if !hd.is_finite() {
            return (self.z_min(), self.z_max());
        }
        let tp = ((p.x - self.a.x) * abx + (p.y - self.a.y) * aby) / len2;
        let dt = hd.max(0.0) / len2.sqrt();
        let z0 = self.za + (tp - dt).clamp(0.0, 1.0) * (self.zb - self.za);
        let z1 = self.za + (tp + dt).clamp(0.0, 1.0) * (self.zb - self.za);
        (z0.min(z1), z0.max(z1))
    }

    /// The lowest that the cutter came to `q` on this slope, with the radius `r` and with
    /// the cut `wider` at each height ([`super::cut_read::CutRead::wider`]); never over `near`,
    /// the height at the place next to `q`. Each place of the tool within `r` of `q` took the
    /// stock there down to its own height. So each place that is tried gives a true bound,
    /// and the search needs no proof. It is for a point: it is no bound for a square.
    pub(super) fn lowest_at(&self, q: Point2, r: f64, wider: f64, cutter: &super::probe::Lift, near: f64) -> f64 {
        let (dx, dy, dz) = (self.b.x - self.a.x, self.b.y - self.a.y, self.zb - self.za);
        let len2 = dx * dx + dy * dy;
        if !self.sure || dz == 0.0 || !(dz.is_finite() && len2.is_finite() && len2 > 0.0) {
            return near;
        }
        let far = |t: f64| (self.a.x + dx * t - q.x).hypot(self.a.y + dy * t - q.y);
        let mid = ((q.x - self.a.x) * dx + (q.y - self.a.y) * dy) / len2;
        let half = ((r * r - far(mid).powi(2)).max(0.0) / len2).sqrt();
        let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
        let deepest = self.za + dz * if dz < 0.0 { hi } else { lo };
        if lo > hi || deepest.partial_cmp(&near) != Some(std::cmp::Ordering::Less) {
            return near;
        }
        let z = |t: f64| self.za + dz * t + cutter.lift_at((far(t) - wider).max(0.0).min(r));
        for _ in 0..LOWEST_STEPS {
            let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if z(u) <= z(v) { hi = v } else { lo = u }
        }
        near.min(z(lo)).min(z(hi))
    }

    /// Whether the cut leaves the stock at `q`, `rho` from its centre line, over `under` for
    /// certain. The lift never falls toward the rim, so no place of the cutter within `r` of `q`
    /// is lower there than the lowest tip in reach with the lift at `rho`.
    pub(super) fn over(&self, q: Point2, r: f64, rho: f64, cutter: &super::probe::Lift, under: f64) -> bool {
        self.z_within(q, r).0 + cutter.lift_at(rho) > under + 1e-6
    }

    /// How high this chord leaves the stock at `q`, when `q` is within `r` of it. A height
    /// that is over `under` for certain decides nothing for the caller and is not worked out.
    pub(super) fn left_at(&self, q: Point2, r: f64, cutter: &super::probe::Lift, under: f64) -> Option<f64> {
        let r2 = (r + 1e-9) * (r + 1e-9);
        let d2 = dist2_seg(q, self.a, self.b);
        if d2 > r2 {
            return None;
        }
        let rho = d2.sqrt().min(r);
        if self.over(q, r, rho, cutter, under) {
            return Some(f64::INFINITY);
        }
        let near = self.leaves(self.z_at(q), cutter.lift_at(rho));
        Some(self.lowest_at(q, r, 0.0, cutter, near))
    }
}

/// The steps of [`Cut::lowest_at`]: the last one is under a ten-thousandth of the way in reach.
const LOWEST_STEPS: usize = 24;
/// Cells per axis at most.
const MAX_SIDE: f64 = 512.0;
/// A chord whose box covers more cells than this is filed as wide.
const WIDE: usize = 65_536;

/// The chord grid of one path.
pub(super) struct CutIndex {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
    wide: Vec<usize>,
}

impl CutIndex {
    /// File every finite chord of `cut` (z-sorted) for reach `r`. A
    /// non-finite chord never clears a column (`dist2_seg` is NaN), so
    /// leaving it out is the same answer.
    pub(super) fn new(cut: &[Cut], r: f64) -> Self {
        let r = if r.is_finite() { r.max(0.0) } else { 0.0 };
        let pad = r + 1e-6;
        let fin = |c: &Cut| c.a.x.is_finite() && c.a.y.is_finite() && c.b.x.is_finite() && c.b.y.is_finite();
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for c in cut.iter().filter(|c| fin(c)) {
            x0 = x0.min(c.a.x.min(c.b.x) - pad);
            y0 = y0.min(c.a.y.min(c.b.y) - pad);
            x1 = x1.max(c.a.x.max(c.b.x) + pad);
            y1 = y1.max(c.a.y.max(c.b.y) + pad);
        }
        let mut idx = Self { x0, y0, cell: 1.0, nx: 0, ny: 0, cells: Vec::new(), wide: Vec::new() };
        if !(x1 >= x0 && y1 >= y0 && (x1 - x0).is_finite() && (y1 - y0).is_finite()) {
            return idx; // no finite chord: nothing ever clears
        }
        let span = (x1 - x0).max(y1 - y0);
        // #9327: a cell files each chord in reach of any of its points. At the
        // tool's width that was six times the chords that reach one of them.
        let cell = r.max(span / MAX_SIDE).max(1e-3);
        let nx = (((x1 - x0) / cell).ceil() as usize).clamp(1, MAX_SIDE as usize + 1);
        let ny = (((y1 - y0) / cell).ceil() as usize).clamp(1, MAX_SIDE as usize + 1);
        idx.cell = cell;
        idx.nx = nx;
        idx.ny = ny;
        idx.cells = vec![Vec::new(); nx.saturating_mul(ny)];
        let reach = pad + cell * std::f64::consts::FRAC_1_SQRT_2;
        let reach2 = reach * reach;
        for (k, c) in cut.iter().enumerate().filter(|(_, c)| fin(c)) {
            let (ix0, iy0) = idx.cell_of(c.a.x.min(c.b.x) - pad, c.a.y.min(c.b.y) - pad);
            let (ix1, iy1) = idx.cell_of(c.a.x.max(c.b.x) + pad, c.a.y.max(c.b.y) + pad);
            let count = (ix1 - ix0 + 1).saturating_mul(iy1 - iy0 + 1);
            if count > WIDE {
                idx.wide.push(k);
                continue;
            }
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    let centre = Point2::new(x0 + (ix as f64 + 0.5) * cell, y0 + (iy as f64 + 0.5) * cell);
                    if dist2_seg(centre, c.a, c.b) <= reach2
                        && let Some(list) = idx.cells.get_mut(iy * nx + ix)
                    {
                        list.push(k);
                    }
                }
            }
        }
        idx
    }

    /// The (clamped) cell holding (x, y).
    fn cell_of(&self, x: f64, y: f64) -> (usize, usize) {
        let fx = ((x - self.x0) / self.cell).floor();
        let fy = ((y - self.y0) / self.cell).floor();
        let cx = if fx.is_finite() { fx.clamp(0.0, (self.nx.max(1) - 1) as f64) as usize } else { 0 };
        let cy = if fy.is_finite() { fy.clamp(0.0, (self.ny.max(1) - 1) as f64) as usize } else { 0 };
        (cx, cy)
    }

    /// Every chord index from `from` up that can clear q's column,
    /// ascending (deepest plane first). Outside the grid no chord
    /// reaches q, so the list is empty there.
    pub(super) fn near(&self, q: Point2, from: usize) -> impl Iterator<Item = usize> + '_ {
        let (a, b) = self.lists(q);
        let mut i = a.partition_point(|&k| k < from);
        let mut j = b.partition_point(|&k| k < from);
        std::iter::from_fn(move || match (a.get(i), b.get(j)) {
            (Some(&x), Some(&y)) if x < y => {
                i += 1;
                Some(x)
            }
            (_, Some(&y)) => {
                j += 1;
                Some(y)
            }
            (Some(&x), None) => {
                i += 1;
                Some(x)
            }
            (None, None) => None,
        })
    }

    /// The indices of [`Self::near`] from `from` up to, not with, `end`, descending.
    pub(super) fn near_down(&self, q: Point2, from: usize, end: usize) -> impl Iterator<Item = usize> + '_ {
        let cut = |l: &'_ [usize]| (l.partition_point(|&k| k < from), l.partition_point(|&k| k < end));
        let (a, b) = self.lists(q);
        let ((a0, a1), (b0, b1)) = (cut(a), cut(b));
        let (mut a, mut b) = (a.get(a0..a1).unwrap_or(&[]), b.get(b0..b1).unwrap_or(&[]));
        std::iter::from_fn(move || {
            let list = if a.last() > b.last() { &mut a } else { &mut b };
            let (&k, rest) = list.split_last()?;
            *list = rest;
            Some(k)
        })
    }

    /// The chords filed for q's cell, and the wide ones: two ascending lists. Both are empty outside the grid.
    fn lists(&self, q: Point2) -> (&[usize], &[usize]) {
        let inside = self.nx > 0
            && q.x >= self.x0
            && q.y >= self.y0
            && q.x <= self.x0 + self.nx as f64 * self.cell
            && q.y <= self.y0 + self.ny as f64 * self.cell;
        if inside {
            let (ix, iy) = self.cell_of(q.x, q.y);
            (self.cells.get(iy * self.nx + ix).map_or(&[][..], |v| v.as_slice()), &self.wide)
        } else {
            (&[], &[])
        }
    }

    /// Every chord index whose cell box overlaps the capsule of radius `d`
    /// about `a -> b`. Contains every chord that can reach any point in the
    /// capsule; the caller filters by move index, height and exact reach.
    pub(super) fn near_capsule(&self, a: Point2, b: Point2, d: f64) -> Vec<usize> {
        if self.nx == 0 || self.ny == 0 || !d.is_finite() {
            return Vec::new();
        }
        let d = d.max(0.0);
        let (ix0, iy0) = self.cell_of(a.x.min(b.x) - d, a.y.min(b.y) - d);
        let (ix1, iy1) = self.cell_of(a.x.max(b.x) + d, a.y.max(b.y) + d);
        let reach = d + self.cell * std::f64::consts::FRAC_1_SQRT_2;
        let reach2 = reach * reach;
        let mut out = Vec::new();
        for iy in iy0..=iy1 {
            for ix in ix0..=ix1 {
                let centre = Point2::new(
                    self.x0 + (ix as f64 + 0.5) * self.cell,
                    self.y0 + (iy as f64 + 0.5) * self.cell,
                );
                if dist2_seg(centre, a, b) <= reach2
                    && let Some(list) = self.cells.get(iy * self.nx + ix)
                {
                    out.extend_from_slice(list);
                }
            }
        }
        out.extend_from_slice(&self.wide);
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The cuts one cutting move `m` (move index `i`) proves. A flat move
/// cleared each column its disc swept down to its Z. A sloped straight
/// move linearly interpolates its tip height between endpoints; a sloped
/// arc claims its shallower Z over its chords and its deeper end point at
/// that end's Z (#4695). Non-finite Z keeps the old end-Z reading, which
/// `CutIndex` and the laws already fail closed on.
pub(super) fn move_cuts(m: &Move, chord_tol: f64, i: usize) -> Vec<Cut> {
    let (z0, z1) = (m.from.z, m.to.z);
    let sloped = z0.is_finite() && z1.is_finite() && z0 != z1;
    if sloped && m.arc.is_none() {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let deep = if z1 < z0 { m.to } else { m.from };
        let p = Point2::new(deep.x, deep.y);
        return vec![Cut::sloped(a, b, z0, z1, i), Cut::flat(p, p, deep.z, i)];
    }
    let span = if sloped { z0.max(z1) } else { z1 };
    let mut cuts: Vec<Cut> = m.chords(chord_tol).into_iter().map(|(a, b)| Cut::flat(a, b, span, i)).collect();
    if sloped {
        let deep = if z1 < z0 { m.to } else { m.from };
        let p = Point2::new(deep.x, deep.y);
        cuts.push(Cut::flat(p, p, deep.z, i));
    }
    cuts
}
