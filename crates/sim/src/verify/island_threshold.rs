//! The height at which the part ends over one column, as a place in the z-sorted cut list (split from `rest.rs`, #9327) - binary search and the galloping search of Bentley & Yao 1976 ("An almost optimal algorithm for unbounded searching") on our own rest model.

use super::column_top::{ColumnTops, Over};
use super::cut_read::LEVEL;
use super::rest::{Cut, Rest};
use super::types::Mode;
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use std::cell::{Cell, OnceCell};

/// What the search keeps for one path.
#[derive(Default)]
pub(super) struct Threshold {
    tops: OnceCell<Option<ColumnTops>>,
    /// Sections asked by [`Rest::island_threshold`], counted always - one
    /// integer add - and read only by the tests (#9327).
    probes: Cell<usize>,
}

/// The planes that the search reads: the higher end of each cut, with its move,
/// lowest first. A slope has no list position of its own among them: the cuts are
/// sorted by their deeper ends (#9658), and one plunge there would hide each
/// plane between its ends.
pub(super) struct Planes {
    at: Vec<(f64, usize)>,
    /// The highest end of the cuts up to each place in the cut list.
    highest: Vec<f64>,
}

impl Planes {
    pub(super) fn of(cut: &[Cut]) -> Self {
        let mut at: Vec<(f64, usize)> = cut.iter().map(|c| (c.z_max(), c.move_idx)).collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let up = |hi: &mut f64, c: &Cut| {
            *hi = if c.z_max().total_cmp(hi).is_gt() { c.z_max() } else { *hi };
            Some(*hi)
        };
        Self { at, highest: cut.iter().scan(f64::NEG_INFINITY, up).collect() }
    }
}

#[cfg(test)]
impl Threshold {
    /// The search before #9327: each threshold halves the whole list.
    pub(super) fn halving() -> Self {
        Self { tops: OnceCell::from(None), ..Self::default() }
    }
}

impl Rest<'_, '_> {
    /// The cuts that can have cleared the column of `q`, deepest first, with `from`
    /// the [`Self::island_threshold`] of `q`. Each reader of a column takes them from
    /// here and asks [`Self::opened`], so that all have one answer (#9658).
    pub(super) fn open_cuts(&self, q: Point2, from: usize) -> impl Iterator<Item = &Cut> + '_ {
        self.near(q, self.first_open(from))
    }

    /// The first cut whose cutter stands over the plane before `from`: no cut before it does.
    pub(super) fn first_open(&self, from: usize) -> usize {
        let part = self.part_under(from);
        self.planes.highest.partition_point(|z| (z + self.max_lift).partial_cmp(&part) != Some(std::cmp::Ordering::Greater))
    }

    /// The highest plane of the cuts at which the part is known to hold a point:
    /// the one under its [`Self::island_threshold`] `from`.
    pub(super) fn part_under(&self, from: usize) -> f64 {
        from.checked_sub(1).and_then(|k| self.planes.at.get(k)).map_or(f64::NEG_INFINITY, |p| p.0)
    }

    /// The height to which the cut `c` cleared the column of `q`, where its cutter
    /// stands at `z` there. `None` where the part keeps the column.
    ///
    /// The part is asked at the height that the cut leaves, not at its tip: beside a
    /// ball on a slope the part stands over the tip plane and under the ball. Where
    /// the part is not known to end under `z`, the reading before #9658 stays: a
    /// slope cleared the column down to its high end when the part is open there.
    pub(super) fn opened(&self, c: &Cut, q: Point2, z: f64, from: usize) -> Option<f64> {
        let Some(f) = self.cx().model else { return Some(z) };
        let high = c.z_max();
        if self.open_at(f, q, z, from) {
            Some(z)
        } else {
            (z < high && self.open_at(f, q, high, from)).then_some(high)
        }
    }

    /// Whether the part is known to leave `q` open at `z`. The section at the highest
    /// plane of the path at or under `z` decides, so no plane is cut that the path has
    /// not. No plane under `from` does: walls with no lids have no section under them.
    /// Between two planes the top of one plain block over `q` decides, when it is known.
    fn open_at(&self, f: &[Triangle], q: Point2, z: f64, from: usize) -> bool {
        let under = self.plane_under(z).filter(|(k, _)| *k >= from);
        if under.is_some_and(|(_, (z, at))| !self.island_holds(f, z, q, at)) {
            return true;
        }
        match self.tops(f).map(|t| t.over(q)) {
            Some(Over::Nothing) => true,
            Some(Over::Block { top, .. }) => z + LEVEL >= top,
            Some(Over::Unsure) | None => false,
        }
    }

    /// The highest plane at or under `z`, with its place in the list and its move.
    pub(super) fn plane_under(&self, z: f64) -> Option<(usize, (f64, usize))> {
        let k = self.planes.at.partition_point(|p| p.0 <= z).checked_sub(1)?;
        self.planes.at.get(k).map(|p| (k, *p))
    }

    fn tops(&self, f: &[Triangle]) -> Option<&ColumnTops> {
        self.threshold.tops.get_or_init(|| ColumnTops::new(f)).as_ref()
    }

    /// The first plane at or above q's island threshold. The island
    /// clause is a monotone threshold in z, not a scan (M2.5 E): `q`
    /// sits inside the plane-z island exactly while z < h(q) - the
    /// slice IS the part above z - so below the threshold every chord
    /// fails the island test whatever its reach or move index, and above
    /// it every chord clears iff it reaches. Binary-searched over log
    /// probed planes, no clones (`island_holds`).
    ///
    /// #9327: over one plain block of material the search starts at the top
    /// of the block, so it reads two or three sections and not one for each
    /// halving. The sections still decide: the start moves the cost only.
    /// Under an overhang they are not one step in z, and the answer would
    /// depend on the start, so there (and wherever [`ColumnTops`] is not
    /// sure, and on each mesh that is not one closed shell) the whole list is
    /// halved as before. So it is in the modes that do not read each plane
    /// anyway ([`reads_each_plane`]).
    pub(super) fn island_threshold(&self, q: Point2) -> usize {
        let Some(f) = self.cx().model else { return 0 };
        match self.threshold_start(f, q) {
            Some(start) => threshold_from(start, self.planes.at.len(), &|k| self.probe(f, q, k)),
            None => self.threshold_halved(f, q),
        }
    }

    /// Whether the section at the plane of cut `k` holds `q`.
    fn probe(&self, f: &[Triangle], q: Point2, k: usize) -> bool {
        self.threshold.probes.set(self.threshold.probes.get().saturating_add(1));
        self.planes.at.get(k).is_some_and(|&(z, at)| self.island_holds(f, z, q, at))
    }

    fn threshold_halved(&self, f: &[Triangle], q: Point2) -> usize {
        halved(0, self.planes.at.len(), &|k| self.probe(f, q, k))
    }

    /// The first plane at or above the top of the part over `q`, where the part
    /// there is one block that starts at or below the deepest plane.
    fn threshold_start(&self, f: &[Triangle], q: Point2) -> Option<usize> {
        if !reads_each_plane(self.cx().mode) {
            return None;
        }
        let deepest = self.planes.at.first()?.0;
        match self.tops(f)?.over(q) {
            Over::Nothing => Some(0),
            Over::Block { bottom, top } if bottom <= deepest => Some(self.planes.at.partition_point(|p| p.0 < top)),
            _ => None,
        }
    }
}

/// The modes in which law (c) reads the section at each cut plane
/// ([`super::sample_batch`]), so a plane that can not be read is named whatever
/// this search reads. In each other mode fewer reads could take that refusal
/// away. A new mode is not in the list until somebody proves it.
fn reads_each_plane(mode: Mode) -> bool {
    matches!(mode, Mode::Area | Mode::Boundary | Mode::Cone | Mode::Envelope)
}

/// The least `k` of `0..=len` that `holds` refuses, for a `holds` that is true
/// up to one step and false after it: from `start` the range doubles until it
/// has the step, and is then halved.
fn threshold_from(start: usize, len: usize, holds: &impl Fn(usize) -> bool) -> usize {
    let start = start.min(len);
    let (mut lo, mut hi) = (0usize, len);
    let mut stride = 1usize;
    if start < len && holds(start) {
        lo = start + 1;
        while lo < len {
            let k = lo.saturating_add(stride - 1).min(len - 1);
            if !holds(k) {
                hi = k;
                break;
            }
            lo = k + 1;
            stride = stride.saturating_mul(2);
        }
    } else {
        hi = start;
        while hi > 0 {
            let k = hi.saturating_sub(stride);
            if holds(k) {
                lo = k + 1;
                break;
            }
            hi = k;
            stride = stride.saturating_mul(2);
        }
    }
    halved(lo, hi, holds)
}

/// The step of [`threshold_from`] in `lo..=hi`, by halving.
fn halved(mut lo: usize, mut hi: usize, holds: &impl Fn(usize) -> bool) -> usize {
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if holds(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[cfg(test)]
#[path = "island_threshold_tests.rs"]
mod tests;
