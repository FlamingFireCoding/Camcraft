//! The deep-hole pecking chain of a toolpath (#4095): its holes post as the plain moves of
//! the chain, so no cycle record of theirs reaches a post, and the dump marks the section so
//! that a post may allow its drill the axial feed that the chain makes outside a cycle.
//!
//! Provenance: our own design (a section parameter beside the existing comment parameters).

use super::cnc::{CycleRec, Record};
use crate::cl::{MoveKind, Toolpath};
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

/// The records after the cycle record `records[i]` that its chain properties are read from
/// (`ChainFeedRate`, `ChainBottomZ`, `HopZ`). A hole's chain ends at the next cycle record,
/// but in a section that [`mark`] marked the next hole may be a chain hole, whose record is
/// withheld: there the chain also ends at the first cutting move outside the hole's own
/// column (the same strict test as `hop_z`), or the canned hole would be given the bottom of
/// the hole after it and a post that checks its depth against the chain would refuse the
/// section (#9295). A section with no mark is read as it always was.
pub(super) fn after<'a>(records: &'a [Record], i: usize, c: &CycleRec) -> &'a [Record] {
    let rest = records.get(i + 1..).unwrap_or_default();
    let before = records.get(..i).unwrap_or_default();
    let marked = before
        .iter()
        .rev()
        .take_while(|r| !matches!(r, Record::Section { begin: false }))
        .any(|r| matches!(r, Record::Param { name, value } if name == "DeepPeckChain" && value.as_bool() == Some(true)));
    if !marked {
        return rest;
    }
    let outside = |r: &Record| matches!(r, Record::Move(m) if m.kind != MoveKind::Rapid && ((m.x - c.x).abs() >= SAME_XY || (m.y - c.y).abs() >= SAME_XY));
    &rest[..rest.iter().position(outside).unwrap_or(rest.len())]
}

/// How close (mm) a move's XY must be to the hole to be in its column (as `fine_bore`).
const SAME_XY: f64 = 1e-6;
