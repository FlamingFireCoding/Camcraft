//! One sweep against one brick of the cut layers: the per-brick walk
//! of the field's cost law (M7.3), split from `field_batch` by the
//! 400-line law, with the brick's own skip proof applied again to its
//! octants (#5263).
//!
//! Provenance: the 1-Lipschitz skip bound of `field_batch`'s module
//! law (Hart's sphere-tracing bound: a distance bounds what can change
//! within it), applied at a smaller block; the ray entry's lower bound
//! from `field_ray`'s law. Our own design; nothing from vendor
//! binaries.
//!
//! ## The laws here
//!
//! - **A block is judged like a brick, at its own reach.** A cube of
//!   `s`^3 cells whose center stands `cap` + the half-diagonal of its
//!   cell centers (+ the residual slack) clear of the swept solid holds
//!   no cell the per-cell law would claim; a cube whose center is that
//!   deep inside holds only cells the law clamps to `cap` with entry 0.
//!   The brick (`s` = 8) is judged first, a mixed one by its eight
//!   4-cubes, a mixed 4-cube by its eight 2-cubes, then the cells. The
//!   bounds are the brick test's own, so a skip writes what the
//!   per-cell walk would, bit for bit. Cells are independent within
//!   one sweep's visit (one read, at most one write each), so the walk
//!   order inside a brick changes nothing.
//! - **The entry search runs only where it can lower the layer.** The
//!   ray-entry layer keeps the lowest entry (`field_ray`), and every
//!   entry the search reports is a point the solid provably covers, so
//!   it lies at least `phi - residual` up the ray. A cell that already
//!   holds an entry at or below that bound keeps it whatever the
//!   search finds: the search is skipped, the layer is unchanged.
//! - **A brick is cut on its own (`BrickWork`).** A cell's new values
//!   come from its own old ones and the sweep, so a brick is cut from a
//!   copy of its two values, on any thread, and the field takes the
//!   copy back only where a value changed. Bricks share nothing: the
//!   order and the number of the threads change no bit.

use std::sync::Arc;

use super::field::{center_of, in_brick, SdfField, BRICK, BRICK3};
#[cfg(test)]
use super::field::brick_of;
use super::field_batch::{clip_to, CutStats};
use super::field_cut::Sweep;
use super::field_ray;

use crate::geometry::Point3;

/// sqrt(3): a cube's diagonal over its side.
const SQRT3: f64 = 1.7320508075688772;

/// How a sweep meets a block of cells, decided at its center.
#[derive(Clone, Copy)]
enum Meet {
    /// No cell of the block can be claimed.
    Clear,
    /// Every cell is `cap` deep inside: the law's clamp, wholesale.
    Deep,
    /// The surface runs through: a finer block, or the per-cell law.
    Mixed,
}

/// The cells of one block that the sweep's clipped window holds.
type Span = [(i32, i32); 3];

/// One brick in hand: its cut and entry values (NaN: none), indexed by
/// `in_brick`, and what the walk of it cost (the module law).
pub(super) struct BrickWork {
    key: [i32; 3],
    cell: f64,
    cap: f64,
    region: Span,
    cut: [f64; BRICK3],
    up: [f64; BRICK3],
    /// The count of its cells at `cap`.
    full: u16,
    cut_new: bool,
    up_new: bool,
    stats: CutStats,
}

/// What the cut of one brick leaves: the values that changed.
pub(super) struct BrickDone {
    key: [i32; 3],
    cut: Option<Arc<[f64; BRICK3]>>,
    up: Option<Arc<[f64; BRICK3]>>,
    full: u16,
    stats: CutStats,
}

impl SdfField {
    /// Cut the sweeps `list` of `sweeps` from a copy of brick `key`.
    pub(super) fn cut_copy(&self, key: [i32; 3], list: &[u32], sweeps: &[([f64; 3], Sweep)]) -> BrickDone {
        let mut w = BrickWork {
            key,
            cell: self.cell,
            cap: self.cap,
            region: self.cost.region,
            cut: self.cuts.get(&key).map_or([f64::NAN; BRICK3], |b| **b),
            up: self.cut_ups.get(&key).map_or([f64::NAN; BRICK3], |b| **b),
            full: self.cost.full.get(&key).copied().unwrap_or(0),
            cut_new: false,
            up_new: false,
            stats: CutStats::default(),
        };
        for n in list {
            if usize::from(w.full) == BRICK3 {
                w.stats.bricks_skipped += 1;
                break; // a full brick is final (`field_batch`'s law)
            }
            if let Some((ax, sw)) = sweeps.get(*n as usize) {
                w.cut_brick(*ax, sw);
            }
        }
        BrickDone { key, cut: w.cut_new.then(|| Arc::new(w.cut)), up: w.up_new.then(|| Arc::new(w.up)), full: w.full, stats: w.stats }
    }

    /// Take the values of a cut brick back. A brick with no change is
    /// left as it is, so that it stays the one a keyframe shares (#2194).
    pub(super) fn take_back(&mut self, done: BrickDone) {
        self.cost.stats.add(&done.stats);
        if let Some(up) = done.up {
            self.cut_ups.insert(done.key, up);
        }
        if let Some(cut) = done.cut {
            self.cuts.insert(done.key, cut);
            if done.full > 0 {
                self.cost.full.insert(done.key, done.full);
            }
            // The only write into the cut layer: a change marks its
            // brick for the next upload (M13.1), while the ledger is kept.
            if self.cost.track_dirty {
                self.cost.dirty.insert(done.key);
            }
        }
    }
}

impl BrickWork {
    /// One sweep against the brick: dismissed, filled, or walked.
    fn cut_brick(&mut self, ax: [f64; 3], sw: &Sweep) {
        let bk = self.key;
        let Some(w) = clip_to(self.region, sw.window(self.cell, self.cap, ax)) else {
            self.stats.bricks_skipped += 1;
            return;
        };
        let lo = [bk[0].saturating_mul(BRICK), bk[1].saturating_mul(BRICK), bk[2].saturating_mul(BRICK)];
        let span = |a: usize| (lo[a].max(w[a].0), lo[a].saturating_add(BRICK - 1).min(w[a].1));
        let span = [span(0), span(1), span(2)];
        if span.iter().any(|s| s.0 > s.1) {
            self.stats.bricks_skipped += 1;
            return;
        }
        let meet = self.block_meet(ax, sw, lo, BRICK);
        if matches!(meet, Meet::Clear) {
            self.stats.bricks_skipped += 1;
            return;
        }
        self.stats.bricks_touched += 1;
        self.cut_block(ax, sw, lo, BRICK, span, meet);
    }

    /// The block test (the module law) for the `s`^3 cube at `lo`.
    fn block_meet(&self, ax: [f64; 3], sw: &Sweep, lo: [i32; 3], s: i32) -> Meet {
        let mid = |a: usize| (lo[a] as f64 + 0.5 * s as f64) * self.cell;
        let half_diag = 0.5 * (s - 1) as f64 * SQRT3;
        meet(self.cell, self.cap, ax, sw, Point3::new(mid(0), mid(1), mid(2)), half_diag)
    }

    /// Walk one judged block: skip it, fill it, split it, or run the
    /// per-cell law over its cells inside `span`.
    fn cut_block(&mut self, ax: [f64; 3], sw: &Sweep, lo: [i32; 3], s: i32, span: Span, meet: Meet) {
        match meet {
            Meet::Clear => {}
            Meet::Mixed if s > 2 => {
                let h = s / 2;
                for oz in 0..2 {
                    for oy in 0..2 {
                        for ox in 0..2 {
                            let c = [lo[0].saturating_add(ox * h), lo[1].saturating_add(oy * h), lo[2].saturating_add(oz * h)];
                            if (0..3).any(|a| c[a] > span[a].1 || c[a].saturating_add(h - 1) < span[a].0) {
                                continue; // outside the sweep's window
                            }
                            let m = self.block_meet(ax, sw, c, h);
                            self.cut_block(ax, sw, c, h, span, m);
                        }
                    }
                }
            }
            Meet::Deep | Meet::Mixed => self.cut_cells(ax, sw, (lo, s), span, matches!(meet, Meet::Deep)),
        }
    }

    /// The per-cell law over the cells of the block at `lo` inside
    /// `span` (`block`: its low corner and side); `deep`: every one is
    /// clamped to `cap` with entry 0.
    fn cut_cells(&mut self, ax: [f64; 3], sw: &Sweep, block: ([i32; 3], i32), span: Span, deep: bool) {
        let (lo, s) = block;
        let cell = self.cell;
        let r = |a: usize| (lo[a].max(span[a].0), lo[a].saturating_add(s - 1).min(span[a].1));
        let (si, sj, sk) = (r(0), r(1), r(2));
        for k in sk.0..=sk.1 {
            for j in sj.0..=sj.1 {
                for i in si.0..=si.1 {
                    let key = [i, j, k];
                    let at = in_brick(key);
                    let (cut, up) = (self.cut[at], self.up[at]);
                    if cut >= self.cap {
                        continue; // a full cell is final
                    }
                    let (v, u) = if deep {
                        (self.cap, 0.0)
                    } else {
                        let q = Point3::new(center_of(i, cell), center_of(j, cell), center_of(k, cell));
                        match self.claim(ax, sw, q, up) {
                            Some(vu) => vu,
                            None => continue,
                        }
                    };
                    // The lowest entry and the deepest cut are kept.
                    if u.is_finite() && (up.is_nan() || u < up) {
                        self.up[at] = u;
                        self.up_new = true;
                    }
                    if cut.is_nan() || v > cut {
                        self.cut[at] = v;
                        self.cut_new = true;
                        // Not full before: a full cell was left above.
                        self.full += u16::from(v >= self.cap);
                    }
                }
            }
        }
    }

    /// The per-cell law, unchanged from M7.1 B/C: the cheap stadium
    /// reject, the honest evaluation, the clamp, the ray entry.
    /// `up` is the cell's entry as the visit found it.
    fn claim(&mut self, ax: [f64; 3], sw: &Sweep, q: Point3, up: f64) -> Option<(f64, f64)> {
        if sw.stadium(q) >= self.cap {
            return None; // a window corner, by one cheap test
        }
        self.stats.cells_evaluated += 1;
        let phi = sw.dist(ax, q);
        if phi >= self.cap {
            return None; // its cut could never beat the mesh's -cap
        }
        // The ray-entry companion rides every claim, no matter whether
        // its magnitude wins the max (M7.1 C's law). Two answers are
        // already in hand: a covered center enters at 0 (the entry's
        // own first test, on this same value), and a solid more than a
        // cell away (true distance >= phi - residual, 1-Lipschitz along
        // the ray) never meets the cell's ray - NaN, as the search
        // would conclude. A cell whose entry cannot be lowered skips
        // the search (the module law): NaN records nothing.
        let u = if phi < 0.0 {
            0.0
        } else if phi - sw.residual() > self.cell || entry_cannot_lower(up, phi, sw.residual(), self.cell) {
            f64::NAN
        } else {
            self.stats.entry_searches += 1;
            field_ray::vertical_entry(ax, sw, q, self.cell)
        };
        Some(((-phi).min(self.cap), u))
    }
}

/// The block test at its center `c`, `half_diag` cells from its
/// farthest cell center (the module law's two bounds).
fn meet(cell: f64, cap: f64, ax: [f64; 3], sw: &Sweep, c: Point3, half_diag: f64) -> Meet {
    let reach = half_diag * cell;
    let slack = sw.residual() + 1e-9 * cell;
    if sw.stadium(c) >= cap + reach {
        return Meet::Clear; // the stadium is a lower bound already
    }
    let d = sw.dist(ax, c);
    if d - slack >= cap + reach {
        Meet::Clear
    } else if d + reach + slack <= -cap {
        Meet::Deep
    } else {
        Meet::Mixed
    }
}

#[cfg(test)]
impl SdfField {
    /// The reference walk (#5263's equivalence pin): the brick test,
    /// then the per-cell law over every cell of a mixed brick, with
    /// every entry searched and every claim recorded - the walk as it
    /// stood before the block tests and the entry bound.
    pub(super) fn cut_brick_reference(&mut self, bk: [i32; 3], ax: [f64; 3], sw: &Sweep) {
        let Some(w) = self.clipped(sw.window(self.cell, self.cap, ax)) else {
            return;
        };
        let lo = [bk[0].saturating_mul(BRICK), bk[1].saturating_mul(BRICK), bk[2].saturating_mul(BRICK)];
        let span = |a: usize| (lo[a].max(w[a].0), lo[a].saturating_add(BRICK - 1).min(w[a].1));
        let (si, sj, sk) = (span(0), span(1), span(2));
        let mid = |a: usize| (lo[a] as f64 + 0.5 * BRICK as f64) * self.cell;
        let meet = meet(self.cell, self.cap, ax, sw, Point3::new(mid(0), mid(1), mid(2)), 0.5 * (BRICK - 1) as f64 * SQRT3);
        if matches!(meet, Meet::Clear) || si.0 > si.1 || sj.0 > sj.1 || sk.0 > sk.1 {
            return;
        }
        let cell = self.cell;
        for k in sk.0..=sk.1 {
            for j in sj.0..=sj.1 {
                for i in si.0..=si.1 {
                    let key = [i, j, k];
                    if self.cut_at(key) >= self.cap {
                        continue;
                    }
                    let (v, u) = if matches!(meet, Meet::Deep) {
                        (self.cap, 0.0)
                    } else {
                        let q = Point3::new(center_of(i, cell), center_of(j, cell), center_of(k, cell));
                        if sw.stadium(q) >= self.cap {
                            continue;
                        }
                        self.cost.stats.cells_evaluated += 1;
                        let phi = sw.dist(ax, q);
                        if phi >= self.cap {
                            continue;
                        }
                        let u = if phi < 0.0 {
                            0.0
                        } else if phi - sw.residual() > self.cell {
                            f64::NAN
                        } else {
                            self.cost.stats.entry_searches += 1;
                            let u = field_ray::vertical_entry(ax, sw, q, self.cell);
                            self.cost.searched.push((key, phi, sw.residual(), u));
                            u
                        };
                        ((-phi).min(self.cap), u)
                    };
                    if u.is_finite() {
                        self.up_record(key, u);
                    }
                    self.claim_record(key, v);
                }
            }
        }
    }

    /// Max one claim into the cut layer, counting the brick full.
    fn claim_record(&mut self, key: [i32; 3], v: f64) {
        let cap = self.cap;
        // Read first: a visit that changes nothing takes no writable
        // slot, so it copies no brick that a keyframe shares (#2194).
        let cur = self.cuts.get(&brick_of(key)).map_or(f64::NAN, |b| b[in_brick(key)]);
        if cur.is_nan() || v > cur {
            let was_full = cur >= cap;
            *self.cut_mut(key) = v;
            if v >= cap && !was_full {
                *self.cost.full.entry(brick_of(key)).or_insert(0) += 1;
            }
            if self.cost.track_dirty {
                self.cost.dirty.insert(brick_of(key));
            }
        }
    }
}

/// Whether the entry search on a center at `phi` (>= 0) can only give
/// an entry the layer already holds or undercuts (the module law):
/// `cur` is the cell's entry (NaN: none yet, so any entry lowers it),
/// and every reported entry is at least `phi - residual` up the ray.
/// The slack is the block test's own.
pub(super) fn entry_cannot_lower(cur: f64, phi: f64, residual: f64, cell: f64) -> bool {
    cur == 0.0 || (cur.is_finite() && phi - residual - 1e-9 * cell >= cur)
}

#[cfg(test)]
#[path = "field_brick_tests.rs"]
mod tests;
