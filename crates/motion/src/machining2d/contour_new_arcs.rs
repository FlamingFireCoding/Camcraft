//! #8738: when the new arcs of `contour_avoid_arcs` go into the path of a job.
//!
//! The app plans on after the generator gave a path: it reads the stock along that path
//! and plans again with it. An arc is read a little wider than the lines below it, so an
//! arc could change the plan. So a job of the app runs under [`watched`]: the generator
//! gives the path with its lines, the arcs are kept here, and [`given`] puts them into
//! the complete path. What the app plans is then the plan with the lines.
//!
//! The laws of the job read the path after that. Under [`without`] the job has no new
//! arcs, so the app can ask what the laws say of the lines.
//!
//! With neither of them the generator gives the arcs at once.
//!
//! Provenance: our own rule; no vendor material consulted.

use std::cell::RefCell;

use crate::cl::{Move, Toolpath};

use super::{Swap, cut_end, splice};

/// The state of one job on its thread.
#[derive(Default)]
struct Job {
    without: bool,
    /// Each cut that has new arcs: its lines, and the arcs by their place in it.
    cuts: Vec<(Vec<Move>, Vec<Swap>)>,
    given: bool,
}

thread_local! {
    static JOB: RefCell<Option<Job>> = const { RefCell::new(None) };
}

/// Sets the job of this thread, and at its end the one before it, after a panic too.
struct Scope(Option<Job>);

impl Scope {
    fn open(job: Job) -> Self {
        Self(JOB.replace(Some(job)))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        JOB.set(self.0.take());
    }
}

/// What `job` gives, and whether [`given`] put a new arc into a path of it. In a job
/// that is [`without`] them there is none.
pub fn watched<T>(job: impl FnOnce() -> T) -> (T, bool) {
    let _scope = Scope::open(Job { without: none_asked(), ..Job::default() });
    let made = job();
    (made, JOB.with_borrow(|j| j.as_ref().is_some_and(|j| j.given)))
}

/// What `job` gives with no new arc.
pub fn without<T>(job: impl FnOnce() -> T) -> T {
    let _scope = Scope::open(Job { without: true, ..Job::default() });
    job()
}

/// Whether no new arc is asked for.
pub(super) fn none_asked() -> bool {
    JOB.with_borrow(|j| j.as_ref().is_some_and(|j| j.without))
}

/// Keep the new arcs of `path` for [`given`], cut by cut. `false` where no job asks for it.
pub(super) fn keep(path: &Toolpath, swaps: &[Swap]) -> bool {
    JOB.with_borrow_mut(|j| {
        let Some(job) = j else { return false };
        each_cut(path, |at, lines| {
            let here = swaps.iter().filter(|s| s.at >= at && s.end <= at + lines.len());
            let arcs: Vec<Swap> = here.map(|s| Swap { at: s.at - at, end: s.end - at, arc: s.arc }).collect();
            if !arcs.is_empty() {
                job.cuts.push((lines.to_vec(), arcs));
            }
        });
        true
    })
}

/// `path` with the kept arcs, in each cut that has the lines they were made for.
#[must_use]
pub fn given(path: Toolpath) -> Toolpath {
    let mut swaps = Vec::new();
    JOB.with_borrow_mut(|j| {
        let Some(job) = j.as_mut().filter(|j| !j.cuts.is_empty()) else { return };
        each_cut(&path, |at, lines| {
            let known = job.cuts.iter().find(|(of, _)| of == lines);
            swaps.extend(known.iter().flat_map(|(_, arcs)| arcs).map(|s| Swap { at: s.at + at, end: s.end + at, arc: s.arc }));
        });
        job.given |= !swaps.is_empty();
    });
    if swaps.is_empty() { path } else { splice(&path, &swaps) }
}

/// Call `read` with each cut of `path`: where it starts, and its lines.
fn each_cut(path: &Toolpath, mut read: impl FnMut(usize, &[Move])) {
    let mut at = 0;
    while at < path.moves.len() {
        let end = cut_end(path, at);
        if end > at {
            read(at, &path.moves[at..end]);
        }
        at = end.max(at + 1);
    }
}

#[cfg(test)]
#[path = "contour_new_arcs_tests.rs"]
mod tests;
