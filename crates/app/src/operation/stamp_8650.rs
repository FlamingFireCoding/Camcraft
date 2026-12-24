//! The scoped salt of #8650: the link from a 3D ladder level's dive to
//! its pass start, and a face mill's feed in from the open side, are
//! proved against the arcs the level's passes are walked on, not only
//! against their points. Where the arc bows over the link, the dive takes
//! another spot along the pass or dives again at the pass start. A cache
//! made before can hold the link that crosses the ring at one depth, so
//! it reads Stale once.
//!
//! Scope, read from the motion code: a level carries arcs on a ring level
//! of the plain ladder (`ladder.rs`: `ring_arcs` for Offset rings or
//! Waterline, as the op states it, and only with no rotary seam; the 3D
//! ladder never resolves Auto) and on an Adaptive level (the HSM plan's
//! proved arcs, with or without a seam). They are read only off the
//! offset shell (`arc_link::planned_arcs` reads no arc where the shell's
//! field stands). The ladder has three callers, the same three as
//! `waterline_reach`: the 3D Pocket, the Multi-Axis Rough (`rough.rs`,
//! the plain ladder) and the Rotary Offset (`rotary_offset.rs`, the
//! ladder with a seam, so Adaptive only). A Zigzag or Auto op, a shell 3D
//! Pocket, an Offset rings or Waterline Rotary Offset, and every other
//! kind cannot change and keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8398 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PocketStrategy;

/// Whether this op runs a 3D ladder level whose path #8650 can change.
pub(super) fn applies(params: &OpParams) -> bool {
    use PocketStrategy::{Adaptive, OffsetRings, Waterline};
    match params {
        OpParams::Pocket3D { strategy, shell, .. } => !*shell && matches!(strategy, OffsetRings | Waterline | Adaptive),
        OpParams::MultiAxisRough { strategy, .. } => matches!(strategy, OffsetRings | Waterline | Adaptive),
        // The seam skips `ring_arcs`: only the HSM plan carries arcs.
        OpParams::RotaryOffset { strategy, .. } => *strategy == Adaptive,
        _ => false,
    }
}

/// Write the #8650 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"pocket3d-dive-link-reads-arcs-8650");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8650): digest as a document saved before the salt did.
    static SKIP_DIVE_LINK_ARCS_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_DIVE_LINK_ARCS_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-0600-4FL";
    const ALL: [PocketStrategy; 5] =
        [PocketStrategy::Zigzag, PocketStrategy::Waterline, PocketStrategy::Adaptive, PocketStrategy::OffsetRings, PocketStrategy::Auto];

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
        let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 14.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn pocket(s: PocketStrategy, on_shell: bool) -> OpParams {
        let mut p = seed_params(OpType::Pocket3D.ordinal());
        let OpParams::Pocket3D { strategy, shell, .. } = &mut p else {
            unreachable!("the seed of a 3D Pocket");
        };
        (*strategy, *shell) = (s, on_shell);
        p
    }

    /// A Multi-Axis Rough or a Rotary Offset under strategy `s`.
    fn ladder_kind(kind: OpType, s: PocketStrategy) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        let (OpParams::MultiAxisRough { strategy, .. } | OpParams::RotaryOffset { strategy, .. }) = &mut p else {
            unreachable!("the seed of a ladder kind");
        };
        *strategy = s;
        p
    }

    /// The digest of `p` now, and as a cache made before #8650 holds it.
    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_DIVE_LINK_ARCS_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "P", None).expect("digest").0;
            SKIP_DIVE_LINK_ARCS_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_an_arc_walking_3d_ladder_off_the_shell_takes_the_8650_salt() {
        let (world, _) = world();
        for s in ALL {
            for on_shell in [false, true] {
                let p = pocket(s, on_shell);
                let rings = matches!(s, PocketStrategy::OffsetRings | PocketStrategy::Waterline | PocketStrategy::Adaptive);
                assert_eq!(applies(&p), rings && !on_shell, "{s:?}, shell {on_shell}");
                let (now, old) = stamps(&world, &p);
                assert_eq!(now != old, rings && !on_shell, "{s:?}, shell {on_shell}: the stamp moves only in scope");
            }
        }
        for s in ALL {
            let arcs = matches!(s, PocketStrategy::OffsetRings | PocketStrategy::Waterline | PocketStrategy::Adaptive);
            for (kind, scoped) in [(OpType::MultiAxisRough, arcs), (OpType::RotaryOffset, s == PocketStrategy::Adaptive)] {
                let p = ladder_kind(kind, s);
                assert_eq!(applies(&p), scoped, "{kind:?} {s:?}");
                let (now, old) = stamps(&world, &p);
                assert_eq!(now != old, scoped, "{kind:?} {s:?}: the stamp moves only in scope");
            }
        }
        for kind in [OpType::Pocket, OpType::Contour, OpType::Face] {
            let p = seed_params(kind.ordinal());
            assert!(!applies(&p), "{kind:?} is not a 3D Pocket");
            let (now, old) = stamps(&world, &p);
            assert_eq!(now, old, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_ring_3d_pocket_cache_saved_before_8650_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = pocket(PocketStrategy::OffsetRings, false);
        if let OpParams::Pocket3D { top_z, bottom_z, clearance_z, stepdown, .. } = &mut params {
            (*top_z, *bottom_z, *clearance_z, *stepdown) = (Height::fixed(14.0), Height::fixed(8.0), Height::fixed(20.0), 3.0);
        }
        h.execute(&world, CreateOperation::new(&world, "P1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_DIVE_LINK_ARCS_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P1", op.setup.as_deref()).expect("old digest").0;
        SKIP_DIVE_LINK_ARCS_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8650 salt must change the 3D Pocket stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8650-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on P1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8650 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#8650 cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache must refuse to post");
        assert!(err.contains("P1: inputs moved since generation"), "{err}");
        History::default().execute(&back, GenerateOperation::new(&back, "P1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8650::write(params, &mut h)"), "stamp_full must call the #8650 salt");
    }
}
