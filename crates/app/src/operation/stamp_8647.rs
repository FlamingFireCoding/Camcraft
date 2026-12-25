//! The scoped salt of #8647 (a loss that #8425, the #8398 fix, brought):
//! on the bore side, a traverse over the core that no chord cut away
//! crosses over the stock's top plus the plunge height where the link's
//! plane stands under that (`contour_bore_over::over_core`). A cache
//! made before can hold the rapid through the carried stock under
//! `OpStatus::Ok`, so it reads Stale once.
//!
//! Scope, read from the motion code. Every rise is on the bore side
//! (Inside, Auto, or a chain row set Inside), and it moves a traverse only
//! where that traverse ran under clearance (`over_core` is capped there),
//! so at the hop plane. Two links give that plane:
//! - the pass link, where it is not Clearance: a ring after another one at
//!   its level (`contour_step::engage_level`, `Step::traverse` from
//!   `contour_link::ring_entry`), entered by an arm, so the entry (first
//!   level) or the transition arm (below) is not Plunge;
//! - the level link, where it is Retract (Keep down and Auto lift to
//!   clearance where they do not stay down): the Ramp transition arm's
//!   own zig-zag or fed stand-in (`contour_bore::bore_entry`); a tabbed
//!   level after a zig-zag, of that arm or of the Ramp entry on the first
//!   level; and a ring or a helix that a "Do not touch" item moved to a
//!   new start (#8529, `contour_avoid_start::step_down`: `Step::traverse`
//!   from the level link), for every arm, Plunge included, and every pass
//!   link.
//!
//! `params` does not hold the items, so the last class is [`beside_an_item`],
//! which `stamp_salts` writes beside the #8529 salt.
//!
//! Every other contour and every other kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 / #8398 pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::links::Link;
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Can a ring of this op be cut on the bore side?
fn bore(side: Side, rows: &[super::ChainOverride]) -> bool {
    side != Side::Outside || rows.iter().any(|o| o.side == Some(ChainSide::Inside))
}

/// Whether this op is a 2D Contour whose path #8647 can change with no
/// "Do not touch" item: on the bore side, a ring entered by an arm across
/// the pass link's hop plane, or, under a Retract level link, a Ramp
/// transition arm or tabs under a Ramp entry.
pub(in crate::operation) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, tab_count, .. } = params else {
        return false;
    };
    let arm = links.arm(*entry);
    let ring_to_ring = links.pass != Link::Clearance && (*entry != Entry3D::Plunge || arm != Entry3D::Plunge);
    let zigs = arm == Entry3D::Ramp || *tab_count > 0 && *entry == Entry3D::Ramp;
    bore(*side, chain_overrides) && (ring_to_ring || links.level == Link::Retract && zigs)
}

/// Whether #8647 can change this op's path where a "Do not touch" item
/// stands beside it: a bore-side 2D Contour under a Retract level link,
/// whatever its arms and its pass link.
pub(super) fn beside_an_item(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { side, links, chain_overrides, .. }
        if links.level == Link::Retract && bore(*side, chain_overrides))
}

/// Write the salt of a contour with "Do not touch" items into `h` where
/// [`beside_an_item`] holds.
pub(in crate::operation) fn write_beside_an_item(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if beside_an_item(params) && !skip_salt() {
        h.write(b"contour-bore-item-traverse-over-core-8647");
    }
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-bore-zig-traverse-over-core-8647");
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

/// What `f` digests in a document saved before the salts did.
#[cfg(test)]
pub(in crate::operation) fn before_the_salts<T>(f: impl FnOnce() -> T) -> T {
    SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(true));
    let digest = f();
    SKIP_ZIG_TRAVERSE_SALT.with(|c| c.set(false));
    digest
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
    /// Every level link of a 2D Contour; only Retract crosses at the hop plane.
    const LEVELS: [Link; 4] = [Link::Retract, Link::Clearance, Link::KeepDown, Link::Auto];

    /// The arms, the links and the tabs of a contour.
    #[derive(Clone, Copy, Debug)]
    struct Class {
        entry: Entry3D,
        transition: Option<Entry3D>,
        pass: Link,
        level: Link,
        tabs: u32,
    }

    impl Class {
        fn all() -> Vec<Self> {
            let mut out = Vec::new();
            for entry in ENTRIES {
                for transition in TRANSITIONS {
                    for pass in PASSES {
                        for level in LEVELS {
                            out.extend([0, 3].map(|tabs| Self { entry, transition, pass, level, tabs }));
                        }
                    }
                }
            }
            out
        }

        fn arm(self) -> Entry3D {
            self.transition.unwrap_or(self.entry)
        }

        /// A ring after another one, entered by an arm at the hop plane.
        fn ring_to_ring(self) -> bool {
            self.pass != Link::Clearance && (self.entry != Entry3D::Plunge || self.arm() != Entry3D::Plunge)
        }

        fn on(self, s: Side, rows: Vec<ChainOverride>) -> OpParams {
            let mut p = seed_params(OpType::Contour.ordinal());
            let OpParams::Contour { side, entry, links, chain_overrides, tab_count, .. } = &mut p else {
                unreachable!("the seed of a 2D Contour");
            };
            (*side, *entry, *chain_overrides, *tab_count) = (s, self.entry, rows, self.tabs);
            (links.transition, links.pass, links.level) = (self.transition, self.pass, self.level);
            p
        }

        /// The three ways onto the bore side.
        fn bores(self) -> [OpParams; 3] {
            [
                self.on(Side::Inside, Vec::new()),
                self.on(Side::Auto, Vec::new()),
                self.on(Side::Outside, vec![row(Some(ChainSide::Inside))]),
            ]
        }
    }

    fn row(side: Option<ChainSide>) -> ChainOverride {
        ChainOverride { entity: "sketch".into(), chain: crate::geometry::sketch_chains::ChainId(1), side, reverse: false }
    }

    /// The digest of `p` now, and as a cache made before this salt holds it.
    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let now = || current_stamp(world, TOOL, &part, p, "C", None).expect("digest").0;
        (now(), before_the_salts(now))
    }

    /// Reads the bore-side contours of each class that `of` takes: in scope
    /// or not, and Stale or not. Returns how many classes it read.
    fn read(of: impl Fn(Class) -> bool, stale: bool) -> usize {
        let (world, _) = world();
        let classes: Vec<Class> = Class::all().into_iter().filter(|&c| of(c)).collect();
        for &c in &classes {
            for p in c.bores() {
                assert_eq!(applies(&p), stale, "{c:?}: in scope");
                let (now, old) = stamps(&world, &p);
                assert_eq!(now != old, stale, "{c:?}: a cache made before reads stale");
            }
        }
        classes.len()
    }

    #[test]
    fn a_bore_side_ramp_transition_reads_stale() {
        let n = read(|c| c.level == Link::Retract && c.arm() == Entry3D::Ramp, true);
        assert_eq!(n, 3 * 2 * (4 + 1), "every Ramp class is read");
    }

    /// A ring after another one crosses the core at the hop plane: every
    /// arm that enters it (all but Plunge, on the first level the entry,
    /// below it the transition) is in scope under a pass link that is not
    /// Clearance, whatever the level link. Among them, the Ramp entry under
    /// a Helix or Plunge transition: its first-level zig-zag lifts the
    /// tabbed levels below.
    #[test]
    fn a_ring_after_another_reads_stale() {
        let n = read(Class::ring_to_ring, true);
        assert_eq!(n, 2 * 4 * 2 * (4 * 5 - 2), "every armed class is read");
    }

    /// The Ramp entry zig-zags on the first level, down from clearance, and
    /// a tabbed level below it crosses the core at the level link's hop
    /// plane: any transition, any pass link.
    #[test]
    fn tabs_under_a_ramp_entry_read_stale() {
        let n = read(|c| c.level == Link::Retract && c.entry == Entry3D::Ramp && c.tabs > 0, true);
        assert_eq!(n, 5 * 3, "every tabbed Ramp entry is read");
    }

    /// No traverse of these runs under clearance over a core that a rise can
    /// reach. With a "Do not touch" item some of them do: `beside_an_item`
    /// salts those (`stamp_8647_item_tests`).
    #[test]
    fn a_contour_that_cannot_change_keeps_its_stamp() {
        let lifts = |c: Class| c.level == Link::Retract && (c.arm() == Entry3D::Ramp || c.entry == Entry3D::Ramp && c.tabs > 0);
        let n = read(|c| !c.ring_to_ring() && !lifts(c), false);
        // Of 4 * 5 arms, 2 are Plunge under Plunge: they keep the stamp on
        // all 3 * 4 * 2 links and tabs. Else the pass link is Clearance:
        // 18 * 2 on each of 3 level links, and under Retract all but the 5
        // Ramp arms (2 of them of a Ramp entry) and the other 3 Ramp
        // entries with tabs.
        assert_eq!(n, 2 * 24 + 18 * 2 * 3 + (18 * 2 - 5 * 2 - 3), "every class out of scope is read");

        let (world, _) = world();
        let keeps = |p: &OpParams, what: String| {
            assert!(!applies(p) && !beside_an_item(p), "{what}: out of scope");
            let (now, old) = stamps(&world, p);
            assert_eq!(now, old, "{what}: keeps its stamp");
        };
        // The wall side never reaches the bore side.
        for c in Class::all() {
            keeps(&c.on(Side::Outside, Vec::new()), format!("Outside {c:?}"));
        }
        for kind in [OpType::Pocket, OpType::Face] {
            keeps(&seed_params(kind.ordinal()), format!("{kind:?}"));
        }
    }

    #[test]
    fn a_ramp_contour_cache_saved_before_the_salt_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let class = Class { entry: Entry3D::Ramp, transition: None, pass: Link::Clearance, level: Link::Retract, tabs: 0 };
        let mut params = class.on(Side::Auto, Vec::new());
        if let OpParams::Contour { stepdown, .. } = &mut params {
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        let old = before_the_salts(|| current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0);
        assert_ne!(current, old, "the salt must change the Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8647-pre-salt-{}.camproj", std::process::id()));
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
            stamp.lines().any(|l| l.trim_start().starts_with("super::stamp_8647::write(params, &mut h);") && l.matches("::write(").count() == 1),
            "stamp_full calls the salt on its own line"
        );
        let module = std::fs::read_to_string(dir.join("stamp_modules.rs")).expect("stamp_modules.rs");
        assert!(
            module.lines().any(|l| l.trim_start() == "pub(super) mod stamp_8647;"),
            "its own mod line in stamp_modules.rs"
        );
    }
}
