//! How near the whole tool comes to each "Do not touch" item (#8807): the
//! least gap of one set of moves, and whether other moves come nearer. Each
//! item counts at each height, also one whose top lies under the cut and one
//! that stands over the holder; such an item has no keep-out at the cut.
//! Provenance: our own bisection on `swept::pen_3d`, which says whether a gap
//! is at most a given one; the distance of two upright boxes is elementary.

use super::super::probe::Atom;
use super::super::swept::{self, Body};
use super::{AvoidSpec, p2arr};
use crate::cl::Move;

/// An arc is read as chords this near (mm) to it.
const SAG: f64 = 1e-4;
/// How near (mm) the search comes to a gap.
const GAP_EPS: f64 = 5e-5;

/// An upright box.
#[derive(Clone, Copy)]
struct Bounds {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Bounds {
    fn of<'a>(pts: impl IntoIterator<Item = &'a [f64; 3]>) -> Self {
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

/// A straight piece of a move: the tip goes from `a` to `b`, the tool upright.
struct Piece {
    a: [f64; 3],
    b: [f64; 3],
    all: Bounds,
}

/// The facets (3 points) and edges (2 points) of an item.
struct Part {
    p: [[f64; 3]; 3],
    n: usize,
    all: Bounds,
}

struct Item {
    parts: Vec<Part>,
    all: Bounds,
}

fn pieces(moves: &[Move]) -> Vec<Piece> {
    let chords = moves.iter().flat_map(|m| m.segments3(SAG));
    chords.map(|(a, b)| (p2arr(a), p2arr(b))).map(|(a, b)| Piece { a, b, all: Bounds::of([&a, &b]) }).collect()
}

/// A distance (mm) that the tool on a path in `l` surely keeps to all in `b`.
fn far(l: &Bounds, b: &Bounds, atoms: &[Atom]) -> f64 {
    let off = |k: usize, lo: f64, hi: f64| (b.lo[k] - hi).max(lo - b.hi[k]).max(0.0);
    let xy = off(0, l.lo[0], l.hi[0]).hypot(off(1, l.lo[1], l.hi[1]));
    let to = |a: &Atom| (xy - a.rho_max()).max(0.0).hypot(off(2, l.lo[2] + a.z0, l.hi[2] + a.z1));
    atoms.iter().map(to).fold(f64::INFINITY, f64::min)
}

/// Is the gap of the tool on `l` to `it` at most `m`?
fn within(l: &Piece, it: &Item, atoms: &[Atom], m: f64, pts: &mut Vec<[f64; 2]>) -> bool {
    let at = |p: [f64; 3]| [p[0] - l.a[0], p[1] - l.a[1], p[2] - l.a[2]];
    let d = at(l.b);
    it.parts.iter().filter(|q| far(&l.all, &q.all, atoms) <= m).any(|q| {
        let [a, b, c] = q.p.map(at);
        let body = if q.n == 3 { Body::new(&[a, b, c], d) } else { Body::from_edge(&[a, b], d) };
        atoms.iter().any(|atom| swept::pen_3d(&body, atom, m, 0.0, pts) >= 0.0)
    })
}

/// The least gap of the tool on `path` to `it`, or up to [`GAP_EPS`] more.
fn least(path: &[Piece], it: &Item, atoms: &[Atom], pts: &mut Vec<[f64; 2]>) -> f64 {
    let mut order: Vec<(f64, &Piece)> = path.iter().map(|l| (far(&l.all, &it.all, atoms), l)).collect();
    order.sort_by(|m, n| m.0.total_cmp(&n.0));
    let (Some((_, first)), Some(p)) = (order.first(), it.parts.first().map(|q| q.p[0])) else {
        return f64::INFINITY;
    };
    // The axis of the tool at the start of the nearest piece, to a point of the item.
    let z = |a: &Atom| (first.a[2] + a.z0 - p[2]).max(p[2] - first.a[2] - a.z1).max(0.0);
    let mut hi = (first.a[0] - p[0]).hypot(first.a[1] - p[1]).hypot(atoms.iter().map(z).fold(f64::INFINITY, f64::min));
    for (far, l) in order {
        let ask = hi - GAP_EPS;
        if far >= ask {
            break;
        }
        if within(l, it, atoms, ask, pts) {
            let mut lo = far;
            hi = ask;
            while hi - lo > GAP_EPS {
                let mid = 0.5 * (lo + hi);
                if within(l, it, atoms, mid, pts) { hi = mid } else { lo = mid }
            }
        }
    }
    hi
}

/// The least gap of a path to each item of an [`AvoidSpec`].
pub struct ItemGaps {
    items: Vec<(Item, f64)>,
    atoms: Vec<Atom>,
}

impl ItemGaps {
    /// Does the tool on `moves` come nearer to an item than the path does?
    /// Item by item: that the path is nearer to another item counts nothing.
    /// Up to 0.0002 mm nearer reads as the same gap.
    #[must_use]
    pub fn nearer(&self, moves: &[Move]) -> bool {
        let (moves, mut pts) = (pieces(moves), Vec::new());
        self.items.iter().any(|(it, gap)| {
            let ask = gap - 2.0 * GAP_EPS;
            ask > 0.0 && moves.iter().any(|l| far(&l.all, &it.all, &self.atoms) <= ask && within(l, it, &self.atoms, ask, &mut pts))
        })
    }
}

impl AvoidSpec {
    /// The least gap of the whole tool (flutes, shank, holder) on `path` to
    /// each item. The tool stands upright on each move. `None` where a gap
    /// cannot be read: a tool with no body, or a point that is not finite.
    #[must_use]
    pub fn gaps(&self, path: &[Move]) -> Option<ItemGaps> {
        let atoms = self.cutter.atoms();
        let path = pieces(path);
        let part = |p: [[f64; 3]; 3], n: usize| Part { p, n, all: Bounds::of(&p) };
        let mut items = Vec::with_capacity(self.items.len());
        let mut pts = Vec::new();
        for item in &self.items {
            let tris = item.tris.iter().map(|t| part([p2arr(t.a), p2arr(t.b), p2arr(t.c)], 3));
            let parts: Vec<Part> = tris.chain(item.edges.iter().map(|&(a, b)| part([a, b, b], 2))).collect();
            let it = Item { all: Bounds::of(parts.iter().flat_map(|q| &q.p)), parts };
            let finite = it.parts.iter().flat_map(|q| &q.p).chain(path.iter().flat_map(|l| [&l.a, &l.b])).flatten().all(|v| v.is_finite());
            if atoms.is_empty() || !finite {
                return None;
            }
            let gap = least(&path, &it, &atoms, &mut pts);
            items.push((it, gap));
        }
        Some(ItemGaps { items, atoms })
    }
}

#[cfg(test)]
#[path = "avoid_near_tests.rs"]
mod tests;
