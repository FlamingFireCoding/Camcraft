//! The scoped salt of #8881: a ring level of the 3-D rough (Offset rings or
//! Waterline) posts as lines an arc that bows out of the cutter-centre area
//! past the radial stock to leave. A fitted arc stands at most about
//! 0.015 mm off its chords (the fit's vertex share and chord bow), so only
//! a leave under [`LEAVE_REACH`] can move a path. A cache made before with
//! such a leave reads Stale once; every other strategy, leave and kind keeps
//! its stamp. Provenance: our own staleness design (`stamp`, the #3704 law,
//! the #8136 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PocketStrategy;

/// The radial leave under which a ring arc can bow out of its area past
/// the leave: twice the arc fit's tolerance (`ARC_FIT_TOL`, 0.01 mm).
const LEAVE_REACH: f64 = 0.02;

/// Whether an older build could post a ring arc that this one posts as
/// lines.
pub(super) fn applies(params: &OpParams) -> bool {
    let (OpParams::Pocket3D { strategy, stock_to_leave, .. }
    | OpParams::RotaryOffset { strategy, stock_to_leave, .. }
    | OpParams::MultiAxisRough { strategy, stock_to_leave, .. }) = params
    else {
        return false;
    };
    matches!(strategy, PocketStrategy::OffsetRings | PocketStrategy::Waterline) && (stock_to_leave.is_nan() || *stock_to_leave < LEAVE_REACH)
}

/// Write the #8881 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"ring-arc-in-area-8881");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn rough(kind: OpType, how: PocketStrategy, leave: f64) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket3D { strategy, stock_to_leave, .. }
        | OpParams::RotaryOffset { strategy, stock_to_leave, .. }
        | OpParams::MultiAxisRough { strategy, stock_to_leave, .. } = &mut p
        {
            (*strategy, *stock_to_leave) = (how, leave);
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_ring_rough_with_a_small_leave_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        for kind in [OpType::Pocket3D, OpType::RotaryOffset, OpType::MultiAxisRough] {
            for how in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
                for leave in [0.0, 0.01, -0.1] {
                    assert_ne!(digest(&rough(kind, how, leave)), empty, "{kind:?} {how:?} leave {leave}: an old arc reads stale");
                }
                assert_eq!(digest(&rough(kind, how, 0.3)), empty, "{kind:?} {how:?}: a leave of 0.3 keeps its arcs");
            }
            for how in [PocketStrategy::Adaptive, PocketStrategy::Zigzag, PocketStrategy::Auto] {
                assert_eq!(digest(&rough(kind, how, 0.0)), empty, "{kind:?} {how:?} fits no ring arcs");
            }
        }
        assert_eq!(digest(&seed_params(OpType::Pocket.ordinal())), empty, "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8881::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
