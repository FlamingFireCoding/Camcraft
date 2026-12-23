//! Centroid CNC12 Mill smoothing words (#8273 part 4): an operation whose
//! stream asks for smoothing (`PARAM Smoothing`) runs between `G64 ON`
//! and `G64 OFF`; an operation that asks for none gets neither word, and
//! no `G64 ON P..` preset is ever written (a preset changes the control's
//! parameters P220 to P231 after the job).
//!
//! Gate map (#8273): covers assets/posts/centroid-mill.cps.
//! Provenance: the CNC12 Mill Operator's Manual v4.20, section 12.23, as
//! quoted on #8273 (`G64 ON` / `G64 OFF` switch smoothing for the job;
//! `G64 ON P1`..`P99` loads a preset); our own stream. No vendor CAM
//! material consulted.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("mill cps")
}
fn vmc_mch() -> Value {
    let text = std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("vmc mch");
    serde_json::from_str(&text).expect("vmc json")
}
fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}
fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

/// One operation of a few moves; `smooth` adds the stream's smoothing ask.
fn op(name: &str, smooth: bool) -> Vec<Record> {
    let mut r = vec![p("OperationName", json!(name)), p("SpindleSpeed", json!(6000.0))];
    if smooth {
        r.push(p("Smoothing", json!(0.05)));
        r.push(p("SmoothingMode", json!("rough")));
    }
    r.extend([
        Record::Tool { number: 1, name: "EM6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, -1.0, Some(300.0)),
        mv(MoveKind::Feed, 10.0, 0.0, -1.0, Some(1200.0)),
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        Record::Section { begin: false },
    ]);
    r
}

fn post(recs: &[Record]) -> String {
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(recs)).expect("centroid mill posts");
    assert!(out.warnings.is_empty(), "warnings: {:?}", out.warnings);
    out.program
}

fn code(line: &str) -> String {
    line.split(';').next().unwrap_or("").split_whitespace().filter(|w| !w.starts_with('N')).collect::<Vec<_>>().join(" ")
}

/// The index of each program line whose code (comment and N word cut) is `word`.
fn lines_with(program: &str, word: &str) -> Vec<usize> {
    program.lines().enumerate().filter(|(_, l)| code(l) == word).map(|(i, _)| i).collect()
}

fn first_feed_after(program: &str, from: usize) -> Option<usize> {
    program.lines().enumerate().skip(from).find(|(_, l)| code(l).starts_with("G01")).map(|(i, _)| i)
}

#[test]
fn a_smoothed_operation_runs_between_g64_on_and_g64_off() {
    let mut recs = op("Rough", true);
    recs.extend(op("Plain", false));
    let program = post(&recs);
    let on = lines_with(&program, "G64 ON");
    let off = lines_with(&program, "G64 OFF");
    assert_eq!(on.len(), 1, "one G64 ON for the one smoothed operation:\n{program}");
    assert_eq!(off.len(), 1, "one G64 OFF after it:\n{program}");
    let cut = first_feed_after(&program, 0).expect("a feed move");
    assert!(on[0] < cut, "G64 ON stands before the operation's first feed move:\n{program}");
    let plain = program.lines().position(|l| l.contains("Plain")).expect("the second operation's comment");
    assert!(cut < off[0] && off[0] < plain, "G64 OFF closes the smoothed operation before the next one:\n{program}");
}

#[test]
fn an_operation_without_the_ask_gets_no_smoothing_word_and_no_preset_is_written() {
    let plain = post(&op("Plain", false));
    assert!(!plain.contains("G64"), "no smoothing word without the ask:\n{plain}");
    let smoothed = post(&op("Rough", true));
    assert!(
        smoothed.lines().map(code).all(|c| !c.starts_with("G64 ON P")),
        "no preset that changes the control after the job:\n{smoothed}"
    );
}
