//! #6547: the machinist's review of a posted plate program. One plunge of a peck
//! or deep drill is cycle 200; Q204 is the hop plane; a call of the tool that
//! is running writes no stop and no spindle or coolant toggle; the tip-height
//! stop is a post option; the program ends with the final retract; a repeated
//! position is not written. The stream is `cycles.cnc` (tool T3 in every
//! operation, flood off), changed where a test needs it.

use super::*;
use serde_json::json;

const CYCLES: &str = include_str!("cycles.cnc");

fn blocks(nc: &str) -> Vec<String> {
    nc.lines()
        .map(|l| match l.split_once(' ') {
            Some((n, rest)) if n.parse::<u32>().is_ok() => rest.to_string(),
            _ => l.trim().to_string(),
        })
        .collect()
}

fn count(nc: &str, word: &str) -> usize {
    blocks(nc).iter().filter(|b| *b == word).count()
}

/// The stream with the Peck operation made one plunge (Q at least the travel).
fn one_plunge(kind: &str) -> String {
    let from = "CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 4000 P 0 F 100000\n\
Plunge X 105000 Y 20000 Z 7000 F 100000\nRapid X 105000 Y 20000 Z 8000\n\
Plunge X 105000 Y 20000 Z 3000 F 100000\nRapid X 105000 Y 20000 Z 4000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\nRapid X 105000 Y 20000 Z 11000\n";
    assert!(CYCLES.contains(from), "the Peck operation of the stream");
    let to = if kind == "PECK" {
        "CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 24000 P 0 F 100000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\nRapid X 105000 Y 20000 Z 11000\n"
    } else {
        "CYCLE DEEP X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 24000 P 300 F 100000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\n"
    };
    CYCLES.replacen(from, to, 1)
}

#[test]
fn a_peck_that_is_one_plunge_posts_cycle_200() {
    let nc = post(MCH, &one_plunge("PECK"), &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    assert!(b.iter().any(|x| x == "CYCL DEF 200 DRILLING ~"), "{nc}");
    assert!(b.iter().any(|x| x == "CYCL CALL"), "{nc}");
    assert!(b.iter().any(|x| x == "Q202=+10 ~"), "the whole depth in one plunge: {nc}");
    assert!(!b.iter().any(|x| x.ends_with("R0 F100")), "no chain of L feeds: {nc}");
}

#[test]
fn a_deep_drill_that_is_one_plunge_posts_cycle_200_with_its_dwell() {
    let nc = post(MCH, &one_plunge("DEEP"), &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    assert!(b.iter().any(|x| x == "CYCL DEF 200 DRILLING ~"), "{nc}");
    assert!(b.iter().any(|x| x == "Q211=+0.3"), "the dwell at the depth: {nc}");
    assert!(!b.iter().any(|x| x.starts_with("CYCL DEF 9")), "{nc}");
}

#[test]
fn a_peck_with_several_plunges_stays_a_chain() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    assert!(!peck.contains("CYCL DEF 200"), "{nc}");
}

#[test]
fn the_cycle_retracts_to_the_hop_plane_and_the_post_writes_no_lift() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    // The stream lifts to Z12 (preset frame Z+7) over a hole that has R at Z11
    // and the entry at Z10: Q204 is 2, not the 1 of R.
    assert!(drill.contains("Q204=+2 ~"), "{drill}");
    // The second hole is reached at the hop plane; no lift is written after a call.
    let b = blocks(drill);
    let call = b.iter().position(|x| x == "CYCL CALL").unwrap();
    assert_eq!(b[call + 1], "L X+15 Y+5 Z+7 R0 FMAX", "{drill}");
    assert!(!b.iter().any(|x| x == "L X+5 Y+5 Z+7 R0 FMAX"), "{drill}");
}

#[test]
fn a_call_of_the_tool_that_is_running_writes_no_stop_and_no_toggle() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    // T3 in all three drilling operations: one TOOL CALL, one tip-height stop,
    // one spindle start; M9/M5 once at the end (the stream has no tool change).
    let first = nc.find("; OPERATION Drill").unwrap();
    let peck = nc.find("; OPERATION Peck").unwrap();
    let deep = nc.find("; OPERATION Deep").unwrap();
    let rigid = nc.find("; OPERATION Rigid tap").unwrap();
    for part in [&nc[peck..deep], &nc[deep..rigid]] {
        let mut b = blocks(part);
        // M9 and M5 before the next tool are written ahead of its operation comment.
        if part.as_ptr() == nc[deep..rigid].as_ptr() {
            assert_eq!(b[b.len() - 3..], ["M9", "M5", ""], "{nc}"); // "" is the next block number
            b.truncate(b.len() - 3);
        }
        assert!(!b.iter().any(|x| x.starts_with("TOOL CALL") || x == "M0" || x == "M3" || x == "M5" || x == "M9"), "{nc}");
        assert!(!b.iter().any(|x| x.contains("TIP HEIGHT")), "{nc}");
        assert_eq!(b[1], "L M140 MB MAX", "the retract stays: {nc}");
    }
    assert!(blocks(&nc[first..peck]).iter().any(|x| x == "TOOL CALL 3 Z S1500"));
}

#[test]
fn a_new_speed_of_the_same_tool_calls_it_again_without_the_tip_height_stop() {
    let stream = CYCLES.replacen("PARAM SpindleSpeed 1500\nPARAM WorkOffset 2\nPARAM OriginX 100\nPARAM OriginY 25\nPARAM OriginZ 5\nPARAM ClearancePlane 15\nPARAM RetractPlane 12\nPARAM TopOfStock 10\nPARAM StockXYLeft 80\nPARAM StockXYRight 120\nPARAM StockXYFront 10\nPARAM StockXYBack 40\nPARAM StockZTop 10\nPARAM StockZBottom -3\nPARAM Coolant off\nTOOL 3 DRILL-6\nSECTION\nRapid X 105000 Y 20000", "PARAM SpindleSpeed 2000\nPARAM WorkOffset 2\nPARAM OriginX 100\nPARAM OriginY 25\nPARAM OriginZ 5\nPARAM ClearancePlane 15\nPARAM RetractPlane 12\nPARAM TopOfStock 10\nPARAM StockXYLeft 80\nPARAM StockXYRight 120\nPARAM StockXYFront 10\nPARAM StockXYBack 40\nPARAM StockZTop 10\nPARAM StockZBottom -3\nPARAM Coolant off\nTOOL 3 DRILL-6\nSECTION\nRapid X 105000 Y 20000", 1);
    assert_ne!(stream, CYCLES);
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    // The held M9 and M5 come before the operation comment.
    let before = blocks(&nc[..nc.find("; OPERATION Peck").unwrap()]);
    assert_eq!(before[before.len() - 3..], ["M9", "M5", ""], "{nc}"); // "" is the next block number
    assert_eq!(&b[1..3], ["TOOL CALL 3 Z S2000", "L M140 MB MAX"], "{nc}");
    assert!(!peck.contains("TIP HEIGHT") && !b.iter().any(|x| x == "M0"), "{nc}");
}

#[test]
fn the_tip_height_stop_of_a_new_tool_is_an_option_that_is_on_by_default() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    assert_eq!(count(&nc, "; CHECK ACTUAL TIP HEIGHT AND ENTIRE XY PATH"), 3, "{nc}");
    let on = post(MCH, CYCLES, &json!({"tipHeightStop": true})).unwrap();
    assert_eq!(on, nc);
    let off = post(MCH, CYCLES, &json!({"tipHeightStop": false})).unwrap();
    assert!(!off.contains("TIP HEIGHT"), "{off}");
    // The change stop of the quill stays: it is not the tip-height stop.
    assert_eq!(count(&off, "M0"), count(&nc, "M0") - 3, "{off}");
    assert!(off.contains("; THEN INSTALL TOOL 4"), "{off}");
}

#[test]
fn the_program_ends_with_the_final_retract() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let b = blocks(&nc);
    let n = b.len();
    assert_eq!(b[n - 5..], ["M9", "M5", "L M140 MB MAX", "M2", "END PGM CAMCRAFT MM"], "{nc}");
}

#[test]
fn a_repeated_position_is_not_written() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let b = blocks(&nc);
    for pair in b.windows(2) {
        assert!(!(pair[0] == pair[1] && pair[0].starts_with("L ")), "{nc}");
    }
    // The section start goes to Z+10 once: the stream's own rapid to that point is not written.
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    assert_eq!(blocks(drill).iter().filter(|x| x.contains("Z+10 R0 FMAX")).count(), 2, "{drill}");
}
