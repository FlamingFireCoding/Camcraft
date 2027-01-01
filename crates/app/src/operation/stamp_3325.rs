//! #3325: the salt of a Circular with an exit point. Its last ring ran on to
//! the exit ray over its own cut, and the post held it as a crossing. A path
//! cached before that fix reads Stale and is made again. Each other Circular,
//! also one with a start point alone, keeps its stamp.
//!
//! Provenance: our own staleness design (see `stamp`).

use std::hash::Hasher;

use super::super::super::types::OpParams;
use crate::schema::Operation;

/// Write the salt where `op` is a Circular with an exit point.
pub(super) fn write(op: &Operation, h: &mut std::hash::DefaultHasher) {
    if matches!(&op.params, OpParams::Circular { picks, .. } if !picks.exit.is_empty()) {
        h.write(b"camcraft-circular-exit-ray-3325");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;
    use crate::operation::{OpType, SrcRef, seed_params};
    use crate::path_picks::PathPick;

    #[test]
    fn only_a_circular_with_an_exit_point_takes_the_3325_salt() {
        let salted = |kind: OpType, start: bool, exit: bool| {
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
            let pick = |on: bool| on.then(|| PathPick::xy(Point2::new(1.0, 2.0))).into_iter().collect::<Vec<_>>();
            if let OpParams::Circular { picks, .. } | OpParams::Contour { picks, .. } = &mut op.params {
                (picks.start, picks.exit) = (pick(start), pick(exit));
            }
            let mut h = std::hash::DefaultHasher::new();
            write(&op, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        assert!(salted(OpType::Circular, false, true), "the cache with the run-on reads stale");
        assert!(salted(OpType::Circular, true, true), "with a start point too");
        assert!(!salted(OpType::Circular, true, false), "a start point alone: the stamp is the one it had");
        assert!(!salted(OpType::Circular, false, false), "no point: the stamp is the one it had");
        assert!(!salted(OpType::Contour, true, true), "another kind keeps its stamp");
    }
}
