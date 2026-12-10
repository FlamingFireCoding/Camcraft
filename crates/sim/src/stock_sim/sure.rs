//! Issue #6224: the "sure" cut of a program - each tool read as a flat disc shrunk by the cell's half diagonal and lifted to the height of its rim, so a column read at its cell centre bounds the whole cell from above; our own derivation (an erosion of the tool footprint on the dexel lattice); no vendor material consulted.
//!
//! The column grid keeps one height per cell, read at the cell centre:
//! a cutter lowers the whole column when its footprint covers the
//! centre. A ridge narrower than one cell can then stand between two
//! lowered centres, and a 90-degree corner turned to the grid can stand
//! inside a lowered cell. Such a grid is no proof of air (#5873, #6224).
//!
//! The sure cut fixes the direction of the error. Each point `p` of a
//! cell lies within `h = cell * sqrt(2) / 2` of its centre `q`. A tool
//! whose plan footprint has radius `r` and whose profile rises by
//! `f(d)` at distance `d` from the axis leaves at `p` no more than the
//! lowest `z(t) + f(|p - c(t)|)` along its path. For `|q - c| <= r - h`,
//! `|p - c| <= r` and `f(|p - c|) <= f(r)`. So a flat disc of radius
//! `r - h` riding `f(r)` above the tip, cut at the centre `q`, never
//! lowers the column under the stock at any point of its cell. The
//! column engine flattens arcs to chords within `cell / 4`
//! ([`super::simulate`]), so the disc shrinks by that much more.
//!
//! The sure grid can only keep more stock than the cut grid: it is for
//! a law that acquits on the grid's word, never for a rest pass.

use super::cut::SimOp;
use super::dexel::Dexel;
use super::tiles::{Tile, TILE};
use crate::cl::{Move, MoveKind};

/// One operation's sure cut: its moves lifted to the tool's rim, and the
/// shrunk radius of its flat disc.
#[derive(Clone, Debug)]
pub struct SureOp {
    moves: Vec<Move>,
    radius: f64,
}

impl SureOp {
    /// The flat-disc operation the column engine cuts.
    #[must_use]
    pub fn op(&self) -> SimOp<'_> {
        SimOp { moves: &self.moves, radius: self.radius, ball: false, cone: None, corner: None }
    }
}

/// The height of the tool's profile at its rim, over the tip the moves
/// carry: 0 for a flat end or a drill's flute, the radius for a ball,
/// the corner for a bull nose, `radius * cot` for a cone read from its
/// virtual sharp. `None` when a number is not finite or negative.
fn rim_rise(op: &SimOp<'_>) -> Option<f64> {
    let rise = match (op.cone, op.corner) {
        (Some(cot), _) => op.radius * cot,
        (None, Some(c)) => c,
        (None, None) if op.ball => op.radius,
        (None, None) => 0.0,
    };
    (rise.is_finite() && rise >= 0.0).then_some(rise)
}

/// `op`'s sure cut on a lattice of `cell`: `None` when the tool is too
/// small to cover any whole cell (it cuts nothing sure), or when a
/// number of it is unknown (it is no proof of a cut either way, so it
/// cuts nothing). A move in a vertical-plane arc is dropped: its centre
/// would bend under the lift, and a cut left out only keeps stock.
#[must_use]
pub fn sure_op(op: &SimOp<'_>, cell: f64) -> Option<SureOp> {
    if !(cell.is_finite() && cell > 0.0 && op.radius.is_finite()) {
        return None;
    }
    let shrink = cell * std::f64::consts::FRAC_1_SQRT_2 + cell * 0.25;
    let radius = op.radius - shrink;
    let rise = rim_rise(op)?;
    if radius <= 0.0 {
        return None;
    }
    let moves = op
        .moves
        .iter()
        .filter(|m| m.arc.as_ref().is_none_or(|a| a.plane.is_xy()))
        .map(|m| {
            let mut m = *m;
            m.from.z += rise;
            m.to.z += rise;
            m
        })
        .collect();
    Some(SureOp { moves, radius })
}

/// Highest finite material column on a grid within `bounds` (`None` reads every
/// column; `Some((x0, x1, y0, y1))` requires the grid to cover the full
/// requested span and checks every cell overlapping that span, including
/// partial edge cells). Returns `None` when the grid is empty, laid, has bad
/// spacing, fails to cover `bounds`, holds any unknown (`NaN` / `+inf`) height,
/// or holds only air (`-inf`).
#[must_use]
pub fn sure_top(dex: &Dexel, bounds: Option<(f64, f64, f64, f64)>) -> Option<f64> {
    if dex.laid.is_some() || dex.nx == 0 || dex.ny == 0 || !(dex.cell.is_finite() && dex.cell > 0.0) {
        return None;
    }
    let eps = dex.cell * 1e-9;
    let axis = |origin: f64, n: usize, span: Option<(f64, f64)>| -> Option<(usize, usize)> {
        match span {
            None => Some((0, n)),
            Some((a, b)) if a.is_finite() && b.is_finite() && b >= a => {
                let grid_hi = origin + n as f64 * dex.cell;
                if origin > a + eps || grid_hi < b - eps {
                    return None;
                }
                let start = ((a - origin) / dex.cell).floor().clamp(0.0, (n - 1) as f64) as usize;
                let end = (((b - origin) / dex.cell).ceil().max(start as f64 + 1.0)).clamp(1.0, n as f64) as usize;
                (end > start).then_some((start, end))
            }
            Some(_) => None,
        }
    };
    let (ix0, ix1) = axis(dex.x0, dex.nx, bounds.map(|(x0, x1, _, _)| (x0, x1)))?;
    let (iy0, iy1) = axis(dex.y0, dex.ny, bounds.map(|(_, _, y0, y1)| (y0, y1)))?;
    let mut max: Option<f64> = None;
    let mut consider = |z: f64| -> bool {
        if z.is_finite() {
            max = Some(max.map_or(z, |m| m.max(z)));
            true
        } else {
            z == f64::NEG_INFINITY
        }
    };
    let tx = dex.nx.div_ceil(TILE);
    for tiy in (iy0 / TILE)..=((iy1 - 1) / TILE) {
        let y_lo = iy0.max(tiy * TILE) - tiy * TILE;
        let y_hi = iy1.min((tiy + 1) * TILE) - tiy * TILE;
        for tix in (ix0 / TILE)..=((ix1 - 1) / TILE) {
            let x_lo = ix0.max(tix * TILE) - tix * TILE;
            let x_hi = ix1.min((tix + 1) * TILE) - tix * TILE;
            match dex.tiles.get(tix + tiy * tx)? {
                None => {
                    if !consider(dex.stock_z) {
                        return None;
                    }
                }
                Some(Tile::Uniform(z)) => {
                    if !consider(*z) {
                        return None;
                    }
                }
                Some(Tile::Cut(b)) => {
                    for ly in y_lo..y_hi {
                        for lx in x_lo..x_hi {
                            if !consider(b[ly * TILE + lx]) {
                                return None;
                            }
                        }
                    }
                }
            }
        }
    }
    max
}

/// Exact continuous upper bound over every point of an axis-aligned box
/// `(x0, x1, y0, y1)` proved by full-span straight upright cutting passes in
/// `ops` (such as a Face operation whose outer rows run tangent to the box
/// edges). Each move is lifted to its tool's rim (`rim_rise`), and any edge
/// sliver or inter-lane gap wider than 1e-9 mm refuses coverage (`None`).
#[must_use]
pub fn sure_box_top(ops: &[SimOp<'_>], bounds: (f64, f64, f64, f64), raw_top: f64) -> Option<f64> {
    const TOL: f64 = 1e-9;
    let (x0, x1, y0, y1) = bounds;
    if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite() && raw_top.is_finite() && x1 > x0 && y1 > y0) {
        return None;
    }
    let mut h_slabs: Vec<(f64, f64, f64)> = Vec::new();
    let mut v_slabs: Vec<(f64, f64, f64)> = Vec::new();
    for op in ops {
        if !(op.radius.is_finite() && op.radius > 0.0) {
            continue;
        }
        let Some(rise) = rim_rise(op) else { continue };
        for m in op.moves {
            if m.kind == MoveKind::Rapid
                || m.arc.is_some()
                || m.rotary.is_some()
                || m.axis.is_some_and(|a| !crate::cl::is_vertical(&a))
                || !(m.from.is_finite() && m.to.is_finite())
            {
                continue;
            }
            let z_hi = m.from.z.max(m.to.z) + rise;
            if !(z_hi.is_finite() && z_hi < raw_top) {
                continue;
            }
            if (m.from.y - m.to.y).abs() <= TOL
                && m.from.x.min(m.to.x) <= x0 + TOL
                && m.from.x.max(m.to.x) >= x1 - TOL
            {
                let (ylo, yhi) = (m.from.y.min(m.to.y), m.from.y.max(m.to.y));
                let (lo, hi) = (yhi - op.radius, ylo + op.radius);
                if hi > lo {
                    h_slabs.push((lo, hi, z_hi));
                }
            }
            if (m.from.x - m.to.x).abs() <= TOL
                && m.from.y.min(m.to.y) <= y0 + TOL
                && m.from.y.max(m.to.y) >= y1 - TOL
            {
                let (xlo, xhi) = (m.from.x.min(m.to.x), m.from.x.max(m.to.x));
                let (lo, hi) = (xhi - op.radius, xlo + op.radius);
                if hi > lo {
                    v_slabs.push((lo, hi, z_hi));
                }
            }
        }
    }
    let mut zs: Vec<f64> = h_slabs.iter().chain(v_slabs.iter()).map(|s| s.2).collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    let covers = |slabs: &[(f64, f64, f64)], a: f64, b: f64, z_cap: f64| -> bool {
        let mut ivs: Vec<(f64, f64)> = slabs.iter().filter(|s| s.2 <= z_cap).map(|s| (s.0, s.1)).collect();
        ivs.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut covered = a;
        let mut started = false;
        for (lo, hi) in ivs {
            if !started {
                if lo > a + TOL {
                    return false;
                }
                started = true;
            } else if lo > covered + TOL {
                return false;
            }
            covered = covered.max(hi);
            if covered >= b - TOL {
                return true;
            }
        }
        false
    };
    zs.into_iter().find(|&z| covers(&h_slabs, y0, y1, z) || covers(&v_slabs, x0, x1, z))
}

/// Lower every finite column above `top` to `top`, preserving air (`-inf`),
/// unknown (`NaN`), and deeper cuts. Only called once [`sure_box_top`] has
/// proved every point of the physical box is at or below `top`.
pub fn cap_finite_top(dex: &mut Dexel, top: f64) {
    if !(top.is_finite() && dex.stock_z.is_finite()) || dex.laid.is_some() || top >= dex.stock_z {
        return;
    }
    dex.history = None;
    for slot in &mut dex.tiles {
        match slot {
            None => *slot = Some(Tile::Uniform(top)),
            Some(Tile::Uniform(z)) if z.is_finite() && *z > top => *z = top,
            Some(Tile::Cut(b)) => {
                for v in b.iter_mut() {
                    if v.is_finite() && *v > top {
                        *v = top;
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;

    fn feed(x: f64) -> Move {
        Move {
            rotary: None,
            kind: MoveKind::Feed,
            from: Point3::new(x, -10.0, 5.0),
            to: Point3::new(x, 10.0, 5.0),
            feed: Some(100.0),
            arc: None,
            axis: None,
        }
    }

    fn op(moves: &[Move], ball: bool, cone: Option<f64>, corner: Option<f64>) -> SimOp<'_> {
        SimOp { moves, radius: 3.0, ball, cone, corner }
    }

    #[test]
    fn each_tool_shrinks_and_rides_its_rim() {
        let m = [feed(0.0)];
        let shrink = 0.5 * std::f64::consts::FRAC_1_SQRT_2 + 0.125;
        for (o, rise) in [
            (op(&m, false, None, None), 0.0),
            (op(&m, true, None, None), 3.0),
            (op(&m, false, None, Some(1.0)), 1.0),
            (op(&m, false, Some(2.0), None), 6.0),
        ] {
            let Some(s) = sure_op(&o, 0.5) else { panic!("{o:?} cuts nothing sure") };
            let s = s.op();
            assert!((s.radius - (3.0 - shrink)).abs() < 1e-12, "{o:?}");
            assert!(!s.ball && s.cone.is_none() && s.corner.is_none());
            assert!((s.moves[0].from.z - (5.0 + rise)).abs() < 1e-12, "{o:?}");
        }
    }

    #[test]
    fn a_tool_under_a_cell_or_an_unknown_number_cuts_nothing_sure() {
        let m = [feed(0.0)];
        let small = SimOp { radius: 0.3, ..op(&m, false, None, None) };
        assert!(sure_op(&small, 0.375).is_none());
        assert!(sure_op(&op(&m, false, None, None), f64::NAN).is_none());
        assert!(sure_op(&op(&m, false, Some(f64::INFINITY), None), 0.375).is_none());
        assert!(sure_op(&SimOp { radius: f64::NAN, ..op(&m, false, None, None) }, 0.375).is_none());
    }

    #[test]
    fn sure_top_requires_full_coverage_and_includes_partial_edge_cells() {
        let mut d = Dexel::block(-5.05, -5.05, 5.05, 5.05, 10.0, 0.5).expect("block");
        assert_eq!(sure_top(&d, None), Some(10.0));
        assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 5.05))), Some(10.0));
        // M2: bounds extending past the grid must return None (never clamp).
        assert_eq!(sure_top(&d, Some((-6.0, 5.05, -5.05, 5.05))), None);
        assert_eq!(sure_top(&d, Some((-5.05, 6.0, -5.05, 5.05))), None);
        assert_eq!(sure_top(&d, Some((-5.05, 5.05, -6.0, 5.05))), None);
        assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 6.0))), None);
        // B1: lower all in-box centres while leaving the partial overhang row uncut;
        // sure_top still includes that overlapping edge cell and reports 10.0.
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                if c.y <= 5.05 {
                    d.set(ix + iy * d.nx, 8.0);
                }
            }
        }
        assert_eq!(sure_top(&d, Some((-5.05, 5.05, -5.05, 5.05))), Some(10.0));
        // Unknown (NaN) or laid cylinder refuses.
        d.set(0, f64::NAN);
        assert_eq!(sure_top(&d, None), None);
        let laid = Dexel::laid_cylinder(10.0, 20.0, true, 0.5).expect("laid");
        assert_eq!(sure_top(&laid, None), None);
    }

    #[test]
    fn sure_box_top_credits_full_tangent_face_and_refuses_slivers_and_border_ridges() {
        let h_pass = |y: f64, z: f64| Move {
            rotary: None, kind: MoveKind::Feed,
            from: Point3::new(-16.0, y, z), to: Point3::new(16.0, y, z),
            feed: Some(500.0), arc: None, axis: None,
        };
        let bounds = (-10.0, 10.0, -5.05, 5.05);
        // Two tangent passes of R=3.0 (at y=-2.05 and y=+2.05, overlap 1.9 mm) cover [-5.05, 5.05].
        let full = [h_pass(-2.05, 0.0), h_pass(2.05, 0.0)];
        let full_op = [SimOp { moves: &full, radius: 3.0, ball: false, cone: None, corner: None }];
        assert_eq!(sure_box_top(&full_op, bounds, 1.0), Some(0.0));
        // Partial-edge sliver (0.05 mm short of +5.05) refuses.
        let sliver = [h_pass(-2.05, 0.0), h_pass(2.00, 0.0)];
        let sliver_op = [SimOp { moves: &sliver, radius: 3.0, ball: false, cone: None, corner: None }];
        assert_eq!(sure_box_top(&sliver_op, bounds, 1.0), None);
        // Border-cell inter-lane ridge (0.05 mm gap near +Y edge) refuses.
        let ridge = [h_pass(-2.05, 0.0), h_pass(1.0, 0.0), h_pass(7.05, 0.0)];
        let ridge_op = [SimOp { moves: &ridge, radius: 3.0, ball: false, cone: None, corner: None }];
        assert_eq!(sure_box_top(&ridge_op, bounds, 1.0), None);
        // Clipped row (short of X bounds) refuses.
        let clipped = [
            Move { from: Point3::new(-16.0, -2.05, 0.0), to: Point3::new(9.5, -2.05, 0.0), ..h_pass(-2.05, 0.0) },
            h_pass(2.05, 0.0),
        ];
        let clipped_op = [SimOp { moves: &clipped, radius: 3.0, ball: false, cone: None, corner: None }];
        assert_eq!(sure_box_top(&clipped_op, bounds, 1.0), None);
    }
}
