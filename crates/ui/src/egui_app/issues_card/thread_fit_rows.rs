//! The reason behind the Threading pitch's state word (#6383): an insert as
//! wide as the pitch or wider is a row of the Issues card, once, with the
//! Choose-tool fix. The page shows the word only. The rows are built once
//! per edit revision (the #2238 frame-cost rule in `crates/ui/AGENTS.md`):
//! the cache holds the rows of the current revision only, so a fixed pair, a
//! deleted or renamed operation and a newly opened document leave no row
//! (`doc_version` only grows). The predicate is Generate's own.
//! Provenance: our own code over `camcraft_app::operation::thread_fit_advice`;
//! no HSMWorks material.

use std::sync::{Arc, Mutex};

use camcraft_app::{model, operation, program_entry};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The rows of one edit revision.
#[derive(Default)]
pub(crate) struct ThreadFitRows {
    slot: Mutex<Option<(u64, Arc<Vec<IssueRow>>)>>,
}

impl ThreadFitRows {
    /// How many rows the cache holds (the leak test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.slot.lock().ok().and_then(|s| s.as_ref().map(|(_, r)| r.len())).unwrap_or(0)
    }

    /// How many times the rows were built (the still-frame test reads it).
    #[cfg(test)]
    pub(crate) fn builds() -> usize {
        BUILDS.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
thread_local! {
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn build(state: &State) -> Vec<IssueRow> {
    #[cfg(test)]
    BUILDS.with(|n| n.set(n.get() + 1));
    let w = &state.world;
    program_entry::sequence(w)
        .into_iter()
        .filter(|(_, e)| model::is_operation(w, e) && !program_entry::is_entry(w, e))
        .filter_map(|(name, e)| {
            let op = model::operation_of(w, &e)?;
            let cause = operation::thread_fit_advice(w, &name, &op)?;
            Some(IssueRow { level: Level::Review, cause, fix: Fix::ChooseTool(name) })
        })
        .collect()
}

/// Add the rows (cached by `doc_version`).
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let cache = &state.checks_cache.thread_fit;
    let rows = match cache.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((v, rows)) if *v == state.doc_version => Arc::clone(rows),
            _ => {
                let _span = crate::frame_cost::span("issues_thread_fit");
                let rows = Arc::new(build(state));
                *slot = Some((state.doc_version, Arc::clone(&rows)));
                rows
            }
        },
        Err(_) => Arc::new(build(state)),
    };
    out.extend(rows.iter().cloned());
}
