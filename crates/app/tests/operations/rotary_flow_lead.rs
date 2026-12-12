//! #6762: the Rotary Flow tangential lead through the operation. On the
//! laid bar's neck band on the microARC's stated A (the rotary suite's
//! fixture), the lead-on program generates, writes its leads, and the
//! simulation's verify raises no warning the lead-off program does not
//! raise; the lead rides the edit stamp only when it is on, and the
//! command door refuses a radius that is not above 0 by name.
//!
//! Provenance: our own fixture (`common::rotary_bar`) over our own
//! machine file and commands; nothing of vendor binaries.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm and its
//! stamp), camcraft-motion (rotary_lead), app::verify.

use std::mem::discriminant;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine};
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::tools::catalog;

use crate::common::rotary_bar::{band_picks, laid_at, params, Kind};

fn flow(lead: RotaryLead) -> OpParams {
    let mut p = params(Kind::Flow);
    if let OpParams::RotaryFlow { pass_lead, .. } = &mut p {
        *pass_lead = lead;
    }
    p
}

/// The laid bar on the microARC's stated A, the flow op over the neck
/// band with `lead`, generated.
fn world_with(lead: RotaryLead) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    let op = CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), flow(lead));
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

#[test]
fn the_lead_on_flow_verifies_with_no_new_warning() {
    let read = |lead| {
        let world = world_with(lead);
        let e = model::find_by_name(&world, "OP").expect("op");
        assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "{lead:?}: the band generates");
        let cached = model::toolpath_of(&world, &e).expect("a cached path");
        (cached.path.notes.clone(), cached.warnings.clone())
    };
    let (_, off) = read(RotaryLead::None);
    let (notes, on) = read(RotaryLead::Tangential { radius: 2.0 });
    let written = notes.iter().find(|n| n.contains("lead-ins and")).expect("the notes count the leads");
    assert!(!written.contains(" 0 lead-ins"), "no lead was written on the neck band: {notes:?}");
    for w in &on {
        assert!(
            off.iter().any(|o| discriminant(o) == discriminant(w)),
            "the lead raises a warning the plunge does not: {w:?} (off: {off:?})"
        );
    }
}

#[test]
fn the_lead_rides_the_stamp_only_when_on() {
    let stamp = |lead| {
        let world = world_with(lead);
        let e = model::find_by_name(&world, "OP").expect("op");
        let op = model::operation_of(&world, &e).expect("operation");
        operation::op_stamp(&world, &op, "OP").expect("a stamp")
    };
    let off = stamp(RotaryLead::None);
    let on = stamp(RotaryLead::Tangential { radius: 2.0 });
    assert_ne!(off, on, "a lead edit must regenerate");
    assert_ne!(on, stamp(RotaryLead::Tangential { radius: 2.5 }), "a radius edit must regenerate");
}

#[test]
fn the_command_door_refuses_a_lead_radius_by_name() {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    for bad in [0.0, -1.0] {
        let why = CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), flow(RotaryLead::Tangential { radius: bad }))
            .err()
            .unwrap_or_else(|| panic!("radius {bad} was let through"));
        assert!(why.to_string().contains("tangential lead radius"), "{bad}: {why}");
    }
}
