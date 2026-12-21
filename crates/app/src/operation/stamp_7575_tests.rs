//! Pins of the #7575 stamp salt: a rotary cache judged without the flute
//! read is Stale, the turns that a verdict read are part of the stamp
//! (#7667), and no other kind's stamp moves. Our own fixtures.

use super::*;
use crate::commands::{AddTool, History, ImportModel, LoadMachine};
use crate::geometry::{Point3, cube};
use crate::operation::{GenStamp, OpType, SrcRef, current_stamp, seed_params};

const ROTARY: [OpType; 5] = [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided];

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    world
}

fn stamp(world: &World, kind: OpType) -> GenStamp {
    let part = SrcRef::Entity("part".into());
    current_stamp(world, "BN-0600", &part, &seed_params(kind.ordinal()), "Op", None).expect("digest")
}

#[test]
fn a_rotary_cache_judged_before_the_flute_read_is_stale() {
    let world = world();
    let before = |kind| {
        SKIP_SALT.with(|c| c.set(true));
        let s = stamp(&world, kind);
        SKIP_SALT.with(|c| c.set(false));
        s
    };
    for kind in ROTARY {
        assert_ne!(before(kind), stamp(&world, kind), "{kind:?}");
    }
    for kind in [OpType::Pocket, OpType::Finish3D] {
        assert_eq!(before(kind), stamp(&world, kind), "{kind:?} keeps its stamp");
    }
}

#[test]
fn turning_the_nest_over_makes_a_rotary_cache_stale() {
    let mut m = crate::machine::parse_mch(include_str!("../../../../assets/machines/tilthead.mch")).expect("tilt head");
    let world = world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "a.mch".into(), Some(m.clone())).expect("A outer"));
    let a_outer = [OpType::RotaryContour, OpType::Pocket].map(|k| stamp(&world, k));
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.parent = (a.name == "A").then(|| "B".to_owned());
    }
    h.execute(&world, LoadMachine::new(&world, "b.mch".into(), Some(m)).expect("B outer"));
    let b_outer = [OpType::RotaryContour, OpType::Pocket].map(|k| stamp(&world, k));
    assert_ne!(a_outer[0], b_outer[0], "the verdict read other turns");
    assert_eq!(a_outer[1], b_outer[1], "a pocket reads none");
}
