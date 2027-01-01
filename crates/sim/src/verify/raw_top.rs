//! #9658: the top of the raw stock over one point, for the rapid law (d). Provenance: the vertical line through a closed solid ([`super::column_top`]) and the section of a lying cylinder ([`super::round_bar`]); our own reading of the shop rule "never rapid into uncut stock"; no vendor material consulted.
//!
//! The context names one top for the whole stock. Beside the axis of a bar that lies,
//! or at the low side of a casting with a slope, there is air up to that height, and a
//! rapid there was held. So the reads of a rapid take the top over the point:
//!
//! | Stock | Top |
//! |---|---|
//! | a declared round that lies, over a part that is no coarser than promised | [`super::RoundBar::top_at`] |
//! | a mesh of closed shells | its highest facet over the point |
//! | each other one: a flat top, an open mesh, a mesh coarser than promised or of unknown fidelity, a declared shape that is no bar | the one top of the context |
//!
//! In the last row the top is flat or it is not sure, and the one top of the context is
//! over all metal. The height is never under the part at the point, for a part that
//! stands out of its stock: the one top of the context can be over the two.

use super::column_top::ColumnTops;
use super::rest::Rest;
use super::sliced_stock::outline_is_exact;

use crate::geo2d::Point2;
use std::cell::OnceCell;

/// The mesh of a stock whose top is not flat, made for the first point that is asked.
#[derive(Default)]
pub(super) struct RawTop(OnceCell<Option<ColumnTops>>);

impl Rest<'_, '_> {
    fn sloped(&self) -> Option<&ColumnTops> {
        let cx = self.cx();
        let read = || {
            let facets = cx.stock_facets.filter(|f| cx.stock_mesh_exact && !cx.analytic_stock && self.part_is_fine() && !outline_is_exact(f))?;
            ColumnTops::of(facets).filter(ColumnTops::closed)
        };
        self.raw.0.get_or_init(read).as_ref()
    }

    /// Whether the mesh of the part is as near to it as promised: else its top is not sure.
    fn part_is_fine(&self) -> bool {
        let excess = self.cx().model_excess;
        !excess.is_nan() && excess <= 0.0
    }

    /// `stock` or the part over it, whichever is higher, and not over the one top of the
    /// context. `None` in `stock` is no metal of the stock.
    fn with_part(&self, stock: Option<f64>, part: impl Fn(&ColumnTops) -> Option<f64>) -> f64 {
        let (cx, stock) = (self.cx(), stock.unwrap_or(f64::NEG_INFINITY));
        let over = match cx.model.map(|f| self.tops(f).filter(|t| t.closed())) {
            None => stock,
            Some(Some(tops)) => part(tops).map_or(stock, |z| z.max(stock)),
            Some(None) => return cx.stock_top_z, // an open part: its top is not sure
        };
        over.min(cx.stock_top_z)
    }

    /// The top of the raw stock over `q`, where the outline of the stock holds `q`.
    pub(super) fn raw_top(&self, q: Point2) -> f64 {
        if let Some(bar) = self.cx().round_bar.filter(|_| self.part_is_fine()) {
            return self.with_part(bar.top_at(q), |t| t.highest(q));
        }
        self.sloped().map_or(self.cx().stock_top_z, |s| self.with_part(s.highest(q), |t| t.highest(q)))
    }

    /// A height that [`Self::raw_top`] is not over at any point within `r` of `q`.
    pub(super) fn raw_near(&self, q: Point2, r: f64) -> f64 {
        if let Some(bar) = self.cx().round_bar.filter(|_| self.part_is_fine()) {
            return self.with_part(bar.top_near(q, r), |t| t.highest_near(q, r));
        }
        self.sloped().map_or(self.cx().stock_top_z, |s| self.with_part(s.highest_near(q, r), |t| t.highest_near(q, r)))
    }
}

#[cfg(test)]
#[path = "raw_top_tests.rs"]
mod tests;
