//! One piece of the Offset rings spiral (#3933, #4760): the spiral of one
//! piece of the cutter-centre area, from its core out to the seam of the
//! piece's wall ring, and that wall ring as one lap from the seam. A centre
//! area of more than one piece (and no island) is cut as one such spiral
//! for each piece, in the order of the pieces' wall rings in the guide; the
//! hops between the pieces are the link stage's.
//! Provenance: contour-parallel offsets of each component of the
//! cutter-centre area (Held, "On the Computational Geometry of Pocket
//! Machining", LNCS 500, 1991); consecutive offsets blended into one spiral
//! (Held & Spielberger 2009, Computer-Aided Design 41(7)). The split into
//! pieces and their order are ours. No vendor material consulted.

use super::law::Stock;
use super::spiral_law::law_depths;
use super::spiral_morph::Band;
use super::spiral_walk::{Walk, chain, signed, tree};
use crate::frame::PlanePoint;
use crate::guide::{Curve, Family};
use crate::verdict::Refusal;
use crate::{Point2, Region};

/// The ring edges are split to this share of the load width before the
/// morph, so that a revolution follows its rings, not chords across them.
pub(super) const DENSE_PER_AE: f64 = 0.25;
/// The core level stands at most this share of the tool radius in from the
/// deepest point: its lap after the entry then has much of the tool's own
/// last disc beside it (a round core reads near the load, not as a slot).
const CORE_PER_R: f64 = 0.5;

/// The cuts of one piece: the spiral curves and the wall ring last, the
/// core lap of each (none for the wall ring), and where the spiral breaks.
pub(super) struct PieceCuts {
    pub(super) curves: Vec<Curve>,
    pub(super) cores: Vec<Vec<Point2>>,
    pub(super) breaks: Vec<Point2>,
}

/// The spiral of the piece `piece` of the centre area whose wall ring is the
/// guide curve `wall`, at the load width `ae` for a tool of radius `r`, or
/// why there is none (`Ok(Err(why))`).
pub(super) fn piece_spiral(piece: &Region, wall: &Curve, stock: &Stock, (ae, r): (f64, f64)) -> Result<Result<PieceCuts, &'static str>, Refusal> {
    let z = wall.pts().first().map_or(0.0, PlanePoint::depth);
    let rim = r + 0.75 * stock.cell_size();
    let depths = match law_depths(piece, ae, (r, rim), CORE_PER_R * r)? {
        Ok(d) => d,
        Err(why) => return Ok(Err(why)),
    };
    let wall_pts: Vec<Point2> = wall.pts().iter().map(PlanePoint::at).collect();
    let nodes = match tree(piece, &depths, wall_pts.clone(), DENSE_PER_AE * ae)? {
        Ok(n) => n,
        Err(why) => return Ok(Err(why)),
    };
    let band = Band { center: piece.clone(), depths: depths.clone(), ae, fine: DENSE_PER_AE * ae, ccw: signed(&wall_pts) > 0.0 };
    let mut w = Walk { fine: DENSE_PER_AE * ae, band: Some(band), refused: None, breaks: Vec::new(), done: Vec::new(), cur: Vec::new(), core: Vec::new(), k: 0, at: None };
    let seam = match chain(&nodes, 0, &mut w, 0) {
        Ok(k) => k,
        Err(why) => return Ok(Err(why)),
    };
    if let Some(e) = w.refused.take() {
        return Err(e);
    }
    w.cut();
    // The wall ring: the guide's own curve, restarted at the seam.
    let seam = seam.min(wall_pts.len().saturating_sub(1));
    let ring: Vec<PlanePoint> = wall.pts()[seam..].iter().chain(&wall.pts()[..seam]).copied().collect();
    let mut curves: Vec<Curve> = Vec::with_capacity(w.done.len() + 1);
    let mut cores: Vec<Vec<Point2>> = Vec::with_capacity(w.done.len() + 1);
    for piece in &w.done {
        let pp: Result<Vec<PlanePoint>, Refusal> = piece.pts.iter().map(|q| PlanePoint::new(*q, z)).collect();
        curves.push(Curve::new(pp?, None, false, piece.k, Family::Ring)?);
        cores.push(piece.core.clone());
    }
    curves.push(wall.with_points(ring)?);
    cores.push(Vec::new());
    Ok(Ok(PieceCuts { curves, cores, breaks: w.breaks }))
}
