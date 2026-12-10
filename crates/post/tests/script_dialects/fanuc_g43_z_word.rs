//! #6320: the Fanuc mill post turns the tool length offset on in a block
//! that carries its Z word - `G00 G43 H<n> Z<clearance>` - and never as a
//! bare `G43 H<n>`. G43 adds the H value to the end point of its own
//! block; with no axis word there, a control with parameter 5006 bit 6
//! (TOS) = 0 moves Z by the offset itself, a move the program never
//! states (B-64604EN-2, 6.1 and 6.2). With the Z word in the block both
//! settings go straight to the compensated clearance height. A stream
//! that states no plane is refused at its first traverse (#1633).
//! Provenance: our own tests over our own post and stream format.
//!
//! Gate map (M4.4): covers assets/posts/fanuc.cps.

use camcraft_post::post::engine;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn post(stream: &str) -> engine::PostOutput {
    engine::run(&read("assets/posts/fanuc.cps"), &Value::Null, stream).unwrap_or_else(|e| panic!("fanuc: {e}"))
}

/// A G43 block (not G43.4, which is the TCPM arm) with no Z word.
fn bare_g43(line: &str) -> bool {
    let w: Vec<&str> = line.split_whitespace().collect();
    w.contains(&"G43") && !w.iter().any(|w| w.starts_with('Z'))
}

/// Two tools, each section's first move a rapid down to 2 mm at X20 Y10.
fn two_tools(planes: &str) -> String {
    format!(
        "PARAM SpindleSpeed 6000
{planes}TOOL 1 6MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
PARAM SpindleSpeed 6000
{planes}TOOL 2 3MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
"
    )
}

/// The block after each `T.. M6`, and the first two motion blocks after it.
fn after_changes(program: &str) -> Vec<(String, Vec<String>)> {
    let ls: Vec<&str> = program.lines().collect();
    ls.iter()
        .enumerate()
        .filter(|(_, l)| l.split_whitespace().any(|w| w == "M6"))
        .map(|(i, _)| {
            let next = ls.get(i + 1).map_or(String::new(), |l| l.to_string());
            let motions = ls[i + 2..]
                .iter()
                .filter(|l| l.split_whitespace().any(|w| matches!(w, "G00" | "G01" | "G02" | "G03")))
                .take(2)
                .map(|l| l.to_string())
                .collect();
            (next, motions)
        })
        .collect()
}

#[test]
fn the_length_offset_comes_on_with_the_clearance_z_in_one_rapid_block() {
    let out = post(&two_tools("PARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let changes = after_changes(&out.program);
    assert_eq!(changes.len(), 2, "{}", out.program);
    for (i, (g43, motions)) in changes.iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z25.4", i + 1), "{}", out.program);
        // The height is stated once: the next motion is the X/Y traverse.
        assert_eq!(motions, &["G00 X20. Y10.", "G00 X20. Y10. Z2."], "{}", out.program);
    }
}

#[test]
fn the_retract_plane_serves_the_g43_block_when_no_clearance_is_stated() {
    let out = post(&two_tools("PARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    for (i, (g43, motions)) in after_changes(&out.program).iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z12.7", i + 1), "{}", out.program);
        assert_eq!(motions.first().map(String::as_str), Some("G00 X20. Y10."), "{}", out.program);
    }
}

#[test]
fn a_first_rapid_above_the_clearance_still_rises_to_its_own_height() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 50800
Feed 10000 0 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let (g43, motions) = &after_changes(&out.program)[0];
    assert_eq!(g43, "G00 G43 H02 Z25.4", "{}", out.program);
    assert_eq!(motions, &["G00 Z50.8", "G00 X0. Y0. Z50.8"], "{}", out.program);
}

/// No plane: no height to put in the block, and the first X/Y traverse
/// is refused by name (#1633), so the program is not written.
#[test]
fn with_no_stated_plane_the_program_is_refused_by_name() {
    let out = post(&two_tools(""));
    assert!(
        out.warnings.iter().any(|w| w.contains("first X/Y traverse") && w.contains("no clearance height stated")),
        "{:?}\n{}",
        out.warnings,
        out.program
    );
}

/// Every committed Fanuc mill golden: no G43 block without its Z word.
#[test]
fn no_fanuc_mill_golden_has_a_g43_block_without_a_z_word() {
    let mut files: Vec<PathBuf> = Vec::new();
    let dir = repo("crates/post/tests/recorded/golden/fanuc");
    for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let p = e.unwrap_or_else(|e| panic!("{e}")).path();
        if p.extension().is_some_and(|x| x == "nc") {
            files.push(p);
        }
    }
    for kind in ["bore", "explain", "ream"] {
        files.push(repo(&format!("crates/post/tests/golden/{kind}/fanuc.nc")));
    }
    assert!(files.len() > 3, "the Fanuc goldens are found");
    let mut seen = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (n, line) in text.lines().enumerate() {
            if line.split_whitespace().any(|w| w == "G43") {
                seen += 1;
            }
            assert!(!bare_g43(line), "{}:{}: `{line}` has no Z word", f.display(), n + 1);
        }
    }
    assert!(seen > 0, "the goldens hold G43 blocks");
}

/// A section that moves nothing leaves its G43 height unused. The G43
/// height belongs to its section: a next section with no tool record (a
/// hand-written stream; the generator writes TOOL for every section)
/// starts after the retract, so its first traverse states the clearance.
#[test]
fn a_section_after_an_empty_one_states_its_height_again() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 1 6MM END MILL
SECTION
ENDSECTION
PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let first_xy = ls.iter().position(|l| l.starts_with("G00 X")).unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls[first_xy - 1], "G00 Z25.4", "{}", out.program);
}
