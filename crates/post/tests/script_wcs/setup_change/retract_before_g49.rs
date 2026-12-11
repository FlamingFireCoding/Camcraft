//! #4372: the #4341 law for Haas, Tormach and LinuxCNC. A later section's
//! preamble cancels the length offset (G49) before its tool change. Z goes
//! up by the post's own retract first, once, and never on the first
//! section; a setup-change stop that already lifted Z is not followed by a
//! second lift.
//! Provenance: our synthetic streams; the posts' own retract options.

use super::{machine, read, words};
use camcraft_post::cl::{MoveKind, PathBuilder};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{AfterOperation, Dump, cnc, dump, engine};
use serde_json::{Value, json};

const POSTS: &[&str] = &["haas", "tormach", "linuxcnc"];

/// Two operations on two tools (or the same tool twice), ending at Z25.
fn two_tools(second_tool: u32, after: AfterOperation) -> Vec<cnc::Record> {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 25.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    b.push(MoveKind::Feed, Point3::new(10.0, 10.0, 10.0), Some(300.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    let path = b.finish();
    let mut all = Vec::new();
    for (op, tool) in [("Cut1", 1), ("Cut2", second_tool)] {
        let d = Dump {
            op_name: op, tool_number: tool, tool_name: "EM6", tool_kind: "flat",
            tool_diameter: 6.0, rpm: 3000.0, clearance_z: 25.0, retract_z: 25.0,
            stock_top_z: 20.0, origin: [0.0, 0.0, 5.0],
            after: if op == "Cut1" { after } else { AfterOperation::default() },
            ..Default::default()
        };
        all.extend(dump(&path, &d));
    }
    all
}

fn lines(stem: &str, options: &Value, r: &[cnc::Record]) -> Vec<Vec<String>> {
    let out = engine::run_with(&read(&format!("assets/posts/{stem}.cps")), &machine(), &cnc::serialize(r), options)
        .expect("post runs");
    assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
    out.program.lines().map(|l| words(l).into_iter().map(str::to_string).collect())
        .filter(|w: &Vec<String>| !w.is_empty()).collect()
}

fn has(line: &[String], expected: &[&str]) -> bool {
    expected.iter().all(|e| line.iter().any(|w| w == e))
}

/// The line numbers of the section preambles' safe blocks (G49 and the
/// work offset; a program header's G49 names no work offset).
fn preambles(all: &[Vec<String>]) -> Vec<usize> {
    all.iter().enumerate().filter(|(_, w)| has(w, &["G49", "G80", "G54"])).map(|(i, _)| i).collect()
}

/// The lines from the first section's spindle stop to the second preamble's G49.
fn change_gap(stem: &str, all: &[Vec<String>]) -> Vec<Vec<String>> {
    let g49 = preambles(all);
    assert_eq!(g49.len(), 2, "{stem}: one preamble G49 per section: {all:?}");
    let stop = all[..g49[1]].iter().rposition(|w| has(w, &["M5"])).expect("first section's spindle stop");
    all[stop..=g49[1]].to_vec()
}

/// The words of a Z lift: G91 G28 Z0 (Haas default), or G53 to the
/// machine's stated safe Z. A comment line (Tormach's header note of its
/// safe retract) is no lift.
fn is_lift(w: &[String]) -> bool {
    if w.first().is_some_and(|v| v.starts_with('(')) { return false; }
    has(w, &["G91", "G28", "Z0"]) || (has(w, &["G53"]) && w.iter().any(|v| v.starts_with("Z150")))
}

fn pin(stem: &str, options: &Value, second_tool: u32) {
    let all = lines(stem, options, &two_tools(second_tool, AfterOperation::None));
    let gap = change_gap(stem, &all);
    let lifts: Vec<usize> = gap.iter().enumerate().filter(|(_, w)| is_lift(w)).map(|(i, _)| i).collect();
    assert_eq!(lifts.len(), 1, "{stem} {options}: one Z lift before the second G49: {gap:?}");
    assert!(lifts[0] < gap.len() - 1, "{stem}: the lift comes before the G49: {gap:?}");
    for w in &gap {
        assert!(!w.iter().any(|v| v.starts_with('X') || v.starts_with('Y')), "{stem}: Z only: {gap:?}");
    }
    let g49 = preambles(&all)[1];
    if second_tool != 1 {
        let m6 = all.iter().position(|w| has(w, &["M6"]) && w.iter().any(|v| v.starts_with('T') && v != "T1" && v != "T01"))
            .expect("second tool change");
        assert!(m6 > g49, "{stem}: T M6 after the lift and the G49: {all:?}");
    }
    let first = preambles(&all)[0];
    assert!(!all[..first].iter().any(|w| is_lift(w)), "{stem}: no lift before the first section: {all:?}");
}

#[test]
fn haas_tormach_linuxcnc_lift_z_before_a_second_tool_g49() {
    for stem in POSTS { pin(stem, &Value::Null, 2); }
    pin("haas", &json!({ "safeRetract": "G53" }), 2);
    pin("linuxcnc", &json!({ "retractMode": "g28" }), 2);
}

#[test]
fn haas_tormach_linuxcnc_lift_z_before_the_same_tool_called_again() {
    for stem in POSTS { pin(stem, &Value::Null, 1); }
}

#[test]
fn a_setup_change_stop_is_not_followed_by_a_second_lift() {
    for stem in POSTS {
        let mut r = two_tools(2, AfterOperation::ProgramStop);
        r.insert(0, cnc::Record::Param { name: "SetupChange".into(), value: json!("Flip B") });
        let all = lines(stem, &Value::Null, &r);
        let gap = change_gap(stem, &all);
        assert_eq!(gap.iter().filter(|w| is_lift(w)).count(), 1, "{stem}: one Z lift only: {gap:?}");
        let lift = gap.iter().position(|w| is_lift(w)).expect("lift");
        let stop = gap.iter().position(|w| has(w, &["M0"])).expect("stop");
        assert!(lift < stop, "{stem}: Z up before the operator stop: {gap:?}");
    }
}
