//! #4720: the feed-start height of a plunge - its default (no key), the
//! MCP set through `edit_operation` (the undoable `EditOperationParams`),
//! undo, the door refusal of a negative offset, and the save / reopen
//! round trip.
//! Provenance: our own operation parameter and its MCP patch contract.
//!
//! Gate map: covers app::mcp (edit_operation), app::project::approach
//! (FeedStartDto), app::commands::operation (EditOperationParams).

use crate::{Client, tmp_dir};
use serde_json::{Value, json};

fn pocket_client() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "2D Pocket", "tool": "EM-0600-4FL", "name": "P1" }));
    c
}

fn feed_start(c: &mut Client) -> Value {
    let job = c.ok("get_job", json!({}));
    job["operations"][0]["params"]["pocket"]["links"]["approach"]["feed_start"].clone()
}

fn set(v: Value) -> Value {
    json!({ "name": "P1", "params": { "links": { "approach": { "feed_start": v } } } })
}

#[test]
fn feed_start_default_is_auto_and_writes_no_key() {
    assert_eq!(camcraft_app::links::Approach::DEFAULT.feed_start, camcraft_app::links::FeedStart::Auto);
    let mut c = pocket_client();
    assert_eq!(feed_start(&mut c), Value::Null, "the default writes no key");
}

#[test]
fn mcp_sets_feed_start_undoes_and_refuses_a_negative_offset() {
    let mut c = pocket_client();
    c.ok("edit_operation", set(json!({ "mode": "above_material", "value": 0.0 })));
    assert_eq!(feed_start(&mut c), json!({ "mode": "above_material", "value": 0.0 }));
    c.ok("edit_operation", set(json!({ "mode": "absolute_z", "value": 1.5 })));
    assert_eq!(feed_start(&mut c), json!({ "mode": "absolute_z", "value": 1.5 }));
    let before = c.ok("get_job", json!({}));
    let msg = c.refused("edit_operation", set(json!({ "mode": "above_material", "value": -1.0 })));
    assert!(msg.contains("feed-start"), "{msg}");
    assert_eq!(c.ok("get_job", json!({})), before, "a refused patch changes nothing");
    c.ok("undo", json!({}));
    assert_eq!(feed_start(&mut c), json!({ "mode": "above_material", "value": 0.0 }), "undo restores the previous value");
    c.ok("undo", json!({}));
    assert_eq!(feed_start(&mut c), Value::Null, "undo restores Auto");
}

#[test]
fn feed_start_round_trips_through_save_and_reopen() {
    let dir = tmp_dir("feed-start");
    let mut c = pocket_client();
    c.ok("edit_operation", set(json!({ "mode": "absolute_z", "value": 0.5 })));
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    let text = std::fs::read_to_string(&path).expect("saved");
    assert!(text.contains("\"feed_start\""), "{text}");
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": path.display().to_string() }));
    assert_eq!(feed_start(&mut d), json!({ "mode": "absolute_z", "value": 0.5 }), "the value loads back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn feed_start_does_not_change_adaptive_or_offset_generation() {
    for kind in ["2D Adaptive", "2D Offset"] {
        let mut c = Client::new();
        c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 10.0 } }));
        c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
        c.ok("add_operation", json!({
            "kind": kind, "tool": "EM-0600-4FL", "name": "P1",
            "params": { "entry": "plunge", "top_z": 10.0, "bottom_z": 6.0 }
        }));
        let auto = c.ok("generate", json!({ "name": "P1" }));
        assert_eq!(auto["generated"][0]["status"], json!("ok"), "{kind}: {auto}");
        c.ok("edit_operation", set(json!({ "mode": "absolute_z", "value": -100.0 })));
        let stated = c.ok("generate", json!({ "name": "P1" }));
        assert_eq!(stated["generated"][0]["status"], json!("ok"), "{kind}: {stated}");
    }
}
