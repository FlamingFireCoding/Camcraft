//! Issue #9241: a 2D Pocket with Offset rings at stock to leave 0 round a
//! meshed boss was generated, then `verify` held the program for "cuts
//! past the finish surface" on one ring arc of each level and the post
//! was refused. The arc stood 0.0091 mm past the wall, inside the
//! 0.010 mm allowance; the verifier sweeps an arc as chords that it
//! widens by their sagitta (0.002 mm), and that reading put the arc over.
//! The rings post such an arc as the lines of its own vertices now, so
//! the job verifies clean and posts. The part is the issue's own: a
//! 33-sided boss 3.1 mm high, through the same MCP doors as the issue's
//! steps (import, setup, fit stock, WCS, tool, operation, generate,
//! verify, post). The issue posts with LinuxCNC on the default machine;
//! the test mounts the shipped Grbl machine and its post, which a test
//! binary can find.
//!
//! Gate map (#9241): covers app::operation (generate's Pocket arm,
//! verify), app::mcp (job), motion::machining2d (arc_side, arc_wall_bow,
//! pocket_emit ring arc fit), sim::verify (solid).
//! Provenance: our own fixture from the issue #9241 reproduction; no
//! vendor material consulted.

mod common;
mod pocket_support;

use common::solid_part::walls;
use pocket_support::write_stl;
use serde_json::{json, Value};

use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::mcp::Server;

/// The outline of the issue's boss, counter-clockwise.
const BOSS: [(f64, f64); 33] = [
    (6.956609, 0.0), (6.46666, 1.246347), (5.666538, 2.26854), (4.860051, 3.123365),
    (4.187746, 3.993007), (3.553521, 4.990222), (2.745452, 6.011702), (1.642742, 6.771477),
    (0.333296, 6.996749), (-0.953365, 6.630801), (-2.034268, 5.87763), (-2.915833, 5.050371),
    (-3.764967, 4.345004), (-4.730493, 3.720101), (-5.768069, 2.973646), (-6.623465, 1.944825),
    (-6.99852, 0.668278), (-6.770152, -0.646471), (-6.084742, -1.786642), (-5.249614, -2.706364),
    (-4.508167, -3.545262), (-3.878846, -4.476427), (-3.183108, -5.513305), (-2.230458, -6.444485),
    (-1.000857, -6.961112), (0.327738, -6.880067), (1.524205, -6.282857), (2.491649, -5.455951),
    (3.332197, -4.679417), (4.230209, -4.033496), (5.252481, -3.375565), (6.23892, -2.497687),
    (6.88491, -1.326958),
];

/// The boss as a closed solid, Z 0 to 3.1: its walls and two faces fanned
/// from the origin (the outline is star-shaped about it).
fn boss() -> Mesh {
    let mut f: Vec<Triangle> = Vec::new();
    walls(&BOSS, 0.0, 3.1, true, &mut f);
    for k in 0..BOSS.len() {
        let (a, b) = (BOSS[k], BOSS[(k + 1) % BOSS.len()]);
        let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
        f.push(Triangle::new(p((0.0, 0.0), 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p((0.0, 0.0), 3.1), p(a, 3.1), p(b, 3.1)));
    }
    Mesh::from_facets(f)
}

/// One tools/call: (isError, body).
fn call(s: &mut Server, id: &mut i64, name: &str, args: Value) -> (bool, Value) {
    *id += 1;
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": *id, "method": "tools/call",
            "params": { "name": name, "arguments": args } }))
        .expect("request gets response");
    let res = &reply["result"];
    let is_err = res["isError"] == json!(true);
    (is_err, if is_err { res["content"][0]["text"].clone() } else { res["structuredContent"].clone() })
}

/// The issue's job at `leave`: (the findings that name the finish surface,
/// whether the post wrote its file, the arcs in the posted program, the
/// notes of the generation).
fn job(leave: f64) -> (Vec<String>, bool, usize, String) {
    let params = json!({ "strategy": "offset_rings", "stepdown": 1.44, "stock_to_leave": leave,
                         "entry": "plunge", "plunge_feed": 300.0, "optimal_load": 0.25 });
    job_of("pocket", &params)
}

/// The same job with an operation of `kind` and `params`.
fn job_of(kind: &str, params: &Value) -> (Vec<String>, bool, usize, String) {
    let tag = {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (kind, params.to_string()).hash(&mut h);
        h.finish()
    };
    let dir = std::env::temp_dir().join(format!("camcraft-9241-{}-{tag:x}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("part.stl");
    write_stl(&boss(), &stl);
    let mut s = Server::new();
    let mut id = 0;
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    let mch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grbl-3axis.mch");
    let steps: [(&str, Value); 8] = [
        ("load_machine", json!({ "path": mch.display().to_string() })),
        ("import_model", json!({ "name": "part", "path": stl.display().to_string() })),
        ("add_setup", json!({ "name": "Top" })),
        ("fit_stock", json!({ "sides": [2.0, 2.0, 2.0, 2.0, 0.0, 1.0] })),
        ("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } })),
        (
            "add_tool",
            json!({ "name": "t", "definition": {
                "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "flutes": 2,
                "flute_len": 22.0, "shank_d": 3.0, "shank_len": 40.0, "rpm": 12000.0,
                "feed": 1000.0, "material_group": "wood", "tool_material": "carbide",
                "holder_d": 20.0, "holder_len": 25.0
            } }),
        ),
        (
            "add_operation",
            json!({ "kind": kind, "tool": "t", "source": "part", "name": "R", "params": params }),
        ),
        ("generate", json!({ "name": "R" })),
    ];
    let mut notes = String::new();
    for (name, args) in steps {
        let (err, body) = call(&mut s, &mut id, name, args);
        assert!(!err, "{name} must succeed: {body}");
        if name == "generate" {
            notes = body["generated"][0]["notes"].to_string();
        }
    }
    let (err, ver) = call(&mut s, &mut id, "verify", json!({}));
    assert!(!err, "verify: {ver}");
    let past: Vec<String> = ver["findings"]
        .as_array()
        .expect("verify lists its findings")
        .iter()
        .filter_map(|x| x["message"].as_str())
        .filter(|m| m.contains("finish surface"))
        .map(str::to_owned)
        .collect();
    let out = dir.join("out.nc");
    let (err, body) = call(&mut s, &mut id, "post", json!({ "output": out.display().to_string(), "post": "Grbl 1.1" }));
    let posted = !err && out.exists();
    if !posted {
        eprintln!("post of {kind} {params}: {body}");
    }
    let arcs = if posted {
        let nc = std::fs::read_to_string(&out).expect("read the NC file");
        nc.lines().filter(|l| l.contains("G2 ") || l.contains("G3 ")).count()
    } else {
        0
    };
    let _ = std::fs::remove_dir_all(&dir);
    (past, posted, arcs, notes)
}

#[test]
fn offset_rings_round_a_meshed_boss_post_at_stock_to_leave_zero() {
    let (past, posted, arcs, notes) = job(0.0);
    assert!(past.is_empty(), "no ring arc reads as a cut past the finish surface: {past:?}");
    assert!(posted, "the program is posted");
    // The rings still post arcs. Of the 14 that the fit makes for a level,
    // 2 are not proved and go back to lines: the arc that `verify` held
    // (0.0091 mm past the wall) and one 0.0073 mm past it, which is over
    // the budget of 0.007 mm. The 4 levels post the other 12 each, and one
    // piece of the second arc that stays an arc beside a join chord (#9276).
    assert_eq!(arcs, 52, "the rings keep their proved arcs");
    // The held arcs are named, in the words the arc note already has.
    assert!(notes.contains("of 14 fitted arcs, 2 could not be proved inside the cutter-centre area"), "{notes}");
}

#[test]
fn a_stock_to_leave_that_holds_the_bow_keeps_every_arc() {
    let (past, posted, arcs, notes) = job(0.3);
    assert!(past.is_empty() && posted, "the job with stock to leave posts as before: {past:?}");
    assert_eq!(arcs, LEAVE_ARCS, "no arc of this job is held");
    assert!(!notes.contains("could not be proved"), "{notes}");
}

// The other kinds that fit their rings this way were held on the same
// part by the same arc: a 2D Offset, a pocket with blended turns, and
// the Waterline rings.
#[test]
fn the_other_ring_kinds_round_the_boss_post_too() {
    let base = json!({ "stepdown": 1.44, "stock_to_leave": 0.0, "entry": "plunge", "plunge_feed": 300.0 });
    let with = |extra: Value| {
        let mut p = base.clone();
        for (k, v) in extra.as_object().expect("an object") {
            p[k.as_str()] = v.clone();
        }
        p
    };
    for (kind, params) in [
        ("offset2_d", with(json!({ "stepover": 0.75 }))),
        ("pocket", with(json!({ "strategy": "offset_rings", "optimal_load": 0.25, "blend_turns": true }))),
        ("pocket", with(json!({ "strategy": "waterline", "stepover": 0.75 }))),
    ] {
        let (past, posted, _, notes) = job_of(kind, &params);
        assert!(past.is_empty() && posted, "{kind} {params}: {past:?}");
        assert!(notes.contains("2 could not be proved inside the cutter-centre area"), "{kind} {params}: {notes}");
    }
}

/// The arcs of the job at stock to leave 0.3, as main posts it.
const LEAVE_ARCS: usize = 36;
