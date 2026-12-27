//! The deep-hole pecking chain of a toolpath (#4095): its holes post as the plain moves of
//! the chain, so no cycle record of theirs reaches a post, and the dump marks the section so
//! that a post may allow its drill the axial feed that the chain makes outside a cycle.
//!
//! Provenance: our own design (a section parameter beside the existing comment parameters).

use super::cnc::{CycleRec, Record};
use crate::cl::Toolpath;
use serde_json::json;

/// A hole whose chain no canned cycle makes: the deep-hole pecking group (#4095), or a Peck
/// cycle with a stated chip-break retract (#9295: a control's G73 takes its back-off from a
/// machine parameter or fixes it, so the program cannot state it).
fn chain_only(c: &crate::cl::Cycle) -> bool {
    c.deep.is_some() || c.chip_break.stated()
}

/// `PARAM DeepPeckChain true` when any cycle of `t` is such a hole.
pub(super) fn mark(t: &Toolpath, out: &mut Vec<Record>) {
    if t.cycles.iter().any(chain_only) {
        out.push(Record::Param { name: "DeepPeckChain".into(), value: json!(true) });
    }
}

/// The cycle records of `owned` that a post sees: not those of a chain hole.
pub(super) fn plain_cycles<'a>(t: &Toolpath, owned: &'a [CycleRec]) -> Vec<&'a CycleRec> {
    let chain_only: std::collections::BTreeSet<usize> = t.cycles.iter().filter(|c| chain_only(c)).map(|c| c.first_move).collect();
    owned.iter().filter(|c| !chain_only.contains(&c.first_move)).collect()
}
