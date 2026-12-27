//! #9276: a path keeps the fit of `main` as a whole where the crossing
//! law acts on it.
//!
//! The crossing law (`arc_cross`) runs after the ring fit and gives an
//! arc that crosses another feed back to its chords. Where #9241 puts a
//! ring arc back to lines (`arc_wall_bow`), the feeds that the law reads
//! are other ones than on `main`, and it can decide in another way:
//!
//! - it keeps an arc that `main` gives up. That arc bows past chords
//!   that `main` posts as lines (measured: 0.0049 mm deeper at a wall
//!   point, job `34142-0` of the round-4 comparison);
//! - or it gives up an arc that `main` keeps, as a whole, with no reading
//!   of which of its chords may be lines.
//!
//! Neither is proved to cut no deeper than `main`. So a path with a ring
//! arc put back to lines is made a second time with the fit of `main`,
//! and where the crossing law gave up an arc in either of the two, the
//! path of `main` is the one that is posted. The cost is a second run of
//! the emitter for a path with such an arc, and of no other path.

use std::cell::Cell;

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Region;
use crate::verify::AvoidSpec;

use super::super::corner_relief::ResolvedRelief;
use super::super::pocket_avoid::{AvoidSource, pocket_avoid_over_once};
use super::super::pocket_emit::{PocketWalks, emit_passes_once};
use super::super::{GenError, PocketParams};

/// What one thread's run of [`or_main`] knows: whether one runs,
/// whether it runs the fit of `main`, the ring arcs put back to lines
/// and the times the crossing law gave arcs up.
#[derive(Clone, Copy, Default)]
struct Run {
    on: bool,
    main: bool,
    held: usize,
    crossed: usize,
}

thread_local! {
    static RUN: Cell<Run> = const { Cell::new(Run { on: false, main: false, held: 0, crossed: 0 }) };
}

/// Ends a run, also where the emitter panics.
struct End;

impl Drop for End {
    fn drop(&mut self) {
        RUN.set(Run::default());
    }
}

/// Whether the ring fit is to be the one of `main`: no arc is read.
pub(super) fn main_fit() -> bool {
    RUN.get().main
}

/// `n` ring arcs went back to lines.
pub(super) fn count_held(n: usize) {
    let run = RUN.get();
    RUN.set(Run { held: run.held + n, ..run });
}

/// The crossing law gave arcs up.
pub(in super::super) fn count_crossed() {
    let run = RUN.get();
    RUN.set(Run { crossed: run.crossed + 1, ..run });
}

/// The path of `emit`; or, where it put a ring arc back to lines and the
/// crossing law gave an arc up in it or in the path with the fit of
/// `main`, that second path. A call inside a call is the outer one's.
pub(super) fn or_main<T>(emit: impl Fn() -> T) -> T {
    if RUN.get().on {
        return emit();
    }
    let _end = End;
    RUN.set(Run { on: true, ..Run::default() });
    let ours = emit();
    let first = RUN.get();
    if first.held == 0 {
        return ours;
    }
    RUN.set(Run { on: true, main: true, ..Run::default() });
    let main = emit();
    if first.crossed + RUN.get().crossed > 0 { main } else { ours }
}

/// `pocket_emit::emit_passes_once` under [`or_main`].
pub(in super::super) fn emit_pocket_passes(b: PathBuilder, p: &PocketParams, walks: PocketWalks<'_>) -> Result<Toolpath, GenError> {
    or_main(|| emit_passes_once(b.clone(), p, walks.clone()))
}

/// `pocket_avoid::pocket_avoid_over_once` under [`or_main`].
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn pocket_avoid_over(
    base_center: &Region,
    p: &PocketParams,
    initial_notes: Vec<String>,
    hold_crossings: bool,
    reliefs: &[ResolvedRelief],
    avoid: &AvoidSpec,
    src: AvoidSource<'_>,
) -> Result<Toolpath, GenError> {
    or_main(|| pocket_avoid_over_once(base_center, p, initial_notes.clone(), hold_crossings, reliefs, avoid, src))
}

#[cfg(test)]
#[path = "ring_arc_main_tests.rs"]
mod tests;
