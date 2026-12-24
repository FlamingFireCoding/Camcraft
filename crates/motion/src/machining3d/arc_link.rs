//! A dive's link to its pass start against the level's fitted arcs
//! (#8650). A ring level walks its passes on arcs fitted within
//! `ARC_FIT_TOL` of the planned points (`level_side::ring_arcs`), but the
//! link from a dive to the pass start was proved against the points
//! only. Near a tangent the arc bows past its chords and the link can
//! cross it at the level's depth: the Crossing that `verify` reports and
//! the post is held for. The link is now asked against those arcs too.
//!
//! Provenance: this crate's crossing law for moves not yet posted
//! (`machining2d::seg_crosses_prior`, the orientation predicate of
//! O'Rourke, "Computational Geometry in C"); `dive_link` moved here from
//! `level_ctx.rs` for the 400-line law. No vendor material.

use super::level_ctx::{LevelCtx, feed_leg, plunge_from_top};

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::entry::chord_hits_plan;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{chord_clears, push_segs, seg_crosses_prior};

/// The arc moves the level will feed on its plane, pass by pass: none on
/// a level that walks its points (no fitted arcs, or a shell's tips).
pub(super) fn planned_arcs(lvl: &LevelCtx) -> Vec<Move> {
    let Some(runs) = lvl.arcs.filter(|_| lvl.field.is_none()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (pass, segs) in lvl.passes.iter().zip(runs) {
        let Some(&s) = pass.first() else { continue };
        let mut b = PathBuilder::new(Point3::new(s.x, s.y, lvl.z));
        push_segs(&mut b, segs, lvl.z, lvl.p.feed);
        out.extend(b.finish().moves.into_iter().filter(|m| m.arc.is_some()));
    }
    out
}

/// Does the feed from `d` to `e` on the level's plane cross one of the
/// level's `arcs` ([`planned_arcs`])?
pub(super) fn crosses_arcs(lvl: &LevelCtx, arcs: &[Move], d: Point2, e: Point2) -> bool {
    seg_crosses_prior(d, e, lvl.z, lvl.z, arcs)
}

/// The link from a dive that just finished at `d` up on plane `z` to
/// the pass start `e`: feed it when the chord is proven (inside this
/// level's center, crossing none of the level's planned paths - as
/// points and as the arcs they are walked on (#8650) - and none of its
/// feeds at this depth so far), fly it over - hop, traverse, dive -
/// when it is not. Shared by every entry arm so the law reads once (the
/// 3-D seat of the proof; the 2-D ladder runs the same law in
/// `machining2d::levels`).
pub(super) fn dive_link(b: &mut PathBuilder, lvl: &LevelCtx, d: Point2, e: Point2) {
    // A restart's link can cross a join this level already fed; a shell
    // leg hops each crossing chord itself (`feed_leg`).
    let fed = lvl.field.is_none() && seg_crosses_prior(d, e, lvl.z, lvl.z, b.moves());
    let proved = chord_clears(lvl.cen, d, e) && !chord_hits_plan(d, e, lvl.passes) && !fed;
    if proved && !crosses_arcs(lvl, &planned_arcs(lvl), d, e) {
        feed_leg(b, lvl, e, 0.0);
    } else {
        // M11.3: the second dive is named, never silent.
        b.note(format!(
            "entry: a second dive at the pass start ({:.3}, {:.3}) - the link from the entry at ({:.3}, {:.3}) is not proved clear at depth",
            e.x, e.y, d.x, d.y
        ));
        b.push(MoveKind::Rapid, Point3::new(d.x, d.y, lvl.hop_z), None);
        b.push(MoveKind::Rapid, Point3::new(e.x, e.y, lvl.hop_z), None);
        plunge_from_top(b, lvl, e, lvl.p.plunge_feed);
        // The second dive bores full width again: the engagement
        // limit's stretch, while still owed, starts over from it.
        if lvl.settle.get() > 0.0 {
            lvl.settle.set(lvl.p.tool_diameter);
        }
    }
}

#[cfg(test)]
#[path = "arc_link_tests.rs"]
mod tests;
