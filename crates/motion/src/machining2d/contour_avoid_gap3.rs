//! The gap of a flat cut to each "Do not touch" item, in 3D (#8738), read with
//! the verifier of the items for the full tool. Each item of the operation
//! counts, at each height: also one whose top lies under the cut and one that
//! stands over the holder. Such an item has no keep-out at the cut.
//! Provenance: our own bisection on `AvoidSpec::hits_named` and the distance of
//! two upright boxes; no vendor material consulted.

use camcraft_sim::verify::{AvoidItem, AvoidSpec, Cutter, Warning};

use crate::cl::{Move, Toolpath};
use crate::geometry::{Point3, Triangle};

/// How near (mm) the bisection comes to the gap.
const GAP_EPS: f64 = 1e-6;

/// A flat cut, and a box in XY that holds it.
pub(super) struct Cut {
    mv: Move,
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Cut {
    pub(super) fn line(m: &Move) -> Self {
        let (a, b) = (m.from, m.to);
        Self { mv: *m, lo: [a.x.min(b.x), a.y.min(b.y)], hi: [a.x.max(b.x), a.y.max(b.y)] }
    }

    /// The arc `m`, no point of it more than `off` (mm) from `lines`.
    pub(super) fn arc(m: &Move, lines: &[Cut], off: f64) -> Self {
        let mut out = Self::line(m);
        for l in lines {
            for k in 0..2 {
                out.lo[k] = out.lo[k].min(l.lo[k] - off);
                out.hi[k] = out.hi[k].max(l.hi[k] + off);
            }
        }
        out
    }
}

/// A facet or an edge of an item.
#[derive(Clone, Copy)]
enum Part {
    Tri(Triangle),
    Edge([f64; 3], [f64; 3]),
}

/// An upright box.
#[derive(Clone, Copy)]
struct Bounds {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Bounds {
    fn of(pts: &[[f64; 3]]) -> Self {
        let mut out = Self { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
        for p in pts {
            for k in 0..3 {
                out.lo[k] = out.lo[k].min(p[k]);
                out.hi[k] = out.hi[k].max(p[k]);
            }
        }
        out
    }
}

struct Item {
    parts: Vec<(Part, Bounds)>,
    all: Bounds,
}

/// Each item of one operation, and the tool that must keep away from them.
pub(super) struct Items {
    items: Vec<Item>,
    cutter: Cutter,
    bands: Vec<(f64, f64, f64)>,
}

impl Items {
    pub(super) fn of(avoid: &AvoidSpec) -> Self {
        let xyz = |p: Point3| [p.x, p.y, p.z];
        let item = |it: &AvoidItem| {
            let tris = it.tris.iter().map(|&t| (Part::Tri(t), Bounds::of(&[xyz(t.a), xyz(t.b), xyz(t.c)])));
            let edges = it.edges.iter().map(|&(p, q)| (Part::Edge(p, q), Bounds::of(&[p, q])));
            let parts: Vec<_> = tris.chain(edges).collect();
            let ends: Vec<_> = parts.iter().flat_map(|(_, b)| [b.lo, b.hi]).collect();
            Item { all: Bounds::of(&ends), parts }
        };
        let items = avoid.items.iter().map(item).filter(|it| !it.parts.is_empty()).collect();
        Self { items, cutter: avoid.cutter, bands: avoid.tool_bands() }
    }

    /// The least gap (mm) of the tool on `lines` to each item, or up to
    /// [`GAP_EPS`] more. `None` when a gap cannot be read.
    pub(super) fn least(&self, lines: &[Cut]) -> Option<Vec<f64>> {
        self.items.iter().map(|it| self.least_to(it, lines)).collect()
    }

    /// Is `cut` not nearer to any item than the gaps in `least`?
    pub(super) fn keeps(&self, cut: &Cut, least: &[f64]) -> Option<bool> {
        for (it, &g) in self.items.iter().zip(least) {
            if self.far(cut, &it.all) < g && self.short(&it.parts, cut, g)?.is_some() {
                return Some(false);
            }
        }
        Some(true)
    }

    /// Which of `lines` come nearer to an item than its gap in `least` and `by`
    /// (mm) more.
    pub(super) fn near(&self, lines: &[Cut], least: &[f64], by: f64) -> Option<Vec<bool>> {
        let far = least.iter().map(|g| g + by).collect::<Vec<_>>();
        lines.iter().map(|l| self.keeps(l, &far).map(|k| !k)).collect()
    }

    /// The least gap to one item. A line whose box is not nearer than the least
    /// gap so far is out.
    fn least_to(&self, it: &Item, lines: &[Cut]) -> Option<f64> {
        let mut order: Vec<(f64, &Cut)> = lines.iter().map(|l| (self.far(l, &it.all), l)).collect();
        order.sort_by(|m, n| m.0.total_cmp(&n.0));
        let first = order.first()?.1;
        // The verifier is slow for a part that is nearer than the clearance it is
        // asked for. So the search starts at the gap to the nearest part alone.
        let front = it.parts.iter().min_by(|m, n| self.far(first, &m.1).total_cmp(&self.far(first, &n.1)))?;
        let mut least = self.gap(std::slice::from_ref(front), first, self.at_most(first, front) + GAP_EPS)?;
        for (far, l) in order {
            if far >= least {
                break;
            }
            least = self.gap(&it.parts, l, least)?;
        }
        Some(least)
    }

    /// The gap of the tool on `l` to `parts`, or up to [`GAP_EPS`] more; `cap`
    /// when it is not less than that.
    fn gap(&self, parts: &[(Part, Bounds)], l: &Cut, cap: f64) -> Option<f64> {
        let Some(s) = self.short(parts, l, cap)? else {
            return Some(cap);
        };
        // The verifier's shortfall at a clearance is never less than the true
        // one, so the clearance less the shortfall is a lower end. Beside an
        // upright wall it is the gap itself: that is the first question.
        let (mut lo, mut hi) = ((cap - s).max(0.0), cap);
        let mut c = lo + GAP_EPS;
        while hi - lo > GAP_EPS {
            match self.short(parts, l, c)? {
                Some(s) => {
                    hi = c;
                    lo = lo.max(c - s);
                }
                None => lo = c,
            }
            c = 0.5 * (lo + hi);
        }
        Some(hi)
    }

    /// The verifier's largest shortfall on `l` at the clearance `c`, `Some(None)`
    /// for no hit, and `None` when it cannot judge.
    fn short(&self, parts: &[(Part, Bounds)], l: &Cut, c: f64) -> Option<Option<f64>> {
        let mut item = AvoidItem { label: String::new(), tris: Vec::new(), edges: Vec::new() };
        for (part, _) in parts.iter().filter(|(_, b)| self.far(l, b) <= c) {
            match *part {
                Part::Tri(t) => item.tris.push(t),
                Part::Edge(p, q) => item.edges.push((p, q)),
            }
        }
        if item.tris.is_empty() && item.edges.is_empty() {
            return Some(None);
        }
        let path = Toolpath::new(vec![l.mv]);
        let hits = AvoidSpec { items: vec![item], cutter: self.cutter, clearance: c }.hits_named(&path, 0.0).ok()?;
        let shorts = hits.into_iter().filter_map(|(w, _)| if let Warning::AvoidHit { short_mm, .. } = w { Some(short_mm) } else { None });
        Some(shorts.reduce(f64::max))
    }

    /// A distance (mm) that the tool on `l` surely keeps to all in `b`: the box of
    /// the cut against `b`, less the radius of each part of the tool.
    fn far(&self, l: &Cut, b: &Bounds) -> f64 {
        let off = |k: usize, lo: f64, hi: f64| (b.lo[k] - hi).max(lo - b.hi[k]).max(0.0);
        let (xy, z) = (off(0, l.lo[0], l.hi[0]).hypot(off(1, l.lo[1], l.hi[1])), l.mv.from.z);
        let band = |&(z0, z1, r): &(f64, f64, f64)| (xy - r).max(0.0).hypot(off(2, z + z0, z + z1));
        self.bands.iter().map(band).fold(f64::INFINITY, f64::min)
    }

    /// A distance (mm) that the gap of `l` to `part` does not pass: the one of a
    /// point of `part` to the axis of the tool at the start of `l`.
    fn at_most(&self, l: &Cut, (part, _): &(Part, Bounds)) -> f64 {
        let p = match *part {
            Part::Tri(t) => [t.a.x, t.a.y, t.a.z],
            Part::Edge(p, _) => p,
        };
        let at = l.mv.from;
        let off = |&(z0, z1, _): &(f64, f64, f64)| (at.z + z0 - p[2]).max(p[2] - at.z - z1).max(0.0);
        (at.x - p[0]).hypot(at.y - p[1]).hypot(self.bands.iter().map(off).fold(f64::INFINITY, f64::min))
    }
}

#[cfg(test)]
#[path = "contour_avoid_gap3_tests.rs"]
mod tests;
