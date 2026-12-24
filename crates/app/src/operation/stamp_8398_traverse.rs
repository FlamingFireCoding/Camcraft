//! The scoped salt of the #8398 follow-up (issue number provisional: the
//! fix of a loss that #8425 brought, filed under #8398 until it has its
//! own): on the bore side, a traverse over the core that no chord cut
//! away crosses over the stock's top plus the plunge height where the
//! link's plane stands under that (`contour_bore::over_core`). A cache
//! made before can hold the rapid through the carried stock under
//! `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope, read from the motion code. The rise runs in three places, each
//! only on the bore side (Inside, Auto, or a chain row set Inside):
//! - the Ramp arm of `contour_bore::bore_entry` below the path's first
//!   engagement, where its zig-zag or fed stand-in takes the level: the
//!   transition arm `Links::arm(entry)` is Ramp (`stamp_8398`'s scope);
//! - a ring after another one at its level (`contour_step::engage_level`,
//!   `Step::traverse`): the pass link's plane is the hop plane, so the
//!   pass link is not Clearance, and the ring is entered by an arm, so
//!   the entry (first level) or the transition arm (below) is not Plunge;
//! - a tabbed level after a zig-zag of the Ramp arm. That zig-zag ran
//!   under one of the two classes above: a lower level takes the Ramp
//!   transition arm, and on the first level a ring after another one
//!   takes the Ramp entry under any transition (`contour_link::ring_entry`).
//!
//! Every other contour and every other kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 / #8398 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::links::Link;
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether this op is a 2D Contour whose path the #8398 follow-up can
/// change: the bore side's Ramp transition arm ([`super::stamp_8398::applies`]),
/// or a bore-side ring after another one entered by an arm across the hop
/// plane (the pass link is not Clearance; the entry or the transition arm
/// is not Plunge).
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    let armed = *entry != Entry3D::Plunge || links.arm(*entry) != Entry3D::Plunge;
    let ring_to_ring = links.pass != Link::Clearance && armed;
    super::stamp_8398::applies(params) || bore && ring_to_ring
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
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
    use crate::operation::{ChainOverride, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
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

    const PASSES: [Link; 3] = [Link::Retract, Link::Clearance, Link::KeepDown];

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, rows: Vec<ChainOverride>) -> OpParams {
        contour_on(s, e, transition, Link::Clearance, rows)
    }

    fn contour_on(s: Side, e: Entry3D, transition: Option<Entry3D>, pass: Link, rows: Vec<ChainOverride>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut p else {
            unreachable!("the seed of a 2D Contour");
        };
        *side = s;
        *entry = e;
        links.transition = transition;
        links.pass = pass;
        *chain_overrides = rows;
        p
    }

    /// The three ways onto the bore side.
    fn bores(e: Entry3D, t: Option<Entry3D>, pass: Link) -> [OpParams; 3] {
        [
            contour_on(Side::Inside, e, t, pass, Vec::new()),
            contour_on(Side::Auto, e, t, pass, Vec::new()),
            contour_on(Side::Outside, e, t, pass, vec![row(Some(ChainSide::Inside))]),
        ]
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
                for pass in PASSES {
                    for p in bores(e, t, pass) {
                        assert!(applies(&p), "{e:?}/{t:?}/{pass:?}: a bore-side Ramp transition is in scope");
                        let (now, old) = stamps(&world, &p);
                        assert_ne!(now, old, "{e:?}/{t:?}/{pass:?}: a cache made before must read stale");
                        n += 1;
                    }
                }
            }
        }
        assert_eq!(n, 3 * 3 * (4 + 1), "every Ramp class is read");
    }

    /// A ring after another one crosses the core at the hop plane: every
    /// arm that enters it (all but Plunge, on the first level the entry,
    /// below it the transition) is in scope under a pass link that is not
    /// Clearance. Among them, the Ramp entry under a Helix or Plunge
    /// transition: its first-level zig-zag lifts the tabbed levels below.
    #[test]
    fn a_ring_after_another_reads_stale() {
        let (world, _) = world();
        let mut n = 0;
        for e in ENTRIES {
            for t in TRANSITIONS.into_iter().filter(|&t| e != Entry3D::Plunge || t.unwrap_or(e) != Entry3D::Plunge) {
                for pass in [Link::Retract, Link::KeepDown] {
                    for p in bores(e, t, pass) {
                        assert!(applies(&p), "{e:?}/{t:?}/{pass:?}: a bore-side ring entered by an arm is in scope");
                        let (now, old) = stamps(&world, &p);
                        assert_ne!(now, old, "{e:?}/{t:?}/{pass:?}: a cache made before must read stale");
                        n += 1;
                    }
                }
            }
        }
        assert_eq!(n, 2 * 3 * (4 * 5 - 2), "every armed class is read");
        for t in [Some(Entry3D::Helix), Some(Entry3D::Plunge)] {
            assert!(applies(&contour_on(Side::Inside, Entry3D::Ramp, t, Link::Retract, Vec::new())), "{t:?}: the Ramp entry's first-level zig-zag");
        }
    }

    #[test]
    fn a_contour_that_cannot_change_keeps_its_stamp() {
        let (world, _) = world();
        let mut n = 0;
        let mut keeps = |p: &OpParams, what: String| {
            assert!(!applies(p), "{what}: out of scope");
            let (now, old) = stamps(&world, p);
            assert_eq!(now, old, "{what}: keeps its stamp");
            n += 1;
        };
        for e in ENTRIES {
            // The bore side, no Ramp transition arm: under the Clearance
            // pass link a ring after another one crosses at clearance.
            for t in TRANSITIONS.into_iter().filter(|&t| t.unwrap_or(e) != Entry3D::Ramp) {
                for p in bores(e, t, Link::Clearance) {
                    keeps(&p, format!("{e:?}/{t:?}/Clearance"));
                }
            }
            // The wall side never reaches the bore side.
            for t in TRANSITIONS {
                for pass in PASSES {
                    keeps(&contour_on(Side::Outside, e, t, pass, Vec::new()), format!("Outside {e:?}/{t:?}/{pass:?}"));
                }
            }
        }
        // A Plunge entry under a Plunge transition arm: the pass link's own
        // hop enters each ring, never an arm.
        for t in [None, Some(Entry3D::Plunge)] {
            for pass in PASSES {
                for p in bores(Entry3D::Plunge, t, pass) {
                    keeps(&p, format!("Plunge/{t:?}/{pass:?}"));
                }
            }
        }
        for kind in [OpType::Pocket, OpType::Face] {
            keeps(&seed_params(kind.ordinal()), format!("{kind:?}"));
        }
        assert_eq!(n, 3 * 4 * 4 - 3 + 4 * 5 * 3 + 2 * 3 * 3 + 2, "every class out of scope is read");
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
        let module = std::fs::read_to_string(dir.join("stamp_modules.rs")).expect("stamp_modules.rs");
        assert!(
            module.lines().any(|l| l.trim_start() == "pub(super) mod stamp_8398_traverse;"),
            "its own mod line in stamp_modules.rs"
        );
    }
}
