//! Where the part ends over one XY point (#9327): the facets over the point, found through a uniform grid (Franklin 1989, "Uniform grids"), and the plane of the one that faces up - the vertical ray cast of computational-geometry textbooks on our own mesh.
//!
//! [`super::rest::Rest`] looks for the first cut plane whose section leaves a
//! point open. It halves the whole list of planes, and each step slices or reads
//! a section. Where the material over the point is one plain block, the sections
//! hold the point at each plane of the block and at no plane above it, so the
//! search has one answer and can start next to it. [`ColumnTops::over`] says
//! when that is so. It names no height where it is not sure: an overhang, a
//! second block, a point near an edge of a facet, an unreadable mesh.
//!
//! All this holds for one closed shell only ([`outward_shells`]): there a vertical
//! line through the point must cross a facet to get into the material. Walls with
//! no lids still give solid sections, with no facet over or under the points in
//! them, and walls with two sides have sections that can not be read. So
//! [`ColumnTops::over`] is not sure of each other mesh, one of two bodies too.
//!
//! **How high the part stands over a point is a different question** (#9658), and
//! "not sure" is no answer to it: a law that then takes the part to stand there
//! holds a right program at each edge of a facet. [`ColumnTops::highest`] answers
//! with a number: the highest facet over the point or beside it. At an edge that is
//! the height of the metal next to the point; with two bodies, or under a slab, it is
//! the top of them all, so it never reads low. It is that for closed shells of any
//! number ([`ColumnTops::closed`]). For an open mesh the caller asks a section too.

use super::stock_top_shell::outward_shells;
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// A point nearer than this to the edge of a facet is not placed, mm. It is
/// far above the probes of the slicer (some millionths) and far below the
/// nudge of the boundary samples (0.05).
const EDGE: f64 = 1.0e-4;
/// A facet that is narrower than this in the plan, mm, is a wall.
const FLAT: f64 = 1.0e-9;
/// Cells per axis at most.
const MAX_SIDE: usize = 256;
/// The grid files at most this many entries for each facet; a coarser grid
/// is taken until it does.
const FILED: usize = 16;

/// The material over one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Over {
    /// No facet lies over or under the point. The mesh is one closed shell, so no
    /// section holds the point.
    Nothing,
    /// One block of material.
    Block { bottom: f64, top: f64 },
    /// Not one plain block, or too near an edge to say.
    Unsure,
}

pub(super) struct ColumnTops {
    facets: Vec<Triangle>,
    x0: f64,
    y0: f64,
    cell: f64,
    side: usize,
    cells: Vec<Vec<u32>>,
    /// The closed, outward shells of the mesh; `None` when it is not made of such.
    shells: Option<usize>,
    /// The highest corner.
    summit: f64,
}

/// The XY box of `t`, grown by [`EDGE`].
fn span(t: &Triangle) -> [f64; 4] {
    [
        t.a.x.min(t.b.x).min(t.c.x) - EDGE,
        t.a.y.min(t.b.y).min(t.c.y) - EDGE,
        t.a.x.max(t.b.x).max(t.c.x) + EDGE,
        t.a.y.max(t.b.y).max(t.c.y) + EDGE,
    ]
}

/// The highest corner of `t`.
fn peak(t: &Triangle) -> f64 {
    t.a.z.max(t.b.z).max(t.c.z)
}

/// Whether `t` has no area in the plan. In a closed shell the facets beside it are
/// over the same points, so it says nothing of a height.
fn is_wall(t: &Triangle) -> bool {
    let (u, v) = ((t.b.x - t.a.x, t.b.y - t.a.y), (t.c.x - t.a.x, t.c.y - t.a.y));
    let long = u.0.hypot(u.1).max(v.0.hypot(v.1));
    (u.0 * v.1 - u.1 * v.0).abs() <= FLAT * long
}

/// The height of `t` over `q`. A point beside it, within [`EDGE`] in the plan, gets the
/// highest point of its edges that is so near.
fn height_at(t: &Triangle, q: Point2) -> Option<f64> {
    let b = span(t);
    if q.x < b[0] || q.x > b[2] || q.y < b[1] || q.y > b[3] || is_wall(t) {
        return None;
    }
    let n = t.normal();
    let (mut inside, mut beside) = (true, None);
    for (p, r) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
        let (ex, ey) = (r.x - p.x, r.y - p.y);
        inside &= (ex * (q.y - p.y) - ey * (q.x - p.x)) * n.z >= 0.0;
        let len2 = ex * ex + ey * ey;
        let s = if len2 > 0.0 { (((q.x - p.x) * ex + (q.y - p.y) * ey) / len2).clamp(0.0, 1.0) } else { 0.0 };
        if (p.x + ex * s - q.x).hypot(p.y + ey * s - q.y) <= EDGE {
            let z = p.z + (r.z - p.z) * s;
            beside = Some(beside.map_or(z, |b: f64| b.max(z)));
        }
    }
    let over = inside.then(|| t.a.z - (n.x * (q.x - t.a.x) + n.y * (q.y - t.a.y)) / n.z);
    // The plane of a facet that is almost a wall can go past its corners by a rounding.
    over.map(|z| if z.is_finite() { z.min(peak(t)) } else { peak(t) }).into_iter().chain(beside).reduce(f64::max)
}

impl ColumnTops {
    /// A mesh that [`Self::over`] can place points in: `None` for each other one.
    #[cfg(test)]
    pub(super) fn new(facets: &[Triangle]) -> Option<Self> {
        Self::of(facets).filter(|t| t.shells == Some(1))
    }

    /// `None` for a mesh that is empty, not finite, or too large to number.
    pub(super) fn of(facets: &[Triangle]) -> Option<Self> {
        u32::try_from(facets.len()).ok()?;
        let mut all = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for t in facets {
            if ![t.a, t.b, t.c].iter().all(|p| p.is_finite()) {
                return None;
            }
            let b = span(t);
            all = [all[0].min(b[0]), all[1].min(b[1]), all[2].max(b[2]), all[3].max(b[3])];
        }
        let width = (all[2] - all[0]).max(all[3] - all[1]);
        if !(width.is_finite() && width > 0.0) {
            return None;
        }
        let shells = outward_shells(facets);
        let summit = facets.iter().map(peak).fold(f64::NEG_INFINITY, f64::max);
        let mut side = ((facets.len() as f64).sqrt() as usize).clamp(1, MAX_SIDE);
        loop {
            let mut grid = Self { facets: Vec::new(), x0: all[0], y0: all[1], cell: width / side as f64, side, cells: Vec::new(), shells, summit };
            let filed: usize = facets.iter().map(|t| { let (x, y) = grid.range(t); x.len() * y.len() }).sum();
            if side > 1 && filed > FILED.saturating_mul(facets.len()) {
                side /= 2;
                continue;
            }
            let mut cells = vec![Vec::new(); side * side];
            for (k, t) in (0u32..).zip(facets) {
                let (xs, ys) = grid.range(t);
                for iy in ys {
                    for ix in xs.clone() {
                        if let Some(c) = cells.get_mut(iy * side + ix) {
                            c.push(k);
                        }
                    }
                }
            }
            grid.cells = cells;
            grid.facets = facets.to_vec();
            return Some(grid);
        }
    }

    /// The cell of `v` along one axis from `from`; it never decreases with `v`.
    fn at(&self, v: f64, from: f64) -> usize {
        (((v - from) / self.cell).max(0.0) as usize).min(self.side - 1)
    }

    fn range(&self, t: &Triangle) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let b = span(t);
        (self.at(b[0], self.x0)..self.at(b[2], self.x0) + 1, self.at(b[1], self.y0)..self.at(b[3], self.y0) + 1)
    }

    /// Whether each body of the mesh is a closed shell: then no facet over a point is no
    /// metal over it.
    pub(super) fn closed(&self) -> bool {
        self.shells.is_some()
    }

    /// The highest point of the mesh.
    pub(super) fn summit(&self) -> f64 {
        self.summit
    }

    /// The highest that a facet stands over `q`, or beside it within [`EDGE`].
    pub(super) fn highest(&self, q: Point2) -> Option<f64> {
        let list = self.cells.get(self.at(q.y, self.y0) * self.side + self.at(q.x, self.x0));
        let near = list.into_iter().flatten().filter_map(|&k| self.facets.get(k as usize));
        near.filter_map(|t| height_at(t, q)).reduce(f64::max)
    }

    /// A height that [`Self::highest`] is not over at any point within `r` of `q`.
    pub(super) fn highest_near(&self, q: Point2, r: f64) -> Option<f64> {
        let (xs, ys) = (self.at(q.x - r, self.x0)..=self.at(q.x + r, self.x0), self.at(q.y - r, self.y0)..=self.at(q.y + r, self.y0));
        if !(q.x.is_finite() && q.y.is_finite() && r.is_finite()) || xs.end() - xs.start() > 2 || ys.end() - ys.start() > 2 {
            return Some(self.summit); // many facets: the square is split anyway
        }
        let cells = ys.flat_map(|iy| xs.clone().filter_map(move |ix| self.cells.get(iy * self.side + ix)));
        let near = cells.flatten().filter_map(|&k| self.facets.get(k as usize));
        near.filter_map(|t| {
            let b = span(t);
            let apart = q.x + r < b[0] || q.x - r > b[2] || q.y + r < b[1] || q.y - r > b[3];
            if apart || is_wall(t) {
                return None;
            }
            let n = t.normal();
            let plane = t.a.z - (n.x * (q.x - t.a.x) + n.y * (q.y - t.a.y)) / n.z + n.x.hypot(n.y) / n.z.abs() * (r + EDGE);
            // `min` drops a number that is none.
            Some(peak(t).min(plane))
        })
        .reduce(f64::max)
    }

    /// The material over `q`.
    pub(super) fn over(&self, q: Point2) -> Over {
        if !(self.shells == Some(1) && q.x.is_finite() && q.y.is_finite()) {
            return Over::Unsure;
        }
        let list = self.cells.get(self.at(q.y, self.y0) * self.side + self.at(q.x, self.x0));
        let (mut top, mut bottom) = (None, None);
        for t in list.into_iter().flatten().filter_map(|&k| self.facets.get(k as usize)) {
            let b = span(t);
            if q.x < b[0] || q.x > b[2] || q.y < b[1] || q.y > b[3] {
                continue;
            }
            // Twice the signed area of (q, edge), over the edge's length: the
            // distance to each edge, positive inside a facet that faces up.
            let mut near = false;
            let (mut plus, mut minus) = (true, true);
            for (p, r) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let (ex, ey) = (r.x - p.x, r.y - p.y);
                let len = ex.hypot(ey);
                let d = if len > 0.0 { (ex * (q.y - p.y) - ey * (q.x - p.x)) / len } else { 0.0 };
                near |= d.abs() <= EDGE;
                plus &= d > -EDGE;
                minus &= d < EDGE;
            }
            if !plus && !minus {
                continue;
            }
            if near {
                return Over::Unsure;
            }
            let n = t.normal();
            let z = t.a.z - (n.x * (q.x - t.a.x) + n.y * (q.y - t.a.y)) / n.z;
            let side = if plus { &mut top } else { &mut bottom };
            if !z.is_finite() || side.replace(z).is_some() {
                return Over::Unsure;
            }
        }
        match (bottom, top) {
            (None, None) => Over::Nothing,
            (Some(bottom), Some(top)) if bottom < top => Over::Block { bottom, top },
            _ => Over::Unsure,
        }
    }
}

#[cfg(test)]
#[path = "column_top_tests.rs"]
pub(super) mod tests;
