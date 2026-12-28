//! #9464, #9469: what the PathPilot reader makes of a tap row and of a spot
//! drill row, and what it says of a number that the table does not state.
//! Provenance: our own tests over made-up descriptions.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableEntry, ToolTableExportRow, ToolTableFormat, export_controller_table, parse_controller_table,
};
use camcraft_tools::tools::{Tool, ToolKind};

fn row(desc: &str) -> ToolTableEntry {
    let csv = format!(
        "Mill Tool Table,x - v1,This must be the first row - do not edit\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\n\
4,\"{desc}\",0,12,0,0,0\n"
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
