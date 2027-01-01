//! #10179: the answer of the nose is kept until anything that it reads is another one (`app::operation::nose_in_stock_memo`). Each test
//! here makes one edit that changes the answer and only one part of the key: the folders, a tool, a path on record, a setup.
//!
//! Provenance: our own shapes.

use super::each_copy::folder_of;
use super::folders::{folder, plate};
use super::*;

/// How deep `C2` is held, as the finding says it; `None` with no finding.
fn deep(job: &mut Job) -> Option<String> {
    let (found, line) = job.verify();
    assert!(found.len() < 2 && found.iter().all(|f| f.0.contains("C2")), "{found:?} {line}");
    found.first().map(|f| f.1.split("goes ").nth(1).and_then(|t| t.split(" mm").next()).expect("a depth").to_owned())
}

/// Copy 2 of `C1` makes the room at 30 mm, and not at 10 mm. No path is made again.
#[test]
fn an_edit_of_a_folder_is_read() {
    let mut job = plate("kept_folder");
    job.slot("LONG", "C1", -10.0, 80.0, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    folder(&mut job, &["C1"], 30.0, "by_tool");
    job.assert_right();
    let key = folder_of(&mut job, "C1");
    for (spacing, held) in [(10.0, Some("22.0")), (30.0, None)] {
        let pattern = json!({ "type": "linear", "dir": [1, 0], "count": 2, "spacing": spacing });
        job.c.ok("edit_pattern_folder", json!({ "name": key, "pattern": pattern }));
        assert_eq!(deep(&mut job).as_deref(), held, "{spacing}");
    }
}

/// The path of `C1` on record cuts a wider channel with a wider tool.
#[test]
fn an_edit_of_a_tool_ahead_is_read() {
    let mut job = channel("kept_tool", Nose::Whole, 60.0, 0.0);
    assert_eq!(deep(&mut job).as_deref(), Some("22.0"));
    job.c.ok("edit_tool", json!({ "name": "LONG", "patch": { "diameter": 52.0, "shank_d": 52.0, "holder_d": 60.0 } }));
    assert_eq!(deep(&mut job), None);
}

/// The path on record counts, and not the numbers of the operation: an edit changes nothing until the path is made again.
#[test]
fn a_path_that_is_made_again_is_read() {
    let mut job = channel("kept_path", Nose::Whole, 60.0, 0.0);
    job.c.ok("edit_operation", json!({ "name": "C2", "params": { "bottom_z": { "reference": "fixed", "offset": 9.0 } } }));
    assert_eq!(deep(&mut job).as_deref(), Some("22.0"));
    job.c.ok("generate", json!({ "name": "C2" }));
    assert_eq!(deep(&mut job).as_deref(), Some("21.0"));
    job.c.ok("edit_operation", json!({ "name": "C1", "params": { "width": 92.0 } }));
    assert_eq!(deep(&mut job).as_deref(), Some("21.0"));
    job.c.ok("generate", json!({ "name": "C1" }));
    assert_eq!(deep(&mut job), None);
}

/// `C2` takes over the stock of the setup before. That one is turned half round, and the channel is then at the other side.
#[test]
fn a_turn_of_the_setup_before_is_read() {
    let mut job = plate("kept_setup");
    let stl = job.dir.join("part.stl");
    std::fs::write(&stl, solid()).expect("write stl");
    job.c.ok("import_model", json!({ "path": stl.display().to_string() }));
    job.c.ok("add_setup", json!({ "name": "S1" }));
    job.slot("LONG", "C1", 10.0, 92.0, [100.0, 10.0]);
    job.c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
    job.c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": "from_previous" }));
    job.slot("T10", "C2", 10.0, 11.0, [10.0, 8.0]);
    assert_eq!(deep(&mut job), None);
    job.c.ok("turn_part", json!({ "setup": "S1", "deg": [0.0, 0.0, 180.0] }));
    assert_eq!(deep(&mut job).as_deref(), Some("22.0"));
}

/// A small solid at the floor of the block, under each cut.
fn solid() -> String {
    let p = [[-5.0, -5.0, 0.0], [5.0, -5.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, 2.0]];
    let facet = |f: &[usize; 3]| {
        let corners: String = f.iter().map(|i| format!("vertex {} {} {}\n", p[*i][0], p[*i][1], p[*i][2])).collect();
        format!("facet normal 0 0 0\nouter loop\n{corners}endloop\nendfacet\n")
    };
    format!("solid part\n{}endsolid part\n", [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]].iter().map(facet).collect::<String>())
}
