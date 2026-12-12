//! #574: a touch probe section states its spindle stopped. After the
//! probe's tool change, and before its first move - a length-offset
//! block with an axis word is a move (#6510 review) -
//! every built-in mill post writes its dialect's spindle-stop word (M5 -
//! Mazak too since #1411) - so a control whose tool change leaves the spindle
//! turning (a manual change, a same-tool continuation) still brings the
//! probe to the part stopped. A cutting section posts no such word in
//! its preamble.
//!
//! Provenance: touch-probe practice (a probe is never rotated under
//! power); RS-274 / ISO 6983 M05 spindle stop; our own synthetic program.
//!
//! Gate map (M4.4): covers post::dump, post::engine and every mill post
//! script's preamble (assets/posts/*.cps startPreamble, lathe excluded;
//! doosan-dnm since #1035).

use camcraft_post::cl::{MoveKind, PathBuilder, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};
use std::path::Path;

/// Every built-in mill post and its spindle-stop word (the lathe post
/// probes nothing).
const MILL_POSTS: &[(&str, &str)] = &[
    ("fanuc", "M5"),
    ("haas", "M5"),
    ("tormach", "M5"),
    ("sinumerik", "M5"),
    ("heidenhain", "M5"),
    ("mazak", "M5"),
    // #1035: added after #574, and missed it.
    ("doosan-dnm", "M5"),
    // #6525: PathPilot's LinuxCNC base, the same preamble as Tormach.
    ("linuxcnc", "M5"),
];

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
}

/// A plain approach and one feed: enough for a preamble to open.
fn program() -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 50.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 50.0), None);
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    b.push(MoveKind::Feed, Point3::new(10.0, 10.0, 15.0), Some(300.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 50.0), None);
    b.finish()
}

fn post(stem: &str, rpm: f64) -> String {
    post_sections(stem, rpm, 1)
}

/// `sections` copies of the section, one after the other: the second one
/// keeps the loaded tool.
fn post_sections(stem: &str, rpm: f64, sections: usize) -> String {
    let d = Dump {
        op_name: "Probe1",
        tool_number: 99,
        tool_name: "PROBE-4",
        // A touch probe states its kind (posting.rs does): Tormach exempts
        // a 0-rpm section from the spindle refusal only for a probe (#1357).
        tool_kind: if rpm > 0.0 { "" } else { "touch probe" },
        tool_diameter: 4.0,
        rpm,
        clearance_z: 50.0,
        retract_z: 50.0,
        ..Dump::default()
    };
    let one = dump(&program(), &d);
    let stream = cnc::serialize(&(0..sections).flat_map(|_| one.clone()).collect::<Vec<_>>());
    let mch: serde_json::Value =
        serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("machine json");
    let cps = read(&format!("assets/posts/{stem}.cps"));
    engine::run(&cps, &mch, &stream).unwrap_or_else(|e| panic!("{stem}: must post: {e}")).program
}

/// A block's words, without comments, a Heidenhain `*` end or N-number.
fn words(line: &str) -> Vec<String> {
    if line.trim_start().starts_with('(') || line.trim_start().starts_with(';') {
        return Vec::new();
    }
    line.split_whitespace()
        .map(|w| w.trim_end_matches('*').to_string())
        .filter(|w| !(w.starts_with('N') && w.len() > 1 && w[1..].chars().all(|c| c.is_ascii_digit())))
        .collect()
}

/// A block that moves an axis: an X / Y / Z word with a number.
fn is_motion(ws: &[String]) -> bool {
    ws.iter().any(|w| {
        let mut c = w.chars();
        matches!(c.next(), Some('X' | 'Y' | 'Z'))
            && c.next().is_some_and(|d| d.is_ascii_digit() || matches!(d, '-' | '+' | '.'))
    })
}

/// (index of the tool-change block, index of the first motion block
/// after it) in the program's lines. The span starts at the tool change
/// itself, not at the length offset: a length-offset block that carries
/// an axis word (Fanuc's `G00 G43 H99 Z50.`, #6320) is the section's
/// first move and must follow the stop (#6510 review). A `G53` block
/// moves too: Tormach's straight-up lift after the tool change (#1596)
/// is an axis move, so it also follows the stop (#6525).
fn preamble_span(stem: &str, lines: &[Vec<String>]) -> (usize, usize) {
    let anchor = lines
        .iter()
        .position(|ws| ws.iter().any(|w| w == "T99"))
        .unwrap_or_else(|| panic!("{stem}: no tool change block"));
    let first = (anchor + 1..lines.len())
        .find(|&i| is_motion(&lines[i]))
        .unwrap_or_else(|| panic!("{stem}: no motion after the tool change"));
    (anchor, first)
}

#[test]
fn a_probe_section_stops_its_spindle_after_the_tool_change_on_every_mill_post() {
    for &(stem, stop) in MILL_POSTS {
        let out = post(stem, 0.0);
        let lines: Vec<Vec<String>> = out.lines().map(words).collect();
        let (anchor, first) = preamble_span(stem, &lines);
        let at = (anchor + 1..first).find(|&i| lines[i].iter().any(|w| w == stop));
        assert!(at.is_some(), "{stem}: no {stop} between the tool change and the first move:\n{out}");
        // Nothing starts the spindle again after the stop.
        if let Some(at) = at {
            let restart = (at + 1..first)
                .any(|i| lines[i].iter().any(|w| matches!(w.as_str(), "M3" | "M03")));
            assert!(!restart, "{stem}: the spindle restarts after {stop}:\n{out}");
        }
    }
}

#[test]
fn a_cutting_section_states_no_spindle_stop_before_its_first_move() {
    for &(stem, stop) in MILL_POSTS {
        let out = post(stem, 8000.0);
        let lines: Vec<Vec<String>> = out.lines().map(words).collect();
        let (anchor, first) = preamble_span(stem, &lines);
        let stray = (anchor + 1..first).any(|i| lines[i].iter().any(|w| w == stop));
        assert!(!stray, "{stem}: a cutting section posts {stop} before its first move:\n{out}");
    }
}

/// #6525: a probe section that keeps the loaded tool writes no `T99 M6`,
/// but PathPilot / LinuxCNC still restate `G43 H99` and lift Z with a
/// `G53` (or plain) `G0 Z` block. Its stop comes before that lift too.
#[test]
fn a_same_tool_probe_section_stops_its_spindle_before_its_first_move() {
    for stem in ["tormach", "linuxcnc"] {
        let out = post_sections(stem, 0.0, 2);
        let lines: Vec<Vec<String>> = out.lines().map(words).collect();
        // The second section opens at its safe-start block (G17 G90 G54 ..).
        let opens: Vec<usize> = (0..lines.len())
            .filter(|&i| ["G17", "G90", "G54"].iter().all(|w| lines[i].iter().any(|x| x == w)))
            .collect();
        assert!(opens.len() >= 2, "{stem}: two sections:\n{out}");
        let start = opens[opens.len() - 1];
        let change = (start..lines.len()).any(|i| lines[i].iter().any(|w| w == "T99"));
        assert!(!change, "{stem}: the second section keeps the tool:\n{out}");
        let first = (start + 1..lines.len())
            .find(|&i| is_motion(&lines[i]))
            .unwrap_or_else(|| panic!("{stem}: no motion in the second section:\n{out}"));
        let stop = (start + 1..first).any(|i| lines[i].iter().any(|w| w == "M5"));
        assert!(stop, "{stem}: the same-tool probe section moves before its M5:\n{out}");
    }
}
