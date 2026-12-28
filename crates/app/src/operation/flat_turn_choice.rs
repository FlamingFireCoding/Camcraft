//! #8658: a 2D Contour beside a "Do not touch" item keeps the flat turns of its helixes
//! only where the laws of the job say no more of them than of the path without them.
//!
//! A turn goes nowhere where the tool does not go on the rest of the path
//! (`contour_avoid_flat_turn`), but it goes there earlier, when more stock stands. The
//! laws read that after the planner. So a job that made a turn, and that is refused or has
//! a finding or a note on a move, runs once more without the turns. The turns stay
//! only where that run says the same of the same moves; else its answer is the answer.
//!
//! This is round all of [`member::run_job`]: what another rule decides there, it decides
//! for each of the two runs. A path with nothing to say is not made again. A cancelled
//! job stays cancelled.
//!
//! The job gives each of its plans the [`FlatTurns`] of the run, on whatever thread the
//! plan is made (the chains of a sketch are planned on more than one). They say whether
//! a turn was made. The path does not: that of a tilted plane has no arcs.
//!
//! Provenance: our own rule; no vendor material consulted.

use super::*;
use crate::machining2d::FlatTurns;

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// Run a job of [`collect_job`]. It names no `World`, so it can run on a worker thread.
///
/// # Errors
/// The refusal of [`member::run_job`], of the job without the flat turns where it was made.
pub fn run_job(job: GenJob) -> Made {
    #[cfg(test)]
    let made = |job| tests::heard(member::run_job(job));
    #[cfg(not(test))]
    let made = member::run_job;
    settled(job, made)
}

/// `run` on `job`, or `run` on it without the flat turns.
fn settled(job: GenJob, run: impl Fn(GenJob) -> Made) -> Made {
    if job.avoid.is_none() || !matches!(job.params, OpParams::Contour { .. }) {
        return run(job);
    }
    let turns = FlatTurns::default();
    let again = with(job.clone(), &FlatTurns::none());
    let ours = run(with(job, &turns));
    let says = match &ours {
        Err(e) => !matches!(e, GenError::Cancelled),
        Ok((path, found)) => !found.iter().all(is_of_the_plan) || path.notes.iter().any(|n| is_of_a_turn(n) || is_of_a_move(n)),
    };
    if !(turns.any() && says) {
        return ours;
    }
    let main = run(again);
    match (&ours, &main) {
        (Ok(o), Ok(m)) if nothing_new(o, m) => ours,
        _ => main,
    }
}

/// `job` with `turns` for each path that it makes.
fn with(mut job: GenJob, turns: &FlatTurns) -> GenJob {
    if let Some(alone) = job.alone.as_mut() {
        alone.flat_turns = turns.clone();
    }
    job.flat_turns = turns.clone();
    job
}

/// The findings that say a note of the planner again, at the first cut. The plan is
/// the one with the lines, so both runs have them.
fn is_of_the_plan(w: &Warning) -> bool {
    use Warning as W;
    matches!(w, W::StrategyFallback { .. } | W::EntryNotRecommended { .. } | W::EntryStandIn { .. } | W::PlungeIntoStock { .. } | W::StandInDive { .. })
}

/// Whether a note names a move by its number, or says that no move reaches a carried stock.
fn is_of_a_move(note: &str) -> bool {
    note.starts_with(CARRIED_OUTSIDE_NOTED) || note.split("move ").skip(1).any(|n| n.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether each finding and each note of `ours` is one of `lines` too.
fn nothing_new(ours: &(Toolpath, Vec<Warning>), lines: &(Toolpath, Vec<Warning>)) -> bool {
    let mut left: Vec<&Warning> = lines.1.iter().collect();
    let found = ours.1.iter().all(|w| {
        let at = left.iter().position(|v| same((w, &ours.0), (v, &lines.0)));
        at.map(|at| left.swap_remove(at)).is_some()
    });
    found && ours.0.notes.iter().all(|n| lines.0.notes.contains(n))
}

/// Whether two findings say the same of the same moves. An arc for some lines gives the
/// later moves other numbers.
fn same((w, ours): (&Warning, &Toolpath), (v, lines): (&Warning, &Toolpath)) -> bool {
    let moves = |w: &Warning, t: &Toolpath| verify::moves_named(w).map(|at| at.map(|at| t.moves.get(at).copied()));
    let (a, b) = (moves(w, ours), moves(v, lines));
    a == b && !a.contains(&Some(None)) && said(w).is_some_and(|s| said(v) == Some(s))
}

/// What a finding says, without the numbers of its moves.
fn said(w: &Warning) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(w).ok()?;
    for fields in v.as_object_mut()?.values_mut().filter_map(serde_json::Value::as_object_mut) {
        fields.remove("at");
        fields.remove("moves");
    }
    Some(v)
}

/// Whether a note says that a turn could not go in.
fn is_of_a_turn(note: &str) -> bool {
    note.starts_with("entry: the flat turn of the helix")
}

#[cfg(test)]
#[path = "flat_turn_choice_tests.rs"]
mod tests;
