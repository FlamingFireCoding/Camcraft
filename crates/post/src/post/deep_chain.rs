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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{ArcPlane, CycleKind};
    use crate::post::cnc::MoveRec;

    fn cycle() -> CycleRec {
        CycleRec { kind: CycleKind::Drill, x: 5.0, y: 5.0, r_z: 1.0, bottom_z: -3.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(100.0) }
    }

    fn mv(kind: MoveKind, x: f64, z: f64) -> Record {
        Record::Move(MoveRec { kind, x, y: 5.0, z, feed: None, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
    }

    fn mark_rec(on: bool) -> Record {
        Record::Param { name: "DeepPeckChain".into(), value: json!(on) }
    }

    /// The canned hole at X5 (to Z-3), then the plain moves of a hole at X9 (to Z-12).
    fn holes() -> Vec<Record> {
        vec![
            Record::Cycle(cycle()),
            mv(MoveKind::Plunge, 5.0, -3.0),
            mv(MoveKind::Rapid, 5.0, 4.0),
            mv(MoveKind::Rapid, 9.0, 4.0),
            mv(MoveKind::Rapid, 9.0, 1.0),
            mv(MoveKind::Plunge, 9.0, -12.0),
            mv(MoveKind::Rapid, 9.0, 4.0),
        ]
    }

    fn section(mark: Option<bool>) -> Vec<Record> {
        let mut r: Vec<Record> = mark.map(mark_rec).into_iter().collect();
        r.push(Record::Section { begin: true });
        r.extend(holes());
        r.push(Record::Section { begin: false });
        r
    }

    fn chain_len(records: &[Record], from: usize) -> usize {
        let i = from + records[from..].iter().position(|r| matches!(r, Record::Cycle(_))).expect("a cycle record");
        after(records, i, &cycle()).len()
    }

    #[test]
    fn a_marked_section_ends_the_chain_before_the_next_holes_cut() {
        // The plunge, the lift and the two rapids to the next hole; not its plunge.
        assert_eq!(chain_len(&section(Some(true)), 0), 4);
    }

    #[test]
    fn a_section_with_no_mark_or_a_false_mark_is_read_to_its_end() {
        for mark in [None, Some(false)] {
            let r = section(mark);
            let i = r.iter().position(|x| matches!(x, Record::Cycle(_))).expect("cycle");
            assert_eq!(after(&r, i, &cycle()).len(), r.len() - i - 1, "{mark:?}");
        }
    }

    #[test]
    fn the_mark_of_an_earlier_section_does_not_reach_the_next_one() {
        let mut r = section(Some(true));
        let second = r.len();
        r.extend(section(None));
        let i = second + r[second..].iter().position(|x| matches!(x, Record::Cycle(_))).expect("cycle");
        assert_eq!(after(&r, i, &cycle()).len(), r.len() - i - 1);
        assert_eq!(chain_len(&r, 0), 4, "the first section is still its own");
    }

    #[test]
    fn a_cutting_move_in_the_holes_own_column_and_a_rapid_outside_it_stay_in_the_chain() {
        let mut r = vec![mark_rec(true), Record::Section { begin: true }, Record::Cycle(cycle())];
        // A fine-bore shape: cut, a lateral rapid off the axis, the rapid out, a second cut in the column.
        r.extend([mv(MoveKind::Feed, 5.0, -3.0), mv(MoveKind::Rapid, 5.2, -3.0), mv(MoveKind::Rapid, 5.2, 1.0), mv(MoveKind::Rapid, 5.0, 1.0), mv(MoveKind::Feed, 5.0, -3.0)]);
        assert_eq!(after(&r, 2, &cycle()).len(), 5);
    }
}
