//! #8946: does a link of the plain path cross under the carried stock? The
//! carried top (#1559) is asked for by an entry that rapids down into the
//! stock. A path whose dives feed all the way (a plunge height of zero)
//! has no such rapid, so nothing told the generator of the stock, and its
//! links kept the retract plane under it. The 2D kinds whose links read
//! the carried top ask this too. Provenance: the shop rule never to rapid
//! into uncut stock; a cutter's sweep as a capsule is plane geometry. No
//! vendor material consulted.

use super::super::drill_prior::PriorCell;
use super::level_stock::LevelStock;
use super::{Region, Triangle, Z_TOL, dives_into, law_pad, raw_top};
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::machining2d::capsule_region;
use crate::stock_sim::{Columns, Dexel, region_top};

impl LevelStock<'_> {
    /// [`LevelStock::carry_need`] for a kind whose links cross over the
    /// carried top: an entry that dives into the stock, or a traverse
    /// under its top.
    pub fn carry_need_linked(&self, region: &Region, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior)?;
        let (stock, dex) = (self.stock(), prior.get());
        (dives_into(path, m, stock, dex, self.tool_r) || links_cross(path, m, stock, dex, self.tool_r)).then_some(m)
    }
}

/// Does any traverse of `path` (a rapid with a run in XY) go under the
/// material that stood under the tool's sweep at the start: the declared
/// stock, lowered by the program ahead (`prior`)? What the path itself has
/// cut before the traverse is not read: at worst a link rises that had
/// air already. A sweep that cannot be read counts as stock to `m`.
fn links_cross(path: &Toolpath, m: f64, stock: &[Triangle], prior: Option<&Dexel>, tool_r: f64) -> bool {
    path.moves.iter().filter(|mv| mv.kind == MoveKind::Rapid).any(|mv| {
        let (a, b, z) = (Point2::new(mv.from.x, mv.from.y), Point2::new(mv.to.x, mv.to.y), mv.from.z.min(mv.to.z));
        if (b.x - a.x).hypot(b.y - a.y) <= Z_TOL || z >= m - Z_TOL {
            return false;
        }
        let Ok(sweep) = capsule_region(a, b, tool_r) else {
            return true;
        };
        let raw = match raw_top(&sweep, &standing(stock, a, b, tool_r, z)) {
            Ok(Some(top)) => top.min(m),
            Ok(None) => return false,
            Err(_) => m,
        };
        let under = prior
            .and_then(|d| {
                let cols = Columns::of_grid(d);
                let sweep = capsule_region(a, b, tool_r + law_pad(cols.cell())).ok()?;
                region_top(&sweep, &cols)
            })
            .map_or(raw, |p| p.min(raw));
        z < under - Z_TOL
    })
}

/// The facets of `stock` that reach over `z` in the box of the sweep: no
/// other facet can put stock over the traverse.
fn standing(stock: &[Triangle], a: Point2, b: Point2, r: f64, z: f64) -> Vec<Triangle> {
    let r = r * 1.1 + Z_TOL; // the capsule's round ends are drawn round the disc
    let apart = |lo: f64, hi: f64, p: [f64; 3]| p.iter().all(|v| *v < lo - r) || p.iter().all(|v| *v > hi + r);
    stock
        .iter()
        .filter(|t| {
            t.a.z.max(t.b.z).max(t.c.z) > z
                && !apart(a.x.min(b.x), a.x.max(b.x), [t.a.x, t.b.x, t.c.x])
                && !apart(a.y.min(b.y), a.y.max(b.y), [t.a.y, t.b.y, t.c.y])
        })
        .copied()
        .collect()
}
