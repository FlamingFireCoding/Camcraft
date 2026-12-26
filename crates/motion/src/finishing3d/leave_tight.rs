//! Where a 3D Finish that leaves stock (#8072) stays off ground that its
//! tool fits: a groove or an inside corner that takes the real ball of
//! radius `r`, and not the ball grown by the allowance `s`. The pass then
//! keeps more than `s` there. That is right for the pass and no gouge, so
//! nothing convicts it; this reading names the place, for the finish that
//! comes after. It is a note: it changes no move and no verdict.
//!
//! From each column of the model where the pass keeps more than it should,
//! the real ball is set down: a push-out search moves it out of the facets
//! it cuts, deepest first. Where it comes to rest it touches the model. Such
//! a touch point is named when all of these hold:
//! - the tool can come down to that stand, inside the area and the bottom;
//! - the pattern cuts ground of that slope ([`cuts`]), so a pass that leaves
//!   nothing goes there;
//! - the ball grown by the allowance, set down on the same point, comes to
//!   rest farther off than the gate below, or finds no rest;
//! - the finished path keeps more than `s` there, past the gate.
//!
//! So ground that is too tight for the tool itself is not named: no pass of
//! this tool cleans it, with an allowance or without.
//!
//! The gate: at a square inside corner of three faces the touch points of
//! the two balls lie `s` apart along each edge, which leaves up to
//! `s^2 / (r + s)` more at any part. That and the tolerance are not named.
//!
//! The model is read on a lattice of columns, seen from above, so a spot is
//! a place that was read, not the proof that it is the only one.
//!
//! Provenance: our own composition over this module's support questions; the
//! push-out search is the textbook alternating projection onto offset
//! half-spaces. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::grid::SupSet;
use super::leave::Leave;
use super::params::{Finish3DParams, FinishPattern, SPLIT_MZ, TOUCH_EPS};
use super::support::{build_sups, closest_pt_tri, column_clear, Sup};

/// Most columns of the lattice; past it the lattice gets coarser.
const MAX_COLUMNS: f64 = 250_000.0;
/// Most pushes of one search: a ball that is not clear by then has no stand.
const MAX_PUSHES: usize = 96;
/// The pushes aim this far (mm) past touching, so a stand they reach is clear.
const AIM: f64 = 2.0e-6;
/// A ball this near (mm) to the model touches it.
const TOUCH: f64 = 1.0e-4;

/// One place that keeps more than the allowance: the model point that the
/// tool touches, and the stock between it and the nearest ball of the pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TightSpot {
    pub at: Point3,
    pub kept: f64,
}

impl TightSpot {
    /// The operation note.
    #[must_use]
    pub fn note(&self, leave: f64) -> String {
        let Point3 { x, y, z } = self.at;
        format!(
            "3D Finish: narrow ground keeps more than the {leave:.3} mm stock to leave - the tool fits at X{x:.2} Y{y:.2} Z{z:.2}, but not with that stock around it: {:.3} mm stays there",
            self.kept
        )
    }
}

/// Whether the operation cuts the whole of the ground that is shallow (or
/// steep). The patterns that cut chosen ground only (floors, creases, the
/// outline) cut neither as a whole: what they leave is not the allowance's
/// doing.
fn cuts(fp: &Finish3DParams, shallow: bool) -> bool {
    use FinishPattern::{Corner, Flat, Morph, Pencil, Project, Waterline};
    match fp.pattern {
        Flat | Pencil | Corner | Project => false,
        Waterline | Morph => !shallow,
        _ => shallow || fp.waterlines,
    }
}

/// The worst such place of the finished `path` (upright, at its posted
/// heights), or `None`. `fp` is the operation as stated: the real ball and
/// heights. `area` is the region that holds the tool centre, if one does.
pub fn tight_spot(facets: &[Triangle], path: &Toolpath, fp: &Finish3DParams, leave: Leave, area: Option<&Region>) -> Result<Option<TightSpot>, GenError> {
    let (r, s) = (fp.tool_diameter * 0.5, leave.mm());
    if s <= 0.0 || !(cuts(fp, true) || cuts(fp, false)) {
        return Ok(None);
    }
    let enough = s + fp.tolerance + s * s / (r + s);
    let Some(pass) = Pass::of(path, r, r + enough) else { return Ok(None) };
    let top = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let ground = Ground { sups: build_sups(facets, r + s), top: top + r + s, bottom: fp.bottom_z + r, area };
    let columns = columns(facets, &pass, r);
    let rows: Vec<&[(Point3, Point3)]> = columns.chunks(512).collect();
    let worst = crate::parallel::map_parts(&rows, |row| {
        crate::cancel::check()?;
        let mut worst: Option<TightSpot> = None;
        for &(q, n) in row.iter().filter(|(q, _)| q.z <= fp.top_z) {
            if pass.kept(q, r, enough).is_none() {
                continue;
            }
            let Some(c) = ground.stand(q, n, r) else { continue };
            for at in ground.touched(c, r, |shallow| cuts(fp, shallow)) {
                if ground.gap(at, c, r + s) <= enough - s {
                    continue; // the grown ball gets there too: the pattern's own miss
                }
                if let Some(kept) = pass.kept(at, r, enough) {
                    worst = worse(worst, TightSpot { at, kept });
                }
            }
        }
        Ok(worst)
    })?;
    let worst = worst.into_iter().flatten().fold(None, worse);
    Ok(worst.map(|t| TightSpot { kept: pass.nearest(t.at, r), ..t }))
}

/// The spot that keeps more; a tie keeps the first.
fn worse(a: Option<TightSpot>, b: TightSpot) -> Option<TightSpot> {
    a.filter(|a| a.kept >= b.kept).or(Some(b))
}

/// The model, and what holds a ball besides it.
struct Ground<'a> {
    sups: SupSet,
    /// A centre height above everything: the way down starts there.
    top: f64,
    /// The lowest centre height.
    bottom: f64,
    area: Option<&'a Region>,
}

impl Ground<'_> {
    /// The nearest point to `c` of each facet that a ball there can meet.
    fn nearby(&self, c: Point3) -> impl Iterator<Item = Point3> + '_ {
        let meets = move |f: &&Sup| c.x >= f.xmin && c.x <= f.xmax && c.y >= f.ymin && c.y <= f.ymax;
        self.sups.near(c.x, c.y).filter(meets).map(move |f| closest_pt_tri(c, &f.tri))
    }

    /// Where a ball of radius `rho` that starts on `q` comes to rest: pushed
    /// out of the facets it cuts, deepest first. `None` when it finds no rest
    /// there, or one that the tool cannot come down to.
    fn stand(&self, q: Point3, n: Point3, rho: f64) -> Option<Point3> {
        let mut c = Point3::new(q.x + n.x * rho, q.y + n.y * rho, q.z + n.z * rho);
        for _ in 0..MAX_PUSHES {
            c.z = c.z.max(self.bottom);
            let near = self.nearby(c).map(|p| (dist(c, p), p)).min_by(|a, b| a.0.total_cmp(&b.0));
            match near {
                Some((d, p)) if d < rho - TOUCH_EPS => {
                    if d <= TOUCH_EPS {
                        return None; // the centre stands in the facet: no side to push to
                    }
                    c = toward(p, c, (rho + AIM) / d);
                }
                _ => {
                    let open = self.area.is_none_or(|a| a.contains(Point2::new(c.x, c.y)));
                    return (open && column_clear(c.x, c.y, c.z, self.top, rho - TOUCH_EPS, &self.sups)).then_some(c);
                }
            }
        }
        None
    }

    /// The points that the ball of radius `r` at `c` touches, on ground that
    /// `cut` takes (asked: is it shallow).
    fn touched(&self, c: Point3, r: f64, cut: impl Fn(bool) -> bool) -> Vec<Point3> {
        let mut out: Vec<Point3> = Vec::new();
        for p in self.nearby(c) {
            let d = dist(c, p);
            if d <= r + TOUCH && cut((c.z - p.z) / d >= SPLIT_MZ) && !out.iter().any(|o| dist(*o, p) < TOUCH) {
                out.push(p);
            }
        }
        out
    }

    /// How near a ball of radius `rho` comes to the point `p` that a smaller
    /// one at `c` touches; endless when it finds no rest there.
    fn gap(&self, p: Point3, c: Point3, rho: f64) -> f64 {
        let l = dist(c, p);
        let n = Point3::new((c.x - p.x) / l, (c.y - p.y) / l, (c.z - p.z) / l);
        self.stand(p, n, rho).map_or(f64::INFINITY, |g| dist(g, p) - rho)
    }
}

/// The point `k` times as far from `p` as `c` is, on the same ray.
fn toward(p: Point3, c: Point3, k: f64) -> Point3 {
    Point3::new(p.x + (c.x - p.x) * k, p.y + (c.y - p.y) * k, p.z + (c.z - p.z) * k)
}

/// The cutting moves of the pass as ball-centre pieces, binned by XY.
struct Pass {
    cells: Bins,
    pieces: Vec<(Point3, Point3)>,
}

impl Pass {
    /// Binned so that `kept` sees every piece within `reach` of its point.
    /// `None` for a path that cuts nothing or has a point that is no number.
    fn of(path: &Toolpath, r: f64, reach: f64) -> Option<Self> {
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + r);
        let mut pieces = Vec::new();
        for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
            for (a, b) in m.segments3(1.0e-3) {
                let (a, b) = (up(a), up(b));
                let n = ((b.x - a.x).hypot(b.y - a.y) / r).ceil().max(1.0);
                if !n.is_finite() {
                    return None;
                }
                let at = |k: f64| Point3::new(a.x + (b.x - a.x) * k / n, a.y + (b.y - a.y) * k / n, a.z + (b.z - a.z) * k / n);
                pieces.extend((0..n as usize).map(|k| (at(k as f64), at(k as f64 + 1.0))));
            }
        }
        let cells = Bins::of(&pieces, reach)?;
        Some(Self { cells, pieces })
    }

    /// What the pass keeps on `q`; `None` when it keeps `enough` or less, or
    /// when no ball of it stands over `q`.
    fn kept(&self, q: Point3, r: f64, enough: f64) -> Option<f64> {
        let (mut best, mut over) = (f64::INFINITY, false);
        for i in self.cells.near(q) {
            let Some(&(a, b)) = self.pieces.get(i as usize) else { continue };
            let p = nearest_on(q, a, b);
            over |= (p.x - q.x).hypot(p.y - q.y) <= r;
            best = best.min(dist(p, q) - r);
            if best <= enough {
                return None;
            }
        }
        over.then_some(best)
    }

    /// The same distance read from every piece.
    fn nearest(&self, q: Point3, r: f64) -> f64 {
        self.pieces.iter().map(|&(a, b)| dist(nearest_on(q, a, b), q) - r).fold(f64::INFINITY, f64::min)
    }
}

/// A uniform XY grid over pieces no longer than its cell.
struct Bins {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    cell: f64,
    nx: usize,
    lists: Vec<Vec<u32>>,
}

impl Bins {
    fn of(pieces: &[(Point3, Point3)], cell: f64) -> Option<Self> {
        let (x0, y0, x1, y1) = extent(pieces.iter().flat_map(|(a, b)| [a, b]))?;
        // A wide part under a tiny ball gets bigger cells, never too many.
        let cell = cell.max((x1 - x0).max(y1 - y0) / 1024.0);
        let count = |w: f64| (w / cell).floor() as usize + 1;
        let (nx, ny) = (count(x1 - x0), count(y1 - y0));
        let mut bins = Self { x0, y0, x1, y1, cell, nx, lists: vec![Vec::new(); nx * ny] };
        for (i, (a, b)) in pieces.iter().enumerate() {
            let k = bins.index(Point3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, 0.0));
            if let (Some(list), Ok(i)) = (bins.lists.get_mut(k), u32::try_from(i)) {
                list.push(i);
            }
        }
        Some(bins)
    }

    fn at(&self, p: Point3) -> (usize, usize) {
        let k = |v: f64| (v / self.cell).floor().max(0.0) as usize;
        (k(p.x - self.x0), k(p.y - self.y0))
    }

    fn index(&self, p: Point3) -> usize {
        let (i, j) = self.at(p);
        j * self.nx + i
    }

    /// The pieces whose middle lies within two cells of the cell of `p`: a
    /// piece that comes within one cell of `p` has its middle no farther
    /// than one and a half from it.
    fn near(&self, p: Point3) -> impl Iterator<Item = u32> + '_ {
        let (i, j) = self.at(p);
        (j.saturating_sub(2)..=j + 2)
            .flat_map(move |j| (i.saturating_sub(2)..=(i + 2).min(self.nx - 1)).map(move |i| j * self.nx + i))
            .filter_map(|k| self.lists.get(k))
            .flatten()
            .copied()
    }
}

/// The model's upper surface under the pass, on a lattice of columns: each
/// column's highest point with the sky normal of its facet.
fn columns(facets: &[Triangle], pass: &Pass, r: f64) -> Vec<(Point3, Point3)> {
    let b = &pass.cells;
    let Some((mx0, my0, mx1, my1)) = extent(facets.iter().flat_map(|t| [&t.a, &t.b, &t.c])) else { return Vec::new() };
    let (x0, y0, x1, y1) = (mx0.max(b.x0 - r), my0.max(b.y0 - r), mx1.min(b.x1 + r), my1.min(b.y1 + r));
    if !(x0 < x1 && y0 < y1) {
        return Vec::new();
    }
    let h = (r * 0.25).max(((x1 - x0) * (y1 - y0) / MAX_COLUMNS).sqrt());
    let (nx, ny) = (((x1 - x0) / h).ceil() as usize, ((y1 - y0) / h).ceil() as usize);
    let mut out: Vec<Option<(Point3, Point3)>> = vec![None; nx * ny];
    // The columns stand in the middle of their cells.
    let span = |lo: f64, hi: f64, o: f64, n: usize| (((lo - o) / h - 0.5).ceil().max(0.0) as usize, (((hi - o) / h - 0.5).floor() + 1.0).clamp(0.0, n as f64) as usize);
    for t in facets {
        let n = t.normal();
        let n = if n.z < 0.0 { Point3::new(-n.x, -n.y, -n.z) } else { n };
        if !(n.is_finite() && n.z > 1.0e-6) {
            continue; // a wall has no column of its own
        }
        let edges = [(t.a, t.b), (t.b, t.c), (t.c, t.a)];
        let turn = if (t.b.x - t.a.x) * (t.c.y - t.a.y) >= (t.b.y - t.a.y) * (t.c.x - t.a.x) { 1.0 } else { -1.0 };
        let (i0, i1) = span(t.a.x.min(t.b.x).min(t.c.x), t.a.x.max(t.b.x).max(t.c.x), x0, nx);
        let (j0, j1) = span(t.a.y.min(t.b.y).min(t.c.y), t.a.y.max(t.b.y).max(t.c.y), y0, ny);
        for j in j0..j1 {
            for i in i0..i1 {
                let (x, y) = (x0 + (i as f64 + 0.5) * h, y0 + (j as f64 + 0.5) * h);
                if edges.iter().any(|(p, q)| turn * ((q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x)) < 0.0) {
                    continue;
                }
                let z = t.a.z - (n.x * (x - t.a.x) + n.y * (y - t.a.y)) / n.z;
                if let Some(slot) = out.get_mut(j * nx + i)
                    && slot.is_none_or(|(p, _)| z > p.z)
                {
                    *slot = Some((Point3::new(x, y, z), n));
                }
            }
        }
    }
    out.into_iter().flatten().collect()
}

/// The XY box of the points; `None` for no point, or one that is no number.
fn extent<'a>(points: impl Iterator<Item = &'a Point3>) -> Option<(f64, f64, f64, f64)> {
    let mut b = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        if !p.is_finite() {
            return None;
        }
        b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
    }
    (b.0 <= b.2).then_some(b)
}

fn dist(a: Point3, b: Point3) -> f64 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (x * x + y * y + z * z).sqrt()
}

/// The point of the segment `a`-`b` nearest to `q`.
fn nearest_on(q: Point3, a: Point3, b: Point3) -> Point3 {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let l2 = dx * dx + dy * dy + dz * dz;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy + (q.z - a.z) * dz) / l2).clamp(0.0, 1.0) } else { 0.0 };
    Point3::new(a.x + dx * t, a.y + dy * t, a.z + dz * t)
}

#[cfg(test)]
#[path = "leave_tight_tests.rs"]
mod tests;
