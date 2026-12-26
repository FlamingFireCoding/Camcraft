//! The last net under a tangent arc or line lead (#8079): no operation is
//! refused, and no post held, for a lead where the same operation with the
//! lead off is not.
//!
//! Each lead is judged alone before it is written (`rotary_lead_gate`).
//! What only the finished program shows - a C no rewind fits, the span of a
//! slide, a verify warning, carried stock a lead is the first to reach - is
//! read here, by the checks the post holds for. Where the program with
//! leads is held by a check that lead-off passes, the passes it is held at
//! are generated again without their leads, and where that is not enough
//! the program is lead-off's own, with a note.
//!
//! Lead-off is generated only when the program with leads is held, so an
//! operation whose leads all stand is generated once.
//!
//! Provenance: our own wiring of our own checks; no vendor material.

use flecs_ecs::prelude::World;

use super::super::carried_stock::Overhang;
use super::super::rotary_guided_arm::lead_gate::LeadLaw;
use super::*;
use crate::multiaxis::RotaryLead;

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// The job again, and the same operation's with the lead off: the world is
/// read while it is at hand, for the case where the leads hold the program.
pub(in crate::operation) struct LeadRuns {
    again: GenJob,
    off: GenJob,
}

/// The tangent arc or line lead `params` ask for.
fn tangent(params: &mut OpParams) -> Option<&mut RotaryLead> {
    let (OpParams::RotaryFlow { pass_lead, .. } | OpParams::RotaryGuided { pass_lead, .. }) = params else { return None };
    matches!(pass_lead, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }).then_some(pass_lead)
}

/// [`collect_job`] for a job that is run: with a tangent arc or line lead
/// it also takes the laws that lead is judged by, and the runs of the net.
pub fn collect_run(world: &World, op: &Operation, op_name: &str) -> Result<GenJob, GenError> {
    let mut job = collect_job(world, op, op_name)?;
    let mut plain = op.clone();
    let Some(lead) = tangent(&mut plain.params) else { return Ok(job) };
    *lead = RotaryLead::None;
    let law = LeadLaw {
        limits: crate::machine::OpLimits::of(world, op, op_name),
        threshold: crate::fixture_clearance::threshold_of(world, op.setup.as_deref()),
        base: None,
        barred: Vec::new(),
        #[cfg(test)]
        blind: 0,
    };
    job.lead_law = Some(Box::new(law));
    job.lead_runs = Some(Box::new(LeadRuns { again: collect_job(world, op, op_name)?, off: collect_job(world, &plain, op_name)? }));
    Ok(job)
}

/// One check that holds a program: its name, its words, and the ends of the
/// moves it names.
struct Held(&'static str, String, Vec<Point3>);

/// Every check that would hold what `made` came to.
fn held(made: &Made, law: &LeadLaw, carried: Option<&Overhang>, tool_r: f64) -> Vec<Held> {
    let (path, warns) = match made {
        Ok((path, warns)) => (path, warns),
        Err(e) => return vec![Held("generation", e.to_string(), Vec::new())],
    };
    let end = |i: usize| path.moves.get(i).map(|m| m.to);
    let mut out: Vec<Held> = Vec::new();
    for w in warns.iter().filter(|w| w.blocks_post()) {
        let (kind, at) = verify::kind_and_move(w);
        match out.iter_mut().find(|h| h.0 == kind) {
            Some(h) => h.2.extend(end(at)),
            None => out.push(Held(kind, w.to_string(), end(at).into_iter().collect())),
        }
    }
    if let Some(limits) = &law.limits {
        let (moves, spans) = limits.problems(path);
        if let Some(why) = moves.into_iter().next() {
            let alone = |m: &&crate::cl::Move| limits.leaves(&Toolpath::new(vec![**m])).is_some();
            out.push(Held("machine", why, path.moves.iter().filter(alone).map(|m| m.to).collect()));
        }
        out.extend(spans.into_iter().next().map(|why| Held("slide", why, Vec::new())));
    }
    let reached: Vec<Point3> = carried.into_iter().flat_map(|o| o.engaged_by(path, tool_r)).filter_map(end).collect();
    if !reached.is_empty() {
        out.push(Held("carried stock", "a feed move reaches carried stock outside the declared stock".into(), reached));
    }
    out
}

/// `v2::dispatch`, and under a tangent arc or line lead the net above.
pub(super) fn dispatch(mut job: GenJob, carried: Option<&Overhang>, tool_r: f64) -> Made {
    let (Some(runs), Some(law)) = (job.lead_runs.take(), job.lead_law.clone()) else { return v2::dispatch(job) };
    let LeadRuns { mut again, mut off } = *runs;
    let shape = tangent(&mut again.params).map_or("tangent", |l| l.name());
    let kind = again.params.kind();
    let first = v2::dispatch(job);
    let found = held(&first, &law, carried, tool_r);
    if found.is_empty() || matches!(first, Err(GenError::Cancelled)) {
        return first;
    }
    off.settle_prior();
    let off = v2::dispatch(off);
    let was = held(&off, &law, carried, tool_r);
    let worse = |found: Vec<Held>| -> Vec<Held> { found.into_iter().filter(|h| was.iter().all(|w| w.0 != h.0)).collect() };
    let found = worse(found);
    let (Ok((plain, _)), Some(why)) = (&off, found.first().map(|h| h.1.clone())) else { return first };
    if first.is_ok() {
        // First the passes it is held at, by name.
        let base = law.limits.as_ref().map(|l| l.extent(plain));
        let barred = found.into_iter().flat_map(|h| h.2).collect();
        again.lead_law = Some(Box::new(LeadLaw {
            base,
            barred,
            #[cfg(test)]
            blind: law.blind.saturating_sub(1),
            ..(*law).clone()
        }));
        again.settle_prior();
        let second = v2::dispatch(again);
        if matches!(second, Err(GenError::Cancelled)) || worse(held(&second, &law, carried, tool_r)).is_empty() {
            return second;
        }
    }
    off.map(|(mut path, warns)| {
        path.notes.push(format!("{kind}: no {shape} lead is written, the program is the one with the lead off - with them it would be held: {why}"));
        (path, warns)
    })
}

#[cfg(test)]
#[path = "lead_net_tests.rs"]
mod tests;
