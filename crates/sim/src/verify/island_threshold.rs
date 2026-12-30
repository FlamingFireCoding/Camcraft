//! The height at which the part ends over one column, as a place in the z-sorted cut list (split from `rest.rs`, #9327) - binary search and the galloping search of Bentley & Yao 1976 ("An almost optimal algorithm for unbounded searching") on our own rest model.

use super::column_top::{ColumnTops, Over};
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
    /// The cuts that can have cleared the column of `q`, deepest first: those
    /// in reach whose tip there is over [`Self::part_up_to`]. Each reader of a
    /// column takes them from here, so that all have one answer (#9658).
    pub(super) fn open_cuts(&self, q: Point2) -> impl Iterator<Item = &Cut> + '_ {
        let part = self.part_up_to(q);
        self.near(q, self.first_over(part)).filter(move |c| c.z_at(q) > part)
    }

    /// The first cut that has an end over `part`: no cut before it has one.
    pub(super) fn first_over(&self, part: f64) -> usize {
        self.planes.highest.partition_point(|z| z.partial_cmp(&part) != Some(std::cmp::Ordering::Greater))
    }

    /// The highest plane of the cuts at which the part is known to hold `q`: the
    /// one under [`Self::island_threshold`]. A cut there or under it clears
    /// nothing at `q`, also where its own section does not say so: a part with
    /// walls and no lids has no section under its walls.
    pub(super) fn part_up_to(&self, q: Point2) -> f64 {
        let under = self.island_threshold(q).checked_sub(1);
        under.and_then(|k| self.planes.at.get(k)).map_or(f64::NEG_INFINITY, |p| p.0)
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
        match self.threshold.tops.get_or_init(|| ColumnTops::new(f)).as_ref()?.over(q) {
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
