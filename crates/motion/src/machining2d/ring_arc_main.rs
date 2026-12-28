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
//! Neither is proved to cut no deeper than `main`. The same holds for
//! the corner arcs of blended turns: a corner that `main` rounds and
//! that stays sharp on the walked arc is cut to its vertex, which can
//! be a vertex of a round join (measured: 0.0010 mm deeper at a wall
//! point, job `30306-0` of the round-4 comparison).
//!
//! So a path with a ring arc put back to lines is made a second time
//! with the fit of `main`. Where the crossing law gave an arc up in
//! either of the two, or the two count their corners in different ways
//! (the counts of each verdict, and the largest corner rest), the path of
//! `main` is the one that is posted. The cost is a second run of the
//! emitter for a path with such an arc, and of no other path. What the
//! keep-out emitter plans before its ring fit is planned once ([`Kept`]).

use std::cell::{Cell, RefCell};

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Region;
use crate::verify::AvoidSpec;

use super::super::corner_relief::ResolvedRelief;
use super::super::fillet_tally::FilletTally;
use super::super::pocket_avoid::{AvoidSource, pocket_avoid_over_once};
use super::super::pocket_avoid_level::LevelPlan;
use super::super::pocket_emit::{PocketWalks, emit_passes_once};
use super::super::{GenError, PocketParams};

/// What one thread's run of [`or_main`] knows: whether one runs,
/// whether it runs the fit of `main`, the ring arcs put back to lines,
/// the times the crossing law gave arcs up, and what the corner tallies
/// of the path's notes come to.
#[derive(Clone, Copy, Default)]
struct Run {
    on: bool,
    main: bool,
    held: usize,
    crossed: usize,
    corners: u64,
}

thread_local! {
    static RUN: Cell<Run> = const { Cell::new(Run { on: false, main: false, held: 0, crossed: 0, corners: 0 }) };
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

/// A corner tally goes into the notes of a path: its counts by verdict
/// and its largest corner rest. Two paths that round the same corners in
/// the same way come to the same sum.
pub(in super::super) fn count_corners(t: &FilletTally) {
    let counts = [t.corners, t.rounded, t.toward_part, t.reversal, t.tiny, t.blocked, t.curved, t.seam, t.crossed];
    let sum = counts.iter().fold(t.max_rest.to_bits(), |h, k| h.wrapping_mul(0x0100_0000_01b3).wrapping_add(*k as u64 + 1));
    let run = RUN.get();
    RUN.set(Run { corners: run.corners.wrapping_add(sum), ..run });
}

/// The path of `emit`; or, where it put a ring arc back to lines, and
/// the crossing law gave an arc up in it or in the path with the fit of
/// `main`, or the two tally their corners in different ways, that
/// second path. A call inside a call is the outer one's.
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
    let second = RUN.get();
    if first.crossed + second.crossed > 0 || first.corners != second.corners { main } else { ours }
}

/// The results of one planning step of the first run of [`or_main`], one
/// for each time the step ran.
pub(in super::super) struct Once<T> {
    kept: RefCell<Vec<T>>,
    taken: Cell<usize>,
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Self { kept: RefCell::default(), taken: Cell::default() }
    }
}

impl<T: Clone> Once<T> {
    /// What `plan` gives; in the run with the fit of `main`, what it gave
    /// at the same turn of the first run. A turn that the first run did
    /// not keep (it was an error, or there was no first run) is planned.
    pub(in super::super) fn get<E>(&self, plan: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        if main_fit() {
            let turn = self.taken.replace(self.taken.get() + 1);
            if let Some(t) = self.kept.borrow().get(turn) {
                return Ok(t.clone());
            }
            return plan();
        }
        let t = plan()?;
        self.kept.borrow_mut().push(t.clone());
        Ok(t)
    }
}

/// What the keep-out emitter plans at each level before its ring fit, for
/// the two runs of one path. The fit comes after it and does not change
/// it, so the second run would plan the same again.
#[derive(Default)]
pub(in super::super) struct Kept {
    /// The keep-out region at the level, and the one of the descent to it.
    pub regions: Once<(Region, Region)>,
    /// The passes of the level, and the path's notes up to them.
    pub plans: Once<(Option<LevelPlan>, Vec<String>)>,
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
    let kept = Kept::default();
    or_main(|| pocket_avoid_over_once(base_center, p, initial_notes.clone(), hold_crossings, reliefs, avoid, src, &kept))
}

#[cfg(test)]
#[path = "ring_arc_main_tests.rs"]
mod tests;
