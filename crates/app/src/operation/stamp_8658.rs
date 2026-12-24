//! The scoped salt of #8658: on the bore side of a 2D Contour beside a "Do
//! not touch" item, each extra pass of a helix entry (the passes of #8529)
//! now flies its orbit once more, flat on the pass's plane. A cache made
//! before can hold a next helix that cuts under the sloped floor of that
//! orbit (5.7 mm with a 4 mm stepdown) under `OpStatus::Ok`, so it reads
//! Stale once.
//!
//! Scope, read from the motion code: the flat turn is posted only by
//! `contour_avoid_start::step_down`, which only `contour_avoid_emit` calls
//! (a contour with a "Do not touch" item), and only where the ring is cut on
//! the bore side with the helix arm: the entry on the first engagement,
//! `Links::arm(entry)` after it. The bore side is a side that is not
//! Outside (Inside, or Auto that can resolve to it) or a chain row set to
//! Inside, as for #8398. Each other contour and each other kind keeps its
//! stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8398 and #8529 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;
use crate::schema::Operation;

/// Whether #8658 can change the path of `op`: a 2D Contour with a "Do not
/// touch" item whose rings can be entered by a helix on the bore side.
pub(super) fn applies(op: &Operation) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = &op.params else {
        return false;
    };
    let helix = *entry == Entry3D::Helix || links.arm(*entry) == Entry3D::Helix;
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    helix && bore && !op.area.do_not_touch.is_empty()
}

/// Write the #8658 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(op: &Operation, h: &mut std::hash::DefaultHasher) {
    if applies(op) && !skip_salt() {
        h.write(b"contour-do-not-touch-helix-flat-turn-8658");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8658): digest as a document saved before the salt did.
    pub(super) static SKIP_8658: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_8658.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{ChainOverride, FeatureSel, GeoSel, OpType, SrcRef, seed_params};

    fn op(kind: OpType, s: Side, e: Entry3D, transition: Option<Entry3D>, inside_row: bool, item: bool) -> Operation {
        let mut op = Operation {
            tool: "EM".into(),
            src: SrcRef::Entity("part".into()),
            params: seed_params(kind.ordinal()),
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
        };
        if let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut op.params {
            (*side, *entry, links.transition) = (s, e, transition);
            if inside_row {
                let chain = crate::geometry::sketch_chains::ChainId(1);
                chain_overrides.push(ChainOverride { entity: "sketch".into(), chain, side: Some(ChainSide::Inside), reverse: false });
            }
        }
        if item {
            op.area.do_not_touch.picks.push(GeoSel { entity: "clamp".into(), feature: FeatureSel::Face(0) });
        }
        op
    }

    fn salted(op: &Operation) -> bool {
        let mut h = std::hash::DefaultHasher::new();
        write(op, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    #[test]
    fn only_a_bore_side_helix_contour_beside_an_item_takes_the_salt() {
        let c = |s, e, t, row, item| salted(&op(OpType::Contour, s, e, t, row, item));
        let (h, r) = (Entry3D::Helix, Entry3D::Ramp);
        assert!(c(Side::Inside, h, None, false, true), "a Helix entry on the bore side");
        assert!(c(Side::Auto, h, None, false, true), "Auto can resolve to the bore side");
        assert!(c(Side::Outside, h, None, true, true), "a chain row set to Inside");
        assert!(c(Side::Inside, r, Some(h), false, true), "a Helix transition under a Ramp entry");
        assert!(c(Side::Inside, h, Some(r), false, true), "a first engagement by the Helix entry");
        assert!(!c(Side::Inside, h, None, false, false), "no item: the stamp is the one it had");
        assert!(!c(Side::Outside, h, None, false, true), "the wall side flies no helix");
        assert!(!c(Side::Inside, r, Some(r), false, true), "no helix arm");
        assert!(!salted(&op(OpType::Pocket, Side::Inside, h, None, false, true)), "another kind keeps its stamp");
        SKIP_8658.set(true);
        assert!(!c(Side::Inside, h, None, false, true), "the seam digests as before the fix");
        SKIP_8658.set(false);
    }

    #[test]
    fn the_area_stamp_writes_the_salt() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation");
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).expect(f);
        assert!(read("boundary_ctx.rs").contains("super::stamp_8658::write(op, &mut h);"));
    }
}
