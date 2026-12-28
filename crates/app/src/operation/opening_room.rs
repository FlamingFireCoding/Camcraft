//! #9295: how high the opening of a Drill operation with a stated chip-break retract may go on the
//! machine that its setup mounts. The generator goes up to 1 mm over the R plane there and back
//! (`motion::drilling::chip_break`, law 5). `main` posts the same operation with no retract stated
//! without that height, so the height stays inside the two Z limits that the machine check holds a
//! program to (`machine::check_ops`): the end of the travel, and the length of the slide, which
//! the whole program of the setup must fit on, tool lengths included.
//!
//! The machine can also be mounted or changed after the path was generated, and another operation
//! can reach lower later. Then the path may go higher than the machine does. The check refuses it,
//! and [`outgrown`] says that this height is the reason and that a new path has less of it. The
//! operation is not marked out of date: a room that does not matter to the path would mark it too.
//!
//! Provenance: CamCraft's own machine check; no vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::drilling::ZRoom;
use crate::machine::Machine;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::{active_program, model, setup, tool_body};
use camcraft_post::machine::Extent;
use flecs_ecs::prelude::World;

fn stated(op: &Operation) -> bool {
    matches!(&op.params, OpParams::Drill { chip_break, .. } if chip_break.stated())
}

/// The room of `op`, named `name`, in world Z. `ceiling` is the highest tip Z of the travel. The
/// other operations of the setup count with the path that they have now.
pub(super) fn of(world: &World, op: &Operation, name: &str, machine: Option<&Machine>, ceiling: Option<f64>) -> ZRoom {
    let Some(slide) = machine.filter(|_| stated(op)).and_then(|m| m.axis(2)).and_then(|z| z.stroke) else {
        return ZRoom { top: ceiling, slide: None };
    };
    // The gauge line over the tip, as the machine check measures it.
    let length = |tool: &str| -> Option<f64> {
        let e = model::find_by_name(world, tool)?;
        let t = tool_body::judged(world, &e, model::tool_of(world, &e)?).ok()?.0;
        Some(t.flute_len + t.shank_len + t.holder_len)
    };
    let mut others = Extent::new();
    let here = setup::effective(world, op.setup.as_deref());
    for (other, e) in active_program::membership(world).active {
        let Some(o) = model::operation_of(world, &e).filter(|o| other != name && setup::effective(world, o.setup.as_deref()) == here) else { continue };
        if let (Some(cache), Some(l)) = (model::toolpath_of(world, &e), length(&o.tool)) {
            others.add_path(&cache.path, &o.tool, l);
        }
    }
    let over_the_others = others.least(2).zip(length(&op.tool)).map(|(low, own)| low + slide - own);
    ZRoom { top: [ceiling, over_the_others].into_iter().flatten().reduce(f64::min), slide: Some(slide) }
}

/// The finding at an operation whose `path` opens higher over R than `machine` has room for, where
/// a path that is generated now does not: the height, and nothing else of the opening, is too much.
/// `origin` is the work offset's origin.
pub(crate) fn outgrown(world: &World, op: &Operation, name: &str, machine: &Machine, origin: [f64; 3], path: &Toolpath) -> Option<String> {
    let [down, up, back, ..] = path.moves.as_slice() else { return None };
    if !stated(op) || [down, up, back].iter().any(|m| m.kind != MoveKind::Rapid) {
        return None;
    }
    let ceiling = machine.axis(2).and_then(|z| z.program_travel()).map(|(lo, hi)| origin[2] + lo.max(hi));
    let low = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let end = of(world, op, name, Some(machine), ceiling).end(low) + 1e-6;
    // The clearance plane or R over the end is no matter of this height: `main`'s path reaches it too.
    (down.from.z.max(down.to.z) <= end && end < up.to.z).then(|| {
        format!(
            "{name}: the path was generated for more room over the R plane than this machine has now (the short rapid over the \
             first hole that a stated chip-break retract opens with) - generate {name} again"
        )
    })
}
