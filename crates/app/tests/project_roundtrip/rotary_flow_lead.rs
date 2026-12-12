//! #6762: the Rotary Flow pass lead is additive in the file - an older
//! file (no key) reads the lead off and saves no key, so it opens
//! unchanged in an older build; a tangential lead rides the file and
//! reads back.
//!
//! Provenance: our own file format; nothing of vendor binaries.

use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::OpParams;
use camcraft_app::project;
use camcraft_app::world::new_world;

fn doc(extra: &str) -> String {
    format!(
        r#"{{
        "version": {},
        "entities": [
            {{"name": "T1", "translation": [0.0, 0.0, 0.0], "kind": "tool",
              "tool": {{ "kind": "ball_nose", "diameter": 6.0, "corner_r": 3.0,
                "flute_len": 15.0, "shank_d": 6.0, "shank_len": 40.0,
                "holder_d": 44.0, "holder_len": 35.0,
                "material_group": "general", "rpm": 9000.0, "feed": 1500.0}}}},
            {{"name": "RF1", "translation": [0.0, 0.0, 0.0], "kind": "operation",
             "operation": {{"tool": "T1", "src": "stock", "params": {{"rotary_flow": {{
                 "tolerance": 0.05,
                 "clearance_z": {{"reference": "fixed", "offset": 25.0}},
                 "feed": 500.0, "plunge_feed": 120.0, "climb": true,
                 "lead_deg": 0.0, "lag_deg": 0.0, "max_tilt_deg": 60.0{extra}}}}}}}}}
        ]
    }}"#,
        project::PROJECT_VERSION
    )
}

fn lead_of(text: &str) -> RotaryLead {
    let world = new_world();
    project::open(&world, text).expect("the flow grammar must read");
    let e = model::find_by_name(&world, "RF1").expect("op");
    let o = model::operation_of(&world, &e).expect("operation");
    let OpParams::RotaryFlow { pass_lead, .. } = &o.params else {
        panic!("rotary_flow params expected, got {:?}", o.params);
    };
    *pass_lead
}

fn resave(text: &str) -> String {
    let world = new_world();
    project::open(&world, text).expect("open");
    project::save_text(&world).expect("save")
}

#[test]
fn the_pass_lead_rides_the_file_only_when_on() {
    let old = doc("");
    assert_eq!(lead_of(&old), RotaryLead::None, "an older file reads the lead off");
    let saved = resave(&old);
    assert!(!saved.contains("\"pass_lead\""), "off writes no key: {saved}");
    let set = doc(",\n                 \"pass_lead\": {\"tangential\": {\"radius\": 1.5}}");
    assert_eq!(lead_of(&set), RotaryLead::Tangential { radius: 1.5 });
    let saved = resave(&set);
    assert!(saved.contains("\"pass_lead\""), "{saved}");
    assert_eq!(lead_of(&saved), RotaryLead::Tangential { radius: 1.5 });
    assert_eq!(resave(&saved), saved, "the round trip is byte-identical");
}

#[test]
fn a_file_lead_radius_not_above_zero_is_refused_by_name_on_open() {
    let bad = doc(",\n                 \"pass_lead\": {\"tangential\": {\"radius\": 0.0}}");
    let why = project::open(&new_world(), &bad).expect_err("a 0 radius must not open");
    assert!(why.to_string().contains("tangential lead radius"), "{why}");
}
