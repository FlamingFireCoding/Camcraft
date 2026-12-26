//! One operation's moves against the machine of its setup, with no world
//! to read (#8079): what a generation job takes along, so that a lead the
//! post's machine check would refuse is known before it is written.
//!
//! One law: [`judge_path`] is the machine check's own read of a path
//! (`check_ops` calls it for the post), and the slide spans are judged by
//! its `check_span`, over the set-up's other operations as they stood when
//! the job was collected.
//!
//! Provenance: our own wiring of our own checks; no vendor material.

use camcraft_post::machine::{Extent, SourceLocation};
use flecs_ecs::prelude::World;

use super::{Machine, MachineCheck, feeds_on_slides, lathe_stroke, posting};
use crate::cl::{Move, Toolpath};
use crate::model;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::Tool;

/// The pose, feed and travel findings of one operation's `path`, exactly
/// the post's. True when a lathe's own stroke law judged the travel.
#[allow(clippy::too_many_arguments)] // `check_path_on`'s own reads
pub(super) fn judge_path(
    out: &mut MachineCheck,
    name: &str,
    (params, tool_name, tool): (&OpParams, &str, &Tool),
    path: &Toolpath,
    machine: &Machine,
    (origin, flip): ([f64; 3], [bool; 3]),
    on_slides: bool,
) -> bool {
    // #647: on a lathe the slides are judged on the POSTED path's
    // meridian radius (`lathe_stroke`), not on the cache's world X.
    let lathe_judged = lathe_stroke::judge(out, name, params, tool_name, tool, path, machine, origin);
    // #6981: only milling work on a mill's own slides is judged per axis.
    out.check_path_on(on_slides, machine, Some(SourceLocation::Operation(name)), path, origin, flip, !lathe_judged);
    lathe_judged
}

/// The whole protrusion from the spindle nose to the tip.
fn length(tool: &Tool) -> f64 {
    tool.flute_len + tool.shank_len + tool.holder_len
}

/// What the machine check reads of one operation, taken from the world.
#[derive(Clone, Debug)]
pub(crate) struct OpLimits {
    machine: Machine,
    name: String,
    params: OpParams,
    tool: (String, Tool),
    frame: ([f64; 3], [bool; 3]),
    on_slides: bool,
    /// What the set-up's other operations reach, as last generated.
    others: Extent,
}

impl OpLimits {
    /// The limits of `op`, or `None` where no machine is mounted (which
    /// checks nothing) or the tool cannot be read (refused elsewhere).
    pub(crate) fn of(world: &World, op: &Operation, name: &str) -> Option<Self> {
        let tool_of = |tool: &str| {
            let e = model::find_by_name(world, tool)?;
            Some(crate::tool_body::judged(world, &e, model::tool_of(world, &e)?).ok()?.0)
        };
        let setup = op.setup.as_deref();
        let machine = super::of_setup(world, setup).1?;
        let mine = crate::setup::effective(world, setup);
        let mut others = Extent::new();
        for (other, e) in crate::active_program::active(world) {
            let Some(o) = model::operation_of(world, &e).filter(|o| other != name && crate::setup::effective(world, o.setup.as_deref()) == mine) else { continue };
            if let (Some(cache), Some(tool)) = (model::toolpath_of(world, &e), tool_of(&o.tool)) {
                others.add_path(&cache.path, &o.tool, length(&tool));
            }
        }
        Some(OpLimits {
            machine,
            name: name.to_owned(),
            params: op.params.clone(),
            tool: (op.tool.clone(), tool_of(&op.tool)?),
            frame: (posting::wcs_context(world, setup).1, crate::setup_wcs_flip::of_setup(world, setup)),
            on_slides: feeds_on_slides(world, op),
            others,
        })
    }

    fn judge(&self, machine: &Machine, path: &Toolpath) -> (MachineCheck, bool) {
        let mut out = MachineCheck::default();
        let lathe = judge_path(&mut out, &self.name, (&self.params, &self.tool.0, &self.tool.1), path, machine, self.frame, self.on_slides);
        (out, lathe)
    }

    /// What the set-up reaches with `path` in this operation's place.
    pub(crate) fn extent(&self, path: &Toolpath) -> Extent {
        let mut all = self.others.clone();
        all.add_path(path, &self.tool.0, length(&self.tool.1));
        all
    }

    /// What the post's machine check would say of the finished `path`: the
    /// findings of its moves, then those of the set-up's slide spans.
    pub(crate) fn problems(&self, path: &Toolpath) -> (Vec<String>, Vec<String>) {
        let (moves, lathe) = self.judge(&self.machine, path);
        let mut spans = MachineCheck::default();
        if !lathe {
            spans.check_span(&self.machine, "the setup", &self.extent(path));
        }
        (moves.problems, spans.problems)
    }

    /// The linear axis whose travel the moves of `path` leave. Poses and
    /// feeds are not read: `path` is a piece of a program, whose rotary
    /// words follow from the moves before it.
    pub(crate) fn leaves(&self, path: &Toolpath) -> Option<&str> {
        let bare = Toolpath::new(path.moves.iter().map(|m| Move { axis: None, rotary: None, feed: None, ..*m }).collect());
        (0..3).find_map(|k| {
            let axis = self.machine.axis(k)?;
            axis.travel?;
            let one = Machine { axes: vec![axis.clone()], ..self.machine.clone() };
            (!self.judge(&one, &bare).0.problems.is_empty()).then_some(axis.name.as_str())
        })
    }

    /// The linear axis whose stated stroke would not hold `base`, the
    /// set-up's extent, with moves like those of `path` added.
    pub(crate) fn outgrows(&self, base: &Extent, path: &Toolpath) -> Option<&str> {
        let mut more = Extent::new();
        more.add_path(path, &self.tool.0, length(&self.tool.1));
        base.outgrown_by(&more, &self.machine)
    }
}
