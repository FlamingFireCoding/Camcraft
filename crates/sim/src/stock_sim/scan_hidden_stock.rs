//! Stock-solid reading for the milling hidden-rest scan (#5617).
//! Provenance: ray-crossing parity (`solid_rest`) applied to the setup stock
//! mesh on the hidden-rest lattice; nothing from vendor binaries.
//!
//! ## The law here
//!
//! - **No stock in the recess, no rest.** For a hidden part top `hi` under an
//!   overhang whose open recess reaches `roof`, the residual stock standing
//!   over `hi` inside `(hi, roof)` is the total Z-overlap of the stock solid's
//!   paired intervals with `(hi, roof)`. When that overlap is zero (the recess
//!   was already cleared or the stock holds no material there), the hidden
//!   surface is not residual stock of a top-down finish pass.
//! - **Unknown stock never excuses.** When no stock solid is given, or when a
//!   column's stock crossings are odd (`Crossings::Open`, an open shell or
//!   knife-edge boundary), [`recess_thickness`] returns `None` and the hidden
//!   top is judged conservatively against the swept ball distance as before.

use super::dexel::fy0;
use super::scan_hidden::{ScanBudget, Span, Stop};

use crate::geometry::Triangle;
use crate::solid_rest::{Claim, Crossings, crossings_from_claims, plane_claim};

/// Stock mesh indexed against the hidden-rest scan's `(x0, y0, cell, nx, ny)` lattice.
pub(super) struct StockGrid<'a> {
    facets: &'a [Triangle],
    spans: Vec<Span>,
}

impl<'a> StockGrid<'a> {
    pub(super) fn new(
        facets: &'a [Triangle],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        ny: usize,
    ) -> Self {
        let spans = facets
            .iter()
            .map(|t| stock_span(t, (x0, y0, cell), nx, ny))
            .collect();
        Self { facets, spans }
    }

    pub(super) fn all_active(&self) -> Vec<usize> {
        (0..self.facets.len())
            .filter(|&k| self.spans[k].is_some())
            .collect()
    }

    pub(super) fn order_by_row(&self) -> Vec<usize> {
        let mut order = self.all_active();
        order.sort_by_key(|&k| self.spans[k].map_or(0, |s| s.2));
        order
    }

    pub(super) fn span(&self, k: usize) -> Span {
        self.spans.get(k).copied().flatten()
    }

    /// Add each row's stock plane claims into `per_row`, respecting `budget.work`.
    pub(super) fn count_rows(
        &self,
        (x0, y0, cell): (f64, f64, f64),
        per_row: &mut [usize],
        total: &mut usize,
        budget: ScanBudget,
        work: &mut usize,
    ) -> Result<(), usize> {
        for (t, sp) in self.facets.iter().zip(&self.spans) {
            let Some((i0, i1, j0, j1)) = *sp else { continue };
            for (iy, row) in per_row.iter_mut().enumerate().take(j1 + 1).skip(j0) {
                for ix in i0..=i1 {
                    *work = work.saturating_add(1);
                    let cx = x0 + (ix as f64 + 0.5) * cell;
                    let cy = y0 + (iy as f64 + 0.5) * cell;
                    if plane_claim(&t.a, &t.b, &t.c, cx, cy).is_some() {
                        *row += 1;
                        *total += 1;
                    }
                }
                if *work > budget.work {
                    return Err(*total);
                }
            }
        }
        Ok(())
    }

    /// Bin `active` stock facets over rows `ja..jb` into `nx * (jb - ja)` column bins.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bin_rows(
        &self,
        active: &[usize],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        (ja, jb): (usize, usize),
        budget: ScanBudget,
        claims: &mut usize,
        work: &mut usize,
    ) -> Result<Vec<Vec<Claim>>, Stop> {
        let mut bins: Vec<Vec<Claim>> = (0..nx * (jb - ja)).map(|_| Vec::new()).collect();
        for &k in active {
            let (Some(t), Some(Some((i0, i1, j0, j1)))) = (self.facets.get(k), self.spans.get(k))
            else {
                continue;
            };
            for iy in (*j0).max(ja)..=(*j1).min(jb.saturating_sub(1)) {
                for ix in *i0..=*i1 {
                    *work = work.saturating_add(1);
                    let cx = x0 + (ix as f64 + 0.5) * cell;
                    let cy = y0 + (iy as f64 + 0.5) * cell;
                    if let Some(cl) = plane_claim(&t.a, &t.b, &t.c, cx, cy) {
                        bins[ix + (iy - ja) * nx].push(cl);
                        *claims += 1;
                        if *claims > budget.claims {
                            return Err(Stop::Claims);
                        }
                    }
                }
                if *work > budget.work {
                    return Err(Stop::Work(*claims));
                }
            }
        }
        Ok(bins)
    }
}

/// Column span of a stock facet on the part lattice; `None` if non-finite or wholly outside.
fn stock_span(t: &Triangle, (x0, y0, cell): (f64, f64, f64), nx: usize, ny: usize) -> Span {
    let (a, b, c) = (t.a, t.b, t.c);
    if !(a.is_finite() && b.is_finite() && c.is_finite()) {
        return None;
    }
    let fx = |v: f64| ((v - x0) / cell).floor();
    let fmin_x = fx(a.x.min(b.x).min(c.x));
    let fmax_x = fx(a.x.max(b.x).max(c.x));
    let fmin_y = fy0(a.y.min(b.y).min(c.y), y0, cell);
    let fmax_y = fy0(a.y.max(b.y).max(c.y), y0, cell);
    if fmax_x < 0.0 || fmin_x >= nx as f64 || fmax_y < 0.0 || fmin_y >= ny as f64 {
        return None;
    }
    let i0 = fmin_x.max(0.0) as usize;
    let i1 = fmax_x.clamp(0.0, nx as f64 - 1.0) as usize;
    let j0 = fmin_y.max(0.0) as usize;
    let j1 = fmax_y.clamp(0.0, ny as f64 - 1.0) as usize;
    (i0 < nx && j0 < ny && i0 <= i1 && j0 <= j1).then_some((i0, i1, j0, j1))
}

/// Total stock Z-thickness standing in the open recess `(hi, roof)` at one column.
/// Returns `None` if `roof` is non-finite/empty or the stock column is open (`Crossings::Open`).
pub(super) fn recess_thickness(claims: &[Claim], hi: f64, roof: f64) -> Option<f64> {
    if !roof.is_finite() {
        return None;
    }
    if roof <= hi {
        return Some(0.0);
    }
    let Crossings::Paired(sz) = crossings_from_claims(claims) else {
        return None;
    };
    let thickness: f64 = sz
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| (c[1].min(roof) - c[0].max(hi)).max(0.0))
        .sum();
    Some(thickness)
}

#[cfg(test)]
mod tests {
    use super::super::kernel::part_surface;
    use super::super::scan_hidden::{hidden_rest, ScanBudget};
    use crate::geometry::{Point3, Triangle};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn box_tris(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
        let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
        let mut f = Vec::new();
        f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
        f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
        f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
        f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
        f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
        f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
        f
    }

    #[test]
    fn banded_hidden_rest_with_stock_matches_whole_lattice_bit_for_bit() {
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
        let mut stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.7));
        stock.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.3)));
        let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
        let arcs = vec![None];
        let (x0, y0, cell, nx, ny) = (-9.0, -9.0, 0.5, 36, 36);
        let top = part_surface(&part, x0, y0, cell, nx, ny);
        let whole = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04,
            ScanBudget::SHIPPED, None, Some(&stock),
        )
        .expect("whole");
        let tight = ScanBudget { cells: 300, claims: 600, work: usize::MAX };
        let banded = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04,
            tight, None, Some(&stock),
        )
        .expect("banded");
        assert!((whole.0 - 0.7).abs() < 1e-9, "residual thickness 0.7 mm, got {}", whole.0);
        assert_eq!(banded.0.to_bits(), whole.0.to_bits(), "bit-for-bit parity");
        assert_eq!((banded.1.x, banded.1.y), (whole.1.x, whole.1.y));
    }
}
