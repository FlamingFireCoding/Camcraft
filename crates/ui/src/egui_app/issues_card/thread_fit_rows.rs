//! The reason behind the Threading pitch's state word (#6383): an insert as
//! wide as the pitch or wider is a row of the Issues card, once, with the
//! Choose-tool fix. The page shows the word only. The row text is built
//! only when its inputs change (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`): the cache key is the input itself - the tool's
//! name, width and kind, the pitch and the tolerance - for each Threading
//! operation, never `doc_version`. Entries of an operation that is gone are
//! dropped on each collect, so a deleted or renamed operation and a newly
//! opened document leave no entry. The predicate is Generate's own.
//! Provenance: our own code over `camcraft_app::operation::thread_fit_advice`;
//! no HSMWorks material.

use std::sync::Mutex;

use camcraft_app::tools::ToolKind;
use camcraft_app::{model, operation, program_entry};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// What the row reads of one operation: the inputs of the advice.
#[derive(Clone, PartialEq)]
struct Inputs {
    tool: String,
    tool_seen: Option<(f64, ToolKind)>,
    pitch: f64,
    tolerance: f64,
}

struct Entry {
    name: String,
    inputs: Inputs,
    row: Option<IssueRow>,
}

/// One entry for each Threading operation, keyed by its inputs.
#[derive(Default)]
pub(crate) struct ThreadFitRows {
    entries: Mutex<Vec<Entry>>,
}

impl ThreadFitRows {
    /// How many entries the cache holds (the leak test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.lock().map(|e| e.len()).unwrap_or(0)
    }

    /// How many rows were built (the still-frame test reads it).
    #[cfg(test)]
    pub(crate) fn builds() -> usize {
        BUILDS.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
thread_local! {
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Add the rows of every Threading operation whose insert is too wide.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let w = &state.world;
    let Ok(mut entries) = state.checks_cache.thread_fit.entries.lock() else { return };
    let mut live: Vec<String> = Vec::new();
    for (name, e) in program_entry::sequence(w) {
        if !model::is_operation(w, &e) || program_entry::is_entry(w, &e) {
            continue;
        }
        let Some(op) = model::operation_of(w, &e) else { continue };
        let camcraft_app::operation::OpParams::Threading { pitch, tolerance, .. } = &op.params else { continue };
        let tool = model::find_by_name(w, &op.tool).and_then(|t| model::tool_of(w, &t));
        let inputs = Inputs {
            tool: op.tool.clone(),
            tool_seen: tool.as_ref().map(|t| (t.width, t.kind)),
            pitch: *pitch,
            tolerance: *tolerance,
        };
        let at = entries.iter().position(|x| x.name == name);
        let fresh = at.is_none_or(|i| entries[i].inputs != inputs);
        if fresh {
            let _span = crate::frame_cost::span("issues_thread_fit");
            #[cfg(test)]
            BUILDS.with(|n| n.set(n.get() + 1));
            let row = operation::thread_fit_advice(w, &name, &op)
                .map(|cause| IssueRow { level: Level::Review, cause, fix: Fix::ChooseTool(name.clone()) });
            let entry = Entry { name: name.clone(), inputs, row };
            match at {
                Some(i) => entries[i] = entry,
                None => entries.push(entry),
            }
        }
        live.push(name);
    }
    entries.retain(|x| live.contains(&x.name));
    out.extend(entries.iter().filter_map(|x| x.row.clone()));
}
