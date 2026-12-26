//! The post's own laws over one tangent arc or line lead of Rotary Flow or
//! Rotary Guided (#8079): the kernel hands each lead's own moves here
//! before it writes them (`multiaxis::LeadSteel`), beside what lead-off
//! writes there, and a lead with a reason against it is not written - the
//! pass keeps lead-off's plunge or lift.
//!
//! - It strikes the workholding: `fixture_struck::path_hits`, the per-op
//!   check the post gate and generation's own warnings run, on the same
//!   boxes (turning and fixed), band stack with the spindle housing, rotary
//!   axis and meshes. Where that gate reads what a lead alone does not hold
//!   (fixed steel on stacked rotaries, by the whole program's track), no
//!   lead is proved clear.
//! - It comes too near to it ([`too_near`]).
//! - The spindle's C cannot hold it: the moves carry their C words first,
//!   as the finished program does (its tips leave the tool's radial, as
//!   along a helical pass), workholding or none.
//! - It leaves the machine's travel, by the machine check's own read
//!   (`machine::OpLimits`), or outgrows a slide's stroke.
//!
//! What only the finished program shows is `generate::lead_net`'s, which
//! hands its findings back here as [`LeadLaw::base`] and `barred`.
//!
//! Provenance: our own wiring of our own laws; no vendor material consulted.

use crate::cl::Toolpath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::Point3;
use crate::machine::{AxisLimits, OpLimits};
use crate::verify::{self, FixturePart, Warning};

/// What a lead is judged by besides the workholding, read from the world
/// with the job, and what the net found on the finished program.
#[derive(Clone, Debug)]
pub(in crate::operation) struct LeadLaw {
    pub limits: Option<OpLimits>,
    /// The fixture clearance warning threshold in force, mm.
    pub threshold: f64,
    /// What the set-up reaches with the lead off, once the program with
    /// leads was found longer than a slide.
    pub base: Option<camcraft_post::machine::Extent>,
    /// Where the finished program with leads is held and lead-off's is not.
    pub barred: Vec<Point3>,
    /// The net's own pins: in how many runs no lead is judged alone.
    #[cfg(test)]
    pub blind: u8,
}

/// Whether a lead that comes within `lead` mm of a fixture is too near to
/// it, where lead-off comes within `off` there (`None`: not known), under
/// the clearance warning `threshold`. The user's ruling of 2026-12-26 on
/// #8652: no new clearance warning; nearer than lead-off over the threshold
/// is no fault. The rest is our reading, not the ruling: where lead-off is
/// under the threshold already, a lead may stand as near as it, not nearer.
/// This one function is the whole rule.
fn too_near(lead: f64, off: Option<f64>, threshold: f64) -> bool {
    /// Float dust between two reads of one distance, mm.
    const SAME: f64 = 1e-6;
    lead < threshold && off.is_none_or(|off| lead < off - SAME)
}

/// The workholding, the tool and the axis the post gate judges the op by.
#[derive(Clone, Copy, Debug)]
pub(in crate::operation) struct LeadGate<'a> {
    pub tool: (&'a crate::tools::ToolGeom, &'a camcraft_tools::holder_profile::HolderStack),
    /// The boxes that turn with the part, and those that stand still.
    pub steel: (&'a [FixtureBox], &'a [FixtureBox]),
    pub axis: (Option<verify::RotaryAxis>, bool),
    pub spindle: Option<(f64, f64)>,
    pub meshes: &'a [MeshedFixture],
    pub machine: Option<&'a (String, Vec<AxisLimits>)>,
    /// The spindle line C turns the part about, the kind's tolerance and name.
    pub stamp: (Option<crate::multiaxis::axis::Axis>, f64, &'static str),
    pub law: Option<&'a LeadLaw>,
}

const STEEL: &str = "the workholding (a tagged fixture or the machine table)";

impl<'a> LeadGate<'a> {
    /// The law as the kernel takes it; nothing with no workholding, no
    /// spindle C to hold the lead's pose and no machine to leave.
    pub(in crate::operation) fn law(&'a self) -> Option<&'a dyn crate::multiaxis::LeadSteel> {
        (!self.steel.0.is_empty() || !self.steel.1.is_empty() || self.stamp.0.is_some() || self.law.is_some_and(|l| l.limits.is_some() || !l.barred.is_empty())).then_some(self)
    }

    /// Whether two rotaries or more turn the work: the gate then may judge
    /// the fixed boxes along the track of the whole program (#1973).
    fn stacked(&self) -> bool {
        self.machine.is_some_and(|(_, r)| r.iter().filter(|a| a.rotary && a.turns_part == Some(true)).count() > 1)
    }

    /// Why the post gate would hold the lead `path` (its C words stated)
    /// for the workholding.
    fn strike(&self, path: &Toolpath) -> Option<String> {
        let hit = crate::fixture_struck::path_hits(path, self.tool, &self.workholding(), self.spindle, self.meshes).into_iter().find_map(|w| match w {
            Warning::FixtureHit { fixture_part, .. } => Some(fixture_part),
            _ => None,
        })?;
        let part = match hit {
            FixturePart::Shank => "shank",
            FixturePart::Holder => "holder",
            FixturePart::Spindle => "spindle housing",
            FixturePart::Rapid => "body on a rapid",
            FixturePart::Flute => "flutes",
        };
        Some(format!("the tool's {part} would strike {STEEL}, by the post gate's own check"))
    }

    fn workholding(&self) -> verify::Workholding<'_> {
        verify::Workholding { turning: self.steel.0, fixed: self.steel.1, axis: self.axis.0, a_turn_short: self.axis.1, chain: None }
    }

    /// Why the lead `path` comes too near to a fixture beside `off`, each
    /// part of the tool against each fixture as the clearance report
    /// measures them; `worded` is the lead with its C words. What the report
    /// cannot measure (fixed steel under a turning C, a move that turns the
    /// tool) is read by the gate's own check on steel grown by the threshold.
    fn nearness(&self, path: &Toolpath, off: &Toolpath, worded: &Toolpath) -> Option<String> {
        let threshold = self.law.map(|l| l.threshold).filter(|t| *t > 0.0)?;
        let (turning, fixed) = self.steel;
        let near = |how: String| format!("the tool would come {how} {STEEL}, nearer than lead-off there and under the {threshold:.3} mm clearance threshold");
        let stack = verify::steel_stack(self.tool.0, self.tool.1, self.spindle);
        let boxes = || turning.iter().map(|b| (b, false)).chain(fixed.iter().map(|b| (b, true)));
        let mut unread = self.stamp.0.is_some() && !fixed.is_empty();
        for (b, still) in boxes() {
            let mut owners = self.meshes.iter().filter(|m| m.aabb == *b);
            let mesh = match (boxes().filter(|o| o.0 == b).count(), owners.next(), owners.next()) {
                (1, Some(m), None) => m.mesh().ok(),
                _ => None,
            };
            let read = |p: &Toolpath| verify::clearance::path_clearance_to_fixture(p, &stack, b, mesh, still, self.axis.0.as_ref(), crate::operation::GOUGE_TOL);
            let Some(on) = read(path) else {
                unread = true;
                continue;
            };
            let was = read(off);
            unread |= was.as_ref().is_none_or(|w| on.unjudged_moves > w.unjudged_moves);
            let was = was.map_or([None; 4], |w| [w.cutter, w.shank, w.holder, w.spindle]);
            for (part, was) in [on.cutter, on.shank, on.holder, on.spindle].into_iter().zip(was) {
                if let Some(part) = part.filter(|p| too_near(p.distance_mm, was.map(|w| w.distance_mm), threshold)) {
                    return Some(near(format!("within {:.3} mm of", part.distance_mm.max(0.0))));
                }
            }
        }
        let grown = || crate::fixture_struck::path_hits_within(worded, self.tool, &self.workholding(), self.spindle, self.meshes, threshold);
        (unread && !grown().is_empty()).then(|| near("near to".into()))
    }
}

impl crate::multiaxis::LeadSteel for LeadGate<'_> {
    fn strikes(&self, path: &Toolpath, off: &Toolpath) -> Option<String> {
        #[cfg(test)]
        if self.law.is_some_and(|l| l.blind > 0) {
            return None;
        }
        if !self.steel.1.is_empty() && self.stacked() {
            return Some(format!("beside {STEEL}, fixed steel on stacked rotaries is judged along the whole program, not a lead"));
        }
        let (c, tol, kind) = self.stamp;
        let worded = match super::super::rotary_gate::stamp_spindle_c(path.clone(), c, (self.machine, super::super::rotary_gate::Unwind::Radial), tol, kind) {
            Ok(p) => p,
            Err(e) => return Some(format!("the spindle's C cannot hold it: {e}")),
        };
        if let Some(why) = self.strike(&worded).or_else(|| self.nearness(path, off, &worded)) {
            return Some(why);
        }
        let law = self.law?;
        if let Some(limits) = &law.limits {
            if let Some(axis) = limits.leaves(path) {
                return Some(format!("it would leave the machine's {axis} travel, by the post's own machine check"));
            }
            if let Some(axis) = law.base.as_ref().and_then(|base| limits.outgrows(base, path)) {
                return Some(format!("it would span more than the machine's {axis} slide is long"));
            }
        }
        let barred = |p: Point3| law.barred.iter().any(|q| (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z) < 1e-6);
        path.moves.iter().skip(1).any(|m| barred(m.to)).then(|| "the finished program would be held at it, where lead-off's is not".to_owned())
    }
}

#[cfg(test)]
#[path = "rotary_lead_gate_tests.rs"]
mod tests;
