//! The scoped salt of #9241: the rings of a 2D Pocket, a 2D Offset and the
//! rings a 2D Adaptive falls back to post as lines an arc that is not
//! proved inside the verifier's reading of the wall. Only a radial stock
//! to leave under [`RING_BOW_LEAVE`] can move a path, so a cache made
//! before with such a leave reads Stale once. A Zigzag pocket and the
//! Trochoidal method fit no ring arcs; they, every larger leave and every
//! other kind keep their stamp. The parameters do not show which arcs
//! bow, so a program whose arcs all stayed reads Stale too.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8136
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::{AdaptiveMethod, PocketStrategy, RING_BOW_LEAVE};

/// Whether an older build could post a ring arc that this one posts as
/// lines.
pub(super) fn applies(params: &OpParams) -> bool {
    let leave = match params {
        OpParams::Pocket { strategy, stock_to_leave, .. } if *strategy != PocketStrategy::Zigzag => *stock_to_leave,
        OpParams::Offset2D { stock_to_leave, .. } => *stock_to_leave,
        OpParams::Adaptive2D { method, stock_to_leave, .. } if *method != AdaptiveMethod::Trochoidal => *stock_to_leave,
        _ => return false,
    };
    leave.is_nan() || leave < RING_BOW_LEAVE
}

/// Write the #9241 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ring-arc-wall-bow-9241");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before the salt.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn op(kind: OpType, leave: f64) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket { stock_to_leave, .. } | OpParams::Offset2D { stock_to_leave, .. } | OpParams::Adaptive2D { stock_to_leave, .. } = &mut p {
            *stock_to_leave = leave;
        }
        p
    }

    fn digest(p: &OpParams) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        write(p, &mut h);
        h.finish()
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_ring_op_with_a_small_leave_only() {
        let empty = std::hash::DefaultHasher::new().finish();
        for kind in [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D] {
            for how in [PocketStrategy::OffsetRings, PocketStrategy::Waterline, PocketStrategy::Auto, PocketStrategy::Adaptive] {
                for leave in [0.0, 0.01, 0.019, -0.1, f64::NAN] {
                    let mut p = op(kind, leave);
                    if let OpParams::Pocket { strategy, .. } = &mut p {
                        *strategy = how;
                    }
                    assert_ne!(digest(&p), empty, "{kind:?} {how:?} leave {leave}: an old arc reads stale");
                }
                // The bound itself is out: the generator reads no arc there.
                for leave in [0.02, 0.3] {
                    let mut p = op(kind, leave);
                    if let OpParams::Pocket { strategy, .. } = &mut p {
                        *strategy = how;
                    }
                    assert_eq!(digest(&p), empty, "{kind:?} {how:?}: a leave of {leave} keeps its arcs");
                }
            }
        }
        let mut zigzag = op(OpType::Pocket, 0.0);
        if let OpParams::Pocket { strategy, .. } = &mut zigzag {
            *strategy = PocketStrategy::Zigzag;
        }
        assert_eq!(digest(&zigzag), empty, "Zigzag fits no ring arcs");
        let mut troch = op(OpType::Adaptive2D, 0.0);
        if let OpParams::Adaptive2D { method, .. } = &mut troch {
            *method = AdaptiveMethod::Trochoidal;
        }
        assert_eq!(digest(&troch), empty, "the Trochoidal loops are not ring arcs");
        for other in [OpType::Pocket3D, OpType::Contour, OpType::Face] {
            assert_eq!(digest(&seed_params(other.ordinal())), empty, "{other:?} keeps its stamp");
        }
    }

    /// The stamp of an operation of `params` on a block, now and as a
    /// build before the salt wrote it.
    fn stamps(params: &OpParams) -> (u64, u64) {
        use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
        use crate::geometry::{Point3, cube};
        const TOOL: &str = "EM-1000-4FL";
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = crate::stock::StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let src = crate::operation::SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "R1", TOOL, src, params.clone()).expect("create"));
        let e = crate::model::find_by_name(&world, "R1").expect("R1");
        let op = crate::model::operation_of(&world, &e).expect("operation");
        let read = || crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "R1", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        SKIP_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_SALT.with(|c| c.set(false));
        (now, before)
    }

    // The salt is in the stamp that a saved operation is compared with:
    // a ring operation with a small leave reads Stale once, the same
    // operation with a leave that holds the bow keeps its status.
    #[test]
    fn the_stamp_of_a_saved_ring_operation_moves_with_a_small_leave_only() {
        for kind in [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D] {
            let (now, before) = stamps(&op(kind, 0.0));
            assert_ne!(now, before, "{kind:?} at stock to leave 0 goes Stale");
            let (now, before) = stamps(&op(kind, 0.3));
            assert_eq!(now, before, "{kind:?} at stock to leave 0.3 keeps its status");
        }
        let (now, before) = stamps(&seed_params(OpType::Contour.ordinal()));
        assert_eq!(now, before, "a contour keeps its status");
    }
}
