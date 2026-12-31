//! The rest-material model the verifier's laws share - per-plane island sections and column surface heights; our own conservative approximation, stated in `verify`'s module law (split from `engine.rs` by M13.7; structure only).

use super::cut_index::{move_cuts, CutIndex};
pub(super) use super::cut_index::{Cut, Steps};
#[path = "island_cache.rs"]
mod island_cache;
use island_cache::IslandCache;
use super::island_threshold::{Planes, Threshold};
use super::laws::dist2_seg;
use super::slab::Slabs;
use super::slice_index::IndexedSlice;
use super::types::VerifyContext;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;

/// One path's rest-material view: the plane-section cache and the
/// cutting chords the column surface is read from.
pub(super) struct Rest<'c, 'a> {
    cx: &'c VerifyContext<'a>,
    /// The per-solid index ranges of `cx.model` when the model is a
    /// union of touching bodies (M13.11): every plane section below is
    /// read through `slice::material_above_of`, the 2D union of the
    /// bodies' own sections. Fewer than two ranges: one body, the
    /// plain slice, byte for byte.
    bodies: &'c [std::ops::Range<usize>],
    /// Bounded edge-budget cache of per-plane indexed slices (#3615, #7515).
    /// `None` tombstones are never evicted so a failed slice fails closed once (#7677).
    island_cache: IslandCache,
    failed_slice: Cell<Option<(usize, f64)>>,
    law_failed: Cell<bool>,
    /// The model's prismatic Z slabs (#3831, [`Slabs`]), found on the
    /// first section asked. `None` inside reads every plane on its own -
    /// the plane-exact reading the tests compare against.
    slabs: OnceCell<Option<Slabs>>,
    /// One section per prismatic slab (#3831): every plane of such a
    /// slab is the same point set, so a ramp that ends each move at a Z
    /// of its own sections the slab once, not once per move. Only a
    /// section that sliced is kept: a failed one is asked again at each
    /// plane, as before. A flat plane's own section is never kept here.
    slab_cache: RefCell<HashMap<usize, Rc<IndexedSlice>>>,
    /// The planes the path cuts flat at (a cutting move with one Z), by
    /// their bits (#3831). Each keeps its own section, so a level ladder
    /// reads exactly what it always read; only the planes between them -
    /// the ends of a ramp's or a helix's moves - share the slab's section.
    flat: HashSet<u64>,
    /// The model sections sliced so far (#3831), counted always - one
    /// integer add - and read only by the tests.
    sliced: Cell<usize>,
    /// Cutting (non-rapid) XY segments with the level they cut at
    /// ([`move_cuts`]): a flat move's whole disc sweep clears its column
    /// down to its Z; a ramp or a helix claims only its shallower end
    /// over its span, and its deeper end point at that end's Z (#4695)
    /// (plunges are degenerate segments at their XY, arcs contribute
    /// their chords - all within chord_tol of the true arc).
    /// Deepest plane first, so `surface`'s first reach is its deepest
    /// reach - the min the law always asked for, found without a scan.
    /// Each chord carries its move's index (M13.7 cut order): a move is
    /// judged only against the chords cut BEFORE it, never against
    /// stock a later move removes.
    cut: Vec<Cut>,
    /// The planes that [`Self::island_threshold`] reads.
    pub(super) planes: Planes,
    /// The chords' grid broad phase (M13.7 cut order): with order a
    /// query can no longer stop at the first in-reach chord, so it walks
    /// only the chords that can reach its column.
    pub(super) index: CutIndex,
    /// What [`Self::island_threshold`] keeps (#9327).
    pub(super) threshold: Threshold,
    /// The stock hidden under overhangs per plane (M13.7 B) - read by
    /// [`super::hidden`]; `None` is a failed slice, failing closed.
    pub(super) hidden_cache: RefCell<HashMap<u64, Option<Rc<super::hidden::Hidden>>>>,
    /// ALL part material at or above a plane, projected (the
    /// generators' islands law, `slice::material_overhead`), per
    /// plane, read by the posed rapid reading ([`super::rapids_posed`]);
    /// `None` is a failed slice, failing closed.
    overhead_cache: RefCell<HashMap<u64, Option<Rc<Region>>>>,
    /// The top of the raw stock over a point ([`super::raw_top`]).
    pub(super) raw: super::raw_top::RawTop,
    /// The active cutter profile for lowering cut columns (#9658).
    cutter: super::probe::Lift,
    /// How high that cutter stands over its tip at its rim.
    pub(super) max_lift: f64,
    /// For each move: the height of its cut on a slope is known ([`Cut::sure`]).
    upright: Vec<bool>,
}

impl<'c, 'a> Rest<'c, 'a> {
    pub(super) fn new(
        path: &Toolpath,
        cx: &'c VerifyContext<'a>,
        chord_tol: f64,
        bodies: &'c [std::ops::Range<usize>],
    ) -> Self {
        // #1444: an undercut head cuts under a roof - no column is cleared.
        let clears = cx.mode != super::types::Mode::Undercut;
        let cutter = super::Cutter::judged(cx.tool, cx.cutter);
        // #9658: a slope is read at its own height only where the shape of the cut is known.
        let tip = |c: &super::Cutter| (c.corner_r, c.tip_angle, c.outline, c.undercut, c.pilot);
        let stated = cx.cutter.is_some_and(|c| tip(&c) == tip(&cutter));
        let upright: Vec<bool> = super::midpose::poses(path).into_iter().map(|p| stated && !super::rapids_posed::leaning(p)).collect();
        let sure = |i: usize| upright.get(i).is_some_and(|u| *u);
        let mut cut: Vec<Cut> = path
            .moves
            .iter()
            .enumerate()
            .filter(|(_, m)| clears && m.kind != MoveKind::Rapid)
            .flat_map(|(i, m)| move_cuts(m, chord_tol, i).into_iter().map(move |c| (i, c)))
            .map(|(i, c)| Cut { sure: sure(i), ..c })
            .collect();
        cut.sort_by(|a, b| a.z_min().total_cmp(&b.z_min()));
        let index = CutIndex::new(&cut, cx.tool.radius + 1e-9);
        let flat = path
            .moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid && m.from.z == m.to.z)
            .map(|m| m.to.z.to_bits())
            .collect();
        Self {
            cx,
            bodies,
            island_cache: IslandCache::new(),
            slabs: OnceCell::new(),
            slab_cache: RefCell::new(HashMap::new()),
            flat,
            sliced: Cell::new(0),
            planes: Planes::of(&cut),
            cut,
            index,
            threshold: Threshold::default(),
            raw: Default::default(),
            hidden_cache: RefCell::new(HashMap::new()),
            overhead_cache: RefCell::new(HashMap::new()),
            failed_slice: Cell::new(None),
            law_failed: Cell::new(false),
            max_lift: cutter.lift_at(cx.tool.radius),
            cutter: super::probe::Lift::of(cutter),
            upright,
        }
    }

    pub(super) fn note_failed(&self, at: usize, z: f64) {
        self.law_failed.set(true);
        if self.failed_slice.get().is_none() { self.failed_slice.set(Some((at, z))); }
    }
    pub(super) fn failed_slice(&self) -> Option<(usize, f64)> { self.failed_slice.get() }
    pub(super) fn law_failed(&self) -> bool { self.law_failed.get() }
    pub(super) fn clear_law_failed(&self) { self.law_failed.set(false); }

    /// Whether part material stands at or above (q, `h`): the section
    /// at `h` united with the shadow of what hangs over it. `None` is
    /// no model or a failed slice - the caller fails closed.
    pub(super) fn part_over(&self, q: Point2, h: f64, at: usize) -> Option<bool> {
        let f = self.cx.model?;
        if !h.is_finite() {
            return None;
        }
        let key = h.to_bits();
        let hit = self.overhead_cache.borrow().get(&key).cloned();
        let region = hit.unwrap_or_else(|| {
            let fresh = crate::geometry::slice::material_overhead_of(f, self.bodies, h).ok().map(Rc::new);
            self.overhead_cache.borrow_mut().entry(key).or_insert_with(|| fresh.clone());
            fresh
        });
        if region.is_none() { self.note_failed(at, h); }
        region.map(|r| r.contains(q))
    }

    /// The context the laws are judged in.
    pub(super) fn cx(&self) -> &VerifyContext<'a> {
        self.cx
    }

    /// The cutter whose profile the cuts left (#9658).
    pub(super) fn cutter(&self) -> &super::probe::Lift { &self.cutter }
    /// The cutting chords, deepest plane first.
    pub(super) fn cut(&self) -> &[Cut] {
        &self.cut
    }

    /// The cached indexed slice at plane `z` (one region, one exact point
    /// index). `None` is a failed slice, memoized so it fails closed on every
    /// later read too. A plane in a prismatic slab of the context's model
    /// (#3831) that the path does not cut flat at reads the slab's one
    /// section: the first such plane that sliced stands for them all.
    pub(super) fn island_slice(&self, facets: &[Triangle], z: f64, at: usize) -> Option<Rc<IndexedSlice>> {
        if !z.is_finite() {
            return None;
        }
        let key = z.to_bits();
        if let Some(hit) = self.island_cache.get(key) {
            if hit.is_none() { self.note_failed(at, z); }
            return hit;
        }
        let slab = self.slab_of(facets, z).filter(|_| !self.flat.contains(&key));
        let shared = slab.and_then(|k| self.slab_cache.borrow().get(&k).cloned());
        let fresh = shared.or_else(|| {
            self.sliced.set(self.sliced.get().saturating_add(1));
            let s = crate::geometry::slice::material_above_of(facets, self.bodies, z)
                .ok()
                .map(|r| Rc::new(IndexedSlice::new(r)))?;
            if let Some(k) = slab { self.slab_cache.borrow_mut().entry(k).or_insert_with(|| s.clone()); }
            Some(s)
        });
        self.island_cache.insert(key, fresh.clone(), slab.is_some());
        if fresh.is_none() { self.note_failed(at, z); }
        fresh
    }

    /// The prismatic slab of the context's model that holds plane `z`
    /// (#3831). Only `cx.model` itself is placed: any other facet slice
    /// is sectioned plane by plane.
    fn slab_of(&self, facets: &[Triangle], z: f64) -> Option<usize> {
        let model = self.cx.model?;
        if !std::ptr::eq(model, facets) {
            return None;
        }
        self.slabs.get_or_init(|| Some(Slabs::new(model))).as_ref()?.of(z)
    }

    /// The section whose vertices law (c) samples at plane `z`.
    /// A shared slab preserves geometric membership, but not the vertices
    /// or their mean that `boundary_samples` nudges toward. No replacement
    /// sample set proves coverage of those points, so section each such
    /// plane exactly. Other planes reuse their exact cached section.
    pub(super) fn reach_slice(&self, facets: &[Triangle], z: f64, at: usize) -> Option<Rc<IndexedSlice>> {
        let s = self.island_slice(facets, z, at)?;
        if !self.slab_cache.borrow().values().any(|v| Rc::ptr_eq(v, &s)) {
            return Some(s);
        }
        self.sliced.set(self.sliced.get().saturating_add(1));
        let exact = crate::geometry::slice::material_above_of(facets, self.bodies, z)
            .ok()
            .map(|r| Rc::new(IndexedSlice::unindexed(r)));
        if exact.is_none() { self.note_failed(at, z); }
        exact
    }

    /// How many model sections were sliced (#3831); the tests read it.
    #[cfg(test)]
    pub(super) fn sliced(&self) -> usize {
        self.sliced.get()
    }

    /// This rest with every plane sectioned on its own, as before #3831:
    /// the reference the tests compare the slab reading against. It halves the
    /// whole list for each island threshold also, as before #9327.
    #[cfg(test)]
    pub(super) fn plane_exact(self) -> Self {
        Self { slabs: OnceCell::from(None), threshold: Threshold::halving(), ..self }
    }

    /// The model's section strictly above plane `z` (cached).
    pub(super) fn islands_at(&self, facets: &[Triangle], z: f64, at: usize) -> Option<Region> {
        self.island_slice(facets, z, at).map(|s| s.region().clone())
    }

    /// Whether the cached slice at plane `z` holds `q`, without cloning the
    /// plane's region to ask it (M2.5 E): `surface`'s binary search and
    /// `part_at` probe thousands of cached slices per program. The Y-slab
    /// index (#3615) answers exactly `Region::contains` for `q`, reading only
    /// the edges that cross `q.y`.
    pub(super) fn island_holds(&self, facets: &[Triangle], z: f64, q: Point2, at: usize) -> bool {
        self.island_slice(facets, z, at).is_none_or(|s| s.contains(q))
    }

    /// Material footprint for the reach laws: the stock prism when given,
    /// the region standing in for it otherwise.
    pub(super) fn in_stock(&self, q: Point2) -> bool {
        let cx = self.cx;
        cx.stock.map_or_else(|| cx.region.contains(q), |s| s.contains(q))
    }

    /// m(q) before move `upto`: the surface height of remaining material
    /// in q's column once every chord of a move index below `upto` has
    /// cut (M13.7 cut order) - a move is judged against the cuts before
    /// it, never against stock a later move removes. The index filter
    /// only shrinks the clearing set, so the height only rises: a
    /// verdict can gain a conviction from it, never lose one.
    /// A model-driven path adds one clause (M2.1a): a chord at plane z
    /// cleared q's column only if the section at z does not hold q -
    /// cutting around an island removes nothing inside it, and the
    /// staircase's top is the shallower plane that did reach. Sections
    /// are monotone in z, so the island test is a point-in-region on a
    /// cached slice, run only for chords that are already within reach.
    pub(super) fn surface_before(&self, q: Point2, upto: usize) -> f64 {
        self.surface_under(q, upto, self.cx.stock_top_z)
    }

    /// [`Self::surface_before`] with `top` as the height of the uncut stock over
    /// q, where a law knows it better than the one top of the context (#9335).
    pub(super) fn surface_under(&self, q: Point2, upto: usize, top: f64) -> f64 {
        // The walk is tip-z ascending and `lift_at >= 0`, so once `c.z_min() >= best`
        // no later chord can lower the column further.
        let mut best = top;
        let from = self.island_threshold(q);
        for c in self.open_cuts(q, from) {
            if c.z_min() >= best {
                break;
            }
            if c.move_idx < upto
                && let Some(z) = self.left(c, q, best).filter(|z| *z < best)
                && let Some(z) = self.opened(c, q, z, from)
            {
                best = best.min(z);
            }
        }
        best
    }

    /// [`Self::surface_before`] as if each cut left its tip plane: no higher than the stock.
    pub(super) fn tips_before(&self, q: Point2, upto: usize) -> f64 {
        let reach = self.cx.tool.radius + 1e-9;
        let open = |c: &Cut| self.cx.model.is_none_or(|f| !self.island_holds(f, c.z_max(), q, c.move_idx));
        let cuts = self.near(q, 0).filter(|c| c.move_idx < upto && dist2_seg(q, c.a, c.b) <= reach * reach && open(c));
        cuts.map(Cut::z_max).fold(self.cx.stock_top_z, f64::min)
    }

    /// `before` (q's surface after the completed moves, [`Steps::before`]
    /// or [`Self::surface_before`]) less the current straight prefix.
    /// Material ahead of the sampled tip must still stand (#4696). The
    /// prefix holds up to two cuts (#5074): its span at the shallower Z
    /// and the tip's own position at its own Z, both from [`reach_cut`]
    /// in [`super::reach_points`]; each column reads the deepest one
    /// that reaches it, so a verdict can gain a conviction, never lose
    /// one.
    pub(super) fn less_partial(&self, q: Point2, before: f64, partial: Option<&[Cut]>) -> f64 {
        let mut acc = before;
        for c in partial.unwrap_or_default() {
            let c = self.known(c);
            if let Some(z) = self.left(&c, q, acc).filter(|z| *z < acc)
                && let Some(z) = self.opened(&c, q, z, 0)
            {
                acc = acc.min(z);
            }
        }
        acc
    }

    /// A cut of the run so far, with what the path knows of its tool ([`Cut::sure`]).
    pub(super) fn known(&self, c: &Cut) -> Cut {
        Cut { sure: self.upright.get(c.move_idx).is_some_and(|u| *u), ..*c }
    }

    /// q's whole cut-order staircase (see [`Steps`]), for a reader that
    /// memoizes one column across many moves (law (c3)'s path-wide
    /// memo). Collected and sorted ascending by move index with strictly
    /// decreasing cleared Z so [`Steps::before`] agrees with
    /// [`Self::surface_before`] for every `upto`.
    pub(super) fn surface_steps(&self, q: Point2) -> Steps {
        let from = self.island_threshold(q);
        let mut hits: Vec<(usize, f64, &Cut)> =
            self.open_cuts(q, from).filter_map(|c| self.left(c, q, self.cx.stock_top_z).map(|z| (c.move_idx, z, c))).collect();
        if hits.is_empty() {
            return Steps { steps: Vec::new(), top: self.cx.stock_top_z };
        }
        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let mut steps: Vec<(usize, f64)> = Vec::new();
        let mut min_z = self.cx.stock_top_z;
        for (m, z, c) in hits {
            if z < min_z
                && let Some(z) = self.opened(c, q, z, from).filter(|z| *z < min_z)
            {
                steps.push((m, z));
                min_z = z;
            }
        }
        Steps { steps, top: self.cx.stock_top_z }
    }

    /// The chords from z-sorted position `from` up that can reach q's
    /// column ([`CutIndex::near`]), deepest plane first.
    pub(super) fn near(&self, q: Point2, from: usize) -> impl Iterator<Item = &Cut> + '_ {
        self.index.near(q, from).filter_map(|k| self.cut.get(k))
    }

    pub(super) fn near_capsule(&self, a: Point2, b: Point2, d: f64) -> Vec<usize> { self.index.near_capsule(a, b, d) }

    /// How high `c` leaves the stock at `q` when it reaches `q`, the part not asked. What
    /// is over `under` for certain reads as no end ([`Cut::left_at`]).
    fn left(&self, c: &Cut, q: Point2, under: f64) -> Option<f64> {
        c.left_at(q, self.cx.tool.radius, &self.cutter, under)
    }

    /// The height to which `c` cleared the column of `q`: it reaches `q`, and the
    /// part leaves the column open there ([`Self::opened`]).
    pub(super) fn clears_at(&self, c: &Cut, q: Point2) -> Option<f64> {
        self.opened(c, q, self.left(c, q, f64::INFINITY)?, 0)
    }

    /// [`Self::clears_at`] with the tip of a slope at its high end, and no cut under
    /// the plane `from` ([`Self::island_threshold`]).
    pub(super) fn clears_high(&self, c: &Cut, q: Point2, from: usize) -> Option<f64> {
        self.opened(c, q, self.left(&Cut { za: c.z_max(), zb: c.z_max(), ..*c }, q, f64::INFINITY)?, from)
    }
}
