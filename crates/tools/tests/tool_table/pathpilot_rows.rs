//! #9464, #9469: what the PathPilot reader makes of a tap row and of a spot
//! drill row, and what it says of a number that the table does not state.
//! Provenance: our own tests over made-up descriptions.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableEntry, ToolTableExportRow, ToolTableFormat, export_controller_table, parse_controller_table,
};
use camcraft_tools::tools::{Tool, ToolKind};

fn row(desc: &str) -> ToolTableEntry {
    row_of(desc, 12.0)
}

fn row_of(desc: &str, diameter: f64) -> ToolTableEntry {
    let csv = format!(
        "Mill Tool Table,x - v1,This must be the first row - do not edit\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\n\
4,\"{desc}\",0,{diameter},0,0,0\n"
    );
    let mut rows = parse_controller_table(ToolTableFormat::PathPilot, &csv, Unit::Millimeters)
        .unwrap_or_else(|e| panic!("'{desc}': {e}"));
    assert_eq!(rows.len(), 1);
    rows.remove(0)
}

fn export(name: &str, tool: &Tool) -> Result<String, String> {
    export_controller_table(
        ToolTableFormat::PathPilot,
        &[ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored }],
        Unit::Millimeters,
    )
}

#[test]
fn a_tap_row_says_that_its_pitch_is_not_set_and_goes_back_out() {
    let tap = row("M12 tap");
    assert_eq!((tap.tool.kind, tap.tool.pitch), (ToolKind::Tap, 0.0));
    assert!(tap.notes.len() == 1 && tap.notes[0].contains("pitch"), "{:?}", tap.notes);
    assert!(export("M12 tap", &tap.tool).is_ok(), "the table states no pitch, and the tool has none");
    assert!(export("M12 tap", &Tool { pitch: 1.75, ..tap.tool }).is_err(), "a stated pitch does not fit the table");
    for desc in ["12 mm endmill", "12 mm drill", "thread mill M16"] {
        assert_eq!(row(desc).notes, Vec::<String>::new(), "{desc}");
    }
}

#[test]
fn the_words_for_a_spot_drill_give_the_kind_and_the_angle_that_they_state() {
    for (desc, angle) in [
        ("12 mm spotting drill 90 deg", 90.0),
        ("12mm Spot Drill 120°", 120.0),
        ("SPOTDRILL 12x90deg carbide", 90.0),
        ("spot-drill 82-degree", 82.0),
        ("NC spot 142 degrees 2FL", 142.0),
        ("NC Spotting Drill, 90.0 DEG.", 90.0),
        ("spot drill 90 deg, 90° point", 90.0),
        ("spot drill 90 deg 30 deg helix", 90.0),
        ("spot drill / chamfer 90 deg", 90.0),
        ("90 deg spot drill for M6 tap", 90.0),
    ] {
        let e = row(desc);
        assert_eq!((e.tool.kind, e.tool.tip_angle), (ToolKind::SpotDrill, angle), "{desc}");
        assert_eq!(e.notes, Vec::<String>::new(), "{desc}: the angle is stated");
        assert_eq!(e.tool.why_not_sane(), None, "{desc}");
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
}

#[test]
fn an_angle_that_the_words_do_not_state_is_a_named_guess() {
    for desc in [
        "12 mm Spot Drill",
        "spot drill 90",
        "spot drill 30 deg helix",
        "spot drill 30 deg",
        "spot drill 45 deg per side",
        "spot drill 60 deg per side",
        "spot drill 90/120 deg",
        "spot drill 90-120 deg",
        "spot drill 90 deg or 120 deg",
        "spot drill 180 deg",
        "spot drill 0 deg",
        "spot drill 1e9 deg",
        "spot drill deg",
        "spot drill 90 degreased",
    ] {
        let e = row(desc);
        assert_eq!((e.tool.kind, e.tool.tip_angle), (ToolKind::SpotDrill, 120.0), "{desc}");
        assert!(e.notes.len() == 1 && e.notes[0].contains("120") && e.notes[0].contains("guess"), "{desc}: {:?}", e.notes);
    }
    // A tool of a stated angle that the name does not give back is not lost in an export.
    let spot = Tool { tip_angle: 90.0, ..row("12 mm Spot Drill").tool };
    assert!(export("12 mm Spot Drill", &spot).unwrap_err().contains("cannot preserve the cutter geometry"));
}

#[test]
fn words_that_only_look_like_a_spot_drill_keep_their_kind() {
    for (desc, kind) in [
        ("5 mm drill", ToolKind::Drill),
        ("spotface drill", ToolKind::Drill),
        ("spot face 12", ToolKind::EndMill),
        ("spotfacer", ToolKind::EndMill),
        ("spot weld drill", ToolKind::Drill),
        ("NC spot weld cutter", ToolKind::EndMill),
        ("drill for spot welds", ToolKind::Drill),
        ("drill for spot drilled holes", ToolKind::Drill),
        ("drill after spot drill", ToolKind::Drill),
        ("5 mm drill, no spot drill", ToolKind::Drill),
        ("drill without spot drill", ToolKind::Drill),
        ("5 mm drill 135 deg", ToolKind::Drill),
        ("center drill", ToolKind::Drill),
        ("spotless finisher", ToolKind::EndMill),
    ] {
        let e = row(desc);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert_eq!(e.tool.tip_angle, if kind == ToolKind::Drill { 118.0 } else { 0.0 }, "{desc}");
        assert_eq!(e.notes, Vec::<String>::new(), "{desc}");
    }
}

/// Each name with the diameter of its row in mm. A drill read as a tap cuts
/// nothing, and a tap read as a drill breaks in the hole.
#[test]
fn a_tap_drill_is_a_drill_and_a_tap_is_a_tap() {
    use ToolKind::{Drill, EndMill, SpotDrill, Tap, Taper};
    for (desc, diameter, kind) in [
        ("3.3 tap drill", 3.3, Drill),
        ("tap drill M4", 3.3, Drill),
        ("M4 tap drill", 3.3, Drill),
        ("M24x1 tap drill", 23.0, Drill),
        ("M4 form tap drill", 3.7, Drill),
        ("tap-drill 3.3", 3.3, Drill),
        ("tap size drill 5.0", 5.0, Drill),
        ("tap pilot drill", 5.0, Drill),
        ("drill for M4 tap", 3.3, Drill),
        ("pilot drill for tap", 3.3, Drill),
        ("#7 drill for 1/4-20 tap", 5.105, Drill),
        ("5.1 drill (1/4-20 tap)", 5.105, Drill),
        ("3.3 drill M4 tap", 3.3, Drill),
        ("tapping drill", 3.3, Drill),
        ("tapping drill M4", 3.3, Drill),
        ("tapered drill", 3.3, Drill),
        ("M4 tap", 4.0, Tap),
        ("tap 10-24", 4.826, Tap),
        ("1/4-20 tap", 6.35, Tap),
        ("tap M4, drill 3.3", 4.0, Tap),
        ("M4 tap (drill 3.3)", 4.0, Tap),
        ("M4 tap for drill press", 4.0, Tap),
        // As wide as its thread, or a tool that drills and taps.
        ("M4 tap drill 3.3", 4.0, Tap),
        ("drill tap M4", 4.0, Tap),
        ("drill/tap 1/4-20", 6.35, Tap),
        ("tap, drill 5.0", 6.0, Tap),
        ("combination drill tap M4", 3.3, Tap),
        ("tap/drill combo", 4.0, Tap),
        ("drill tap", 4.0, Tap),
        ("taper", 6.0, EndMill),
        ("tapered end mill", 6.0, EndMill),
        ("tapered engraver", 6.0, Taper),
        ("spot drill for M6 tap", 6.0, SpotDrill),
    ] {
        let e = row_of(desc, diameter);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert_eq!(!e.notes.is_empty(), matches!(kind, Tap | SpotDrill), "{desc}: {:?}", e.notes);
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
}

/// #9469: what `main` made of a name with "spot drill" still exports, as the
/// same file; other numbers are refused as before.
#[test]
fn a_tool_of_the_kind_that_an_older_import_gave_still_exports() {
    let drill = row("12 mm drill").tool;
    let taper = row("90 deg chamfer mill").tool;
    for (name, tool) in [("12 mm Spot Drill", &drill), ("spot drill 90 deg", &drill), ("spot drill / chamfer", &taper)] {
        let text = export(name, tool).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.ends_with(&format!("\r\n4,{name},0.0000000,12.0000000,0.0000000,0.0000000,0.0\r\n")), "{text}");
    }
    assert!(export("12 mm Spot Drill", &Tool { tip_angle: 135.0, ..drill.clone() }).is_err());
    assert!(export("12 mm endmill", &drill).is_err(), "another kind than the name");
}
