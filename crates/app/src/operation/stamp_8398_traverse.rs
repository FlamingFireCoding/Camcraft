//! The scoped salt of the #8398 follow-up (issue number provisional: the
//! fix of a loss that #8425 brought, filed under #8398 until it has its
//! own): where the zig-zag or the fed stand-in takes a lower level of the
//! bore side's Ramp arm instead of the straight chord, no chord cut the
//! core away first, so its traverse to the lead-in's start (and a tabbed
//! level's after it) crosses over the stock's top plus the plunge height
//! where the level link's plane stands under that
//! (`contour_bore::over_core`). A cache made under #8425 can hold the
//! rapid through the carried stock under `OpStatus::Ok`, so it reads Stale
//! once.
//!
//! Scope, read from the motion code: the rise runs only in the Ramp arm of
//! `contour_bore::bore_entry` below the path's first engagement, and on a
//! tabbed level only after that arm zig-zagged. That arm is the
//! transition arm `Links::arm(entry)` on the bore side: the scope of
//! `stamp_8398`, which this reads. Every other contour and every other
//! kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 / #8398 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a 2D Contour whose path the #8398 follow-up can
/// change: [`super::stamp_8398::applies`].
pub(super) fn applies(params: &OpParams) -> bool {
    super::stamp_8398::applies(params)
}

/// Write the salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-bore-zig-traverse-over-core-8398b");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ZIG_TRAVERSE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ZIG_TRAVERSE_SALT.with(std::cell::Cell::get)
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
    use crate::machining2d::Side;
    use crate::machining3d::Entry3D;
    use crate::operation::{ChainOverride, ChainSide, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";
    const ENTRIES: [Entry3D; 4] = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc];
    const TRANSITIONS: [Option<Entry3D>; 5] =
        [None, Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Helix), Some(Entry3D::Plunge)];

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, rows: Vec<ChainOverride>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut p else {
            unreachable!("the seed of a 2D Contour");
        };
        *side = s;
        *entry = e;
        links.transition = transition;
        *chain_overrides = rows;
        p
    }

    fn row(side: Option<ChainSide>) -> ChainOverride {
        ChainOverride { entity: "sketch".into(), chain: crate::geometry::sketch_chains::ChainId(1), side, reverse: false }
    }

    /// The digest of `p` now, and as a cache made before this salt holds it.
    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "C", None).expect("digest").0;
            SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn a_bore_side_ramp_transition_reads_stale() {
        let (world, _) = world();
        let mut n = 0;
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| t.unwrap_or(e) == Entry3D::Ramp) {
                for p in [
                    contour(Side::Inside, e, t, Vec::new()),
                    contour(Side::Auto, e, t, Vec::new()),
                    contour(Side::Outside, e, t, vec![row(Some(ChainSide::Inside))]),
                ] {
                    assert!(applies(&p), "{e:?}/{t:?}: a bore-side Ramp transition is in scope");
                    let (now, old) = stamps(&world, &p);
                    assert_ne!(now, old, "{e:?}/{t:?}: a cache made before must read stale");
                    n += 1;
                }
            }
        }
        assert_eq!(n, 3 * (4 + 1), "every Ramp class is read");
    }

    #[test]
    fn a_contour_that_cannot_change_keeps_its_stamp() {
        let (world, _) = world();
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| t.unwrap_or(e) != Entry3D::Ramp) {
                for s in [Side::Inside, Side::Auto, Side::Outside] {
                    let p = contour(s, e, t, vec![row(Some(ChainSide::Inside))]);
                    assert!(!applies(&p), "{s:?}/{e:?}/{t:?}: no Ramp transition arm");
                    let (now, old) = stamps(&world, &p);
                    assert_eq!(now, old, "{s:?}/{e:?}/{t:?}: keeps its stamp");
                }
            }
            for t in TRANSITIONS.into_iter().filter(|&t| t.unwrap_or(e) == Entry3D::Ramp) {
                let p = contour(Side::Outside, e, t, Vec::new());
                assert!(!applies(&p), "{e:?}/{t:?}: an Outside Ramp never reaches the bore side");
                let (now, old) = stamps(&world, &p);
                assert_eq!(now, old, "{e:?}/{t:?}: an Outside Ramp keeps its stamp");
            }
        }
        for kind in [OpType::Pocket, OpType::Face] {
            let p = seed_params(kind.ordinal());
            assert!(!applies(&p), "{kind:?} is not a 2D Contour");
            let (now, old) = stamps(&world, &p);
            assert_eq!(now, old, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_ramp_contour_cache_saved_before_the_salt_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = contour(Side::Auto, Entry3D::Ramp, None, Vec::new());
        if let OpParams::Contour { stepdown, .. } = &mut params {
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the salt must change the Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8398b-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load the older project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a cache saved before the salt must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("the regenerated Contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt_on_its_own_line() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation");
        let stamp = std::fs::read_to_string(dir.join("stamp.rs")).expect("stamp.rs");
        assert!(
            stamp.lines().any(|l| l.trim_start().starts_with("super::stamp_8398_traverse::write(params, &mut h);") && l.matches("::write(").count() == 1),
            "stamp_full calls the salt on its own line"
        );
        let module = std::fs::read_to_string(dir.join("mod.rs")).expect("mod.rs");
        assert!(module.lines().any(|l| l.trim_start().starts_with("mod stamp_8398_traverse;") && l.matches("mod ").count() == 1), "its own mod line");
    }
}
