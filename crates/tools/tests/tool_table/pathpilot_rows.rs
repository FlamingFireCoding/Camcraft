//! #9464, #9469: what the PathPilot reader makes of a tap row and of a spot
//! drill row, and what it says of a number that the table does not state.
//! Provenance: our own tests over made-up descriptions.

use camcraft_geometry::geometry::units::Unit;
use camcraft_tools::tool_table::{
    RowGauge, ToolTableEntry, ToolTableExportRow, ToolTableFormat, export_controller_table, export_notes,
    parse_controller_table,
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
        // Every other angle leaves the stated one alone.
        ("spot drill 90 deg helix 30 deg", 90.0),
        ("spot drill 90 deg, helix angle 30 deg", 90.0),
        ("spot drill helix 30 deg 90 deg point", 90.0),
        ("30 deg helix 90 deg spot drill", 90.0),
        ("spot drill 70 deg helix 90 deg", 90.0),
        ("spot drill 90deg 15deg rake", 90.0),
        ("spot drill 90 deg 0 deg rake", 90.0),
        ("spot drill 2x45 deg 90deg", 90.0),
        ("spot drill 90 deg high helix", 90.0),
        ("spot drill 90 deg carbide helix 30 deg", 90.0),
        ("spot drill 90 deg, primary relief 12 deg", 90.0),
        ("spot drill 90 deg included", 90.0),
        ("spot drill 140 deg included (70 per side)", 140.0),
        ("spot drill 140 deg incl. angle, 70 deg each side", 140.0),
        ("spot drill 70 deg per side, included angle 140 deg", 140.0),
        ("spot drill 1/4-90deg", 90.0),
        ("spot drill 12-90 deg", 90.0),
        ("spot drill 12,90 deg", 90.0),
        ("spot drill 90,0 deg", 90.0),
        ("spot drill 90,5 deg", 90.5),
        ("spot drill 142,50°", 142.5),
        ("spot drill 90 Grad", 90.0),
        ("spot drill 90 deg 70 deg rake", 90.0),
        ("spot drill 150 deg", 150.0),
        ("spot drill 90 deg 120 mm long", 90.0),
        ("spot drill 135 deg", 135.0),
        ("spot drill bit 90 deg", 90.0),
        ("spot drill 12 millimeter 90 deg", 90.0),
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
    // The numbers that the note names; none where the name has no angle.
    for (desc, seen) in [
        ("12 mm Spot Drill", ""),
        ("spot drill 30 deg helix", ""),
        ("spot drill helix 70 deg", ""),
        ("spot drill 70 deg spiral", ""),
        ("spot drill 90 mm long", ""),
        ("spot drill 12x90", ""),
        ("spot drill deg", ""),
        ("spot drill 90", "(90)"),
        ("spotting drill 90", "(90)"),
        ("NC spot 90", "(90)"),
        ("spot drill 90 degreased", "(90)"),
        ("spot drill 30 deg", "(30)"),
        ("spot drill 60 deg", "(60)"),
        ("spot drill 45 deg per side", "(45)"),
        ("spot drill 70 deg per side", "(70)"),
        ("spot drill 70 deg each side", "(70)"),
        ("spot drill 70 deg each", "(70)"),
        ("spot drill 70 deg ea", "(70)"),
        ("spot drill 70 deg a side", "(70)"),
        ("spot drill 70 deg/side", "(70)"),
        ("spot drill 70 deg both sides", "(70)"),
        ("spot drill, 70 deg on a carbide side", "(70)"),
        ("spot drill side 70 deg", "(70)"),
        ("spot drill half angle 70 deg", "(70)"),
        ("spot drill 70 deg (half)", "(70)"),
        ("spot drill 70 deg halves", "(70)"),
        ("spot drill 70 deg p/s", "(70)"),
        ("spot drill 70 deg ps", "(70)"),
        ("spot drill 70 Grad je Seite", "(70)"),
        ("spot drill 70 Grad Seite", "(70)"),
        ("spot drill 70 Grad je", "(70)"),
        ("spot drill 70 Grad halber Winkel", "(70)"),
        ("spot drill 70 deg off axis", "(70)"),
        ("spot drill 70 deg per flank", "(70)"),
        ("spot drill 90 deg 45 deg per side", "(90, 45)"),
        // An "included" that does not settle it.
        ("spot drill 70 deg included per side", "(70)"),
        ("spot drill included 70 deg each side", "(70)"),
        ("spot drill per side incl 70 deg", "(70)"),
        ("spot drill 70 deg included, 140 deg each side", "(70, 140)"),
        // Another angle, with its word not next to the number.
        ("spot drill 80 deg of helix", ""),
        ("spot drill 70 deg clearance", ""),
        ("spot drill 70 deg primary relief", "(70)"),
        ("spot drill 70 deg primary relief 90 deg", "(70, 90)"),
        ("spot drill 90/120 deg", "(90, 120)"),
        ("spot drill 90-120 deg", "(90, 120)"),
        ("spot drill 90 deg 120 deg", "(90, 120)"),
        ("spot drill 180 deg", "(180)"),
        ("spot drill 151 deg", "(151)"),
        ("spot drill 82,90 deg", "(82, 90)"),
        ("spot drill 12/30 deg", "(30)"),
        ("spot drill 70 deg rake", ""),
        ("spot drill relief 70 deg", ""),
        ("spot drill 0 deg", "(0)"),
    ] {
        let e = row(desc);
        assert_eq!((e.tool.kind, e.tool.tip_angle), (ToolKind::SpotDrill, 120.0), "{desc}");
        assert!(e.notes.len() == 1 && e.notes[0].contains("120 degrees is a guess"), "{desc}: {:?}", e.notes);
        assert!(e.notes[0].contains(if seen.is_empty() { "the table states no point angle" } else { seen }), "{desc}: {:?}", e.notes);
    }
    // A tool of a stated angle that the name does not give back is not lost in an export.
    let spot = Tool { tip_angle: 90.0, ..row("12 mm Spot Drill").tool };
    assert!(export("12 mm Spot Drill", &spot).unwrap_err().contains("put its point angle in its name"));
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
        let two = (desc.contains("spot drill") && !desc.contains("drilled")) || desc.contains("NC spot");
        assert_eq!(e.notes.len(), usize::from(two), "{desc}: {:?}", e.notes);
        assert!(!two || e.notes[0].contains("check the kind"), "{desc}: {:?}", e.notes);
    }
}

/// The rule of #9469: with another tool or a job in the name, the row is
/// what `main` made of it; where `main` refused a tap, it is a held tap.
#[test]
fn the_words_for_a_spot_drill_beside_another_tool_change_nothing() {
    use ToolKind::{BallNose, Bore, BullNose, Drill, EndMill, Tap, Taper, ThreadMill, ThreadMillSingle};
    let rows = [
        ("M6 tap (spot drill first)", Tap),
        ("M6 tap, spot drill first", Tap),
        ("M6 tap + spot drill", Tap),
        ("1/4-20 tap - spot drill first", Tap),
        ("spot drill first, then M6 tap", Tap),
        ("spot drill / M6 tap", Tap),
        ("90 deg spot drill for M6 tap", Tap),
        ("spot drill for tap drill", Tap),
        ("drill (spot drill first)", Drill),
        ("5mm drill - spot drill first", Drill),
        ("5mm drill, spot drill", Drill),
        ("5mm drill w/ spot drill", Drill),
        ("spot drill, 5mm drill", Drill),
        ("spot drill before 5mm drill", Drill),
        ("reamer (spot drill first)", Drill),
        ("spot drill then ream", Drill),
        ("thread mill, spot drill first", ThreadMill),
        ("spot drill, thread mill single", ThreadMillSingle),
        ("ball end mill to spot drill", BallNose),
        ("spot drill ballnose", BallNose),
        ("bull nose, spot drill", BullNose),
        ("boring bar spot drill", Bore),
        ("spot drill, bore", Bore),
        ("spot drill/chamfer mill 90", Taper),
        ("chamfer mill / spot drill", Taper),
        ("spot drill 90deg 45deg chamfer", Taper),
        ("spot drill v-bit", Taper),
        ("spot drill engraver", Taper),
        ("face mill, NC spot", EndMill),
        ("NC spot, 12 em", EndMill),
        ("spot drill endmill", Drill),
        ("spot drill drl", Drill),
        ("spot drill chamf.", Drill),
        ("spot drill threads", Drill),
        ("countersink spot drill", Drill),
        ("spot drill csk", Drill),
        ("c'sink spot drill", Drill),
        ("spot drill reamer", Drill),
        ("cbore spot drill", Drill),
        ("spot drill endmil", Drill),
        ("spot drill E/M", Drill),
        ("counter spot drill", Drill),
        ("center spot drill", Drill),
        ("spot drill centre", Drill),
        ("spot drill cutter", Drill),
        ("spot drill spotface", Drill),
        ("spot drill facing", Drill),
        ("spot drill welds", Drill),
        ("spot drill deburr", Drill),
        ("spot drill saw", Drill),
        ("spot drill broach", Drill),
        ("spot drill tapping", Drill),
    ];
    for (desc, kind) in rows {
        let e = row(desc);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert!(e.notes.iter().any(|n| n.contains("check the kind")), "{desc}: {:?}", e.notes);
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
    for word in ["first", "after", "before", "then", "for", "to", "no", "not", "without", "needs", "need", "use", "or", "and"] {
        assert_eq!(row(&format!("spot drill {word} it")).tool.kind, Drill, "{word}");
        assert_eq!(row(&format!("{word} spot drill")).tool.kind, Drill, "{word}");
    }
}

#[test]
fn the_name_of_a_tap_gives_its_hand_or_says_that_it_does_not() {
    use camcraft_tools::thread_hand::ThreadHand::{Left, Right};
    let (left, unread) = ("it is a left-hand tap", "states no thread hand that the reader knows: it is taken as right-hand");
    for (hand, said, names) in [
        (
            Right,
            "",
            vec![
                "M6 RH tap", "M6x1RH tap", "M6 R.H. tap", "M6 right hand tap", "M6 right-handed tap", "tap M6 righthand", "M6 R-hand tap",
            ],
        ),
        (
            Left,
            left,
            vec![
                "M6 LH tap", "LH M6 tap", "tap M6x1-LH", "tap M6x1LH", "1/4-20 L.H. tap", "M6 left hand tap", "tap, Left-Hand, M6",
                "M6 left handed tap", "M6 lefthand tap", "M9 tap L-hand", "M9 tap l.hand", "M9 tap lhand", "M9 tap lft hand",
                "M9 tap LEFTH",
            ],
        ),
        (
            Right,
            unread,
            vec![
                // Nothing of a hand, or words that the reader does not know.
                "M6 tap", "M9 tap links", "M9 tap linksdraaiend", "M9 tap a gauche", "M9 tap izquierda", "M9 tap sinistro",
                "M6 reverse tap", "M6 tap CCW", "M6 tap left", "M6 tap lft",
                // The hand of the flutes, both hands, or a "not".
                "M6 tap LH spiral", "M6 left hand helix tap", "M6 spiral LH tap", "M6 left hand flutes tap", "M6 RH spiral flute tap",
                "M6 tap RH or LH", "M6 tap LH, right hand spindle", "M6 tap LH, right", "M6 tap RH, left", "M6 tap, not LH",
                "M6 LH tap, not RH", "M6LHtap RH tap",
            ],
        ),
    ] {
        for desc in names {
            let e = row(desc);
            assert_eq!((e.tool.kind, e.tool.thread_hand), (ToolKind::Tap, hand), "{desc}");
            assert!(e.notes.len() == 1 && e.notes[0].contains("set the pitch"), "{desc}: {:?}", e.notes);
            assert!(e.notes[0].contains(said) && (!said.is_empty() || !e.notes[0].contains("hand")), "{desc}: {:?}", e.notes);
            assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
        }
    }
    // A thread mill keeps the hand that the reader always gave it.
    assert_eq!(row("M16 LH thread mill").tool.thread_hand, Right);
}

/// #9469: a Hurco library has no spot drill. A table with one exported from
/// `main`, as a drill, so it does here, and the export says it.
#[test]
fn a_hurco_library_takes_a_spot_drill_as_a_drill_and_no_tap_without_a_pitch() {
    let hurco = |name: &str, tool: &Tool| {
        let rows = [ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored }];
        export_controller_table(ToolTableFormat::Hurco, &rows, Unit::Millimeters)
            .map(|text| (text, export_notes(ToolTableFormat::Hurco, &rows, Unit::Millimeters)))
    };
    for (desc, angle) in [("12 mm Spot Drill", 120.0), ("spot drill 90 deg", 90.0)] {
        let (text, notes) = hurco(desc, &row(desc).tool).unwrap_or_else(|e| panic!("{desc}: {e}"));
        let back = parse_controller_table(ToolTableFormat::Hurco, &text, Unit::Millimeters).expect("reads back");
        assert_eq!((back[0].tool.kind, back[0].tool.tip_angle), (ToolKind::Drill, angle), "{desc}");
        assert!(notes.len() == 1 && notes[0].contains(desc) && notes[0].contains("written as a drill"), "{notes:?}");
    }
    assert_eq!(hurco("12 mm drill", &row("12 mm drill").tool).expect("a drill").1, Vec::<String>::new());
    let blunt = Tool { tip_angle: 0.0, ..row("12 mm Spot Drill").tool };
    assert!(hurco("12 mm Spot Drill", &blunt).is_err(), "an angle that the file does not give back");
    let why = hurco("M12 tap", &row("M12 tap").tool).unwrap_err();
    assert!(why.contains("'M12 tap'") && why.contains("set the pitch on the tool"), "{why}");
    assert!(hurco("M12 tap", &Tool { pitch: 1.75, ..row("M12 tap").tool }).is_ok());
}

/// Each name with the diameter of its row in mm. A drill read as a tap cuts
/// nothing, and a tap read as a drill breaks in the hole.
#[test]
fn a_tap_drill_is_a_drill_and_a_tap_is_a_tap() {
    use ToolKind::{Drill, EndMill, Tap, Taper};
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
        ("10-24 tap drill", 3.797, Drill),
        ("#10-24 tap drill", 3.797, Drill),
        ("drill before M4 tap", 3.3, Drill),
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
        ("10-24 tap drill", 4.826, Tap),
        ("1/4-20 tap drill", 6.35, Tap),
        ("combination drill tap M4", 3.3, Tap),
        ("combi drill tap M6", 5.0, Tap),
        ("combi tap drill M6", 5.0, Tap),
        ("kombi tap drill M6", 5.0, Tap),
        ("M6 drill & tap", 5.0, Tap),
        ("M6 drill-tap", 5.0, Tap),
        ("M6 drill tap", 5.0, Tap),
        ("M6 tap & drill", 5.0, Tap),
        ("5.1 drill (1/4-20 tap)", 5.105, Tap),
        ("3.3 drill M4 tap", 3.3, Tap),
        ("helicoil tap drill M6", 6.3, Tap),
        ("tap/drill combo", 4.0, Tap),
        ("drill tap", 4.0, Tap),
        ("taper", 6.0, EndMill),
        ("tapered end mill", 6.0, EndMill),
        ("tapered engraver", 6.0, Taper),
    ] {
        let e = row_of(desc, diameter);
        assert_eq!(e.tool.kind, kind, "{desc}");
        assert_eq!(!e.notes.is_empty(), kind == Tap, "{desc}: {:?}", e.notes);
        assert!(export(desc, &e.tool).is_ok(), "{desc}: the table keeps it");
    }
}

/// #9469: what `main` made of a name with "spot drill" still exports, as the
/// same file; other numbers are refused as before.
#[test]
fn a_tool_of_the_kind_that_an_older_import_gave_still_exports() {
    let drill = row("12 mm drill").tool;
    let taper = row("90 deg chamfer mill").tool;
    let mill = row("12 mm cutter").tool;
    for (name, tool) in [("12 mm Spot Drill", &drill), ("spot drill 90 deg", &drill), ("spot drill / chamfer", &taper), ("NC spot 90", &mill)] {
        let text = export(name, tool).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.ends_with(&format!("\r\n4,{name},0.0000000,12.0000000,0.0000000,0.0000000,0.0\r\n")), "{text}");
    }
    // Only the tool that reads back as another kind has a note.
    let spot = row("spot drill 90 deg").tool;
    let rows = [("12 mm drill", &drill), ("12 mm Spot Drill", &drill), ("spot drill 90 deg", &spot)]
        .map(|(name, tool)| ToolTableExportRow { number: 4, name, tool, gauge: RowGauge::Stored });
    let notes = export_notes(ToolTableFormat::PathPilot, &rows, Unit::Millimeters);
    assert!(notes.len() == 1 && notes[0].contains("'12 mm Spot Drill'"), "{notes:?}");
    assert!(export("12 mm Spot Drill", &Tool { tip_angle: 135.0, ..drill.clone() }).is_err());
    assert!(export("12 mm endmill", &drill).is_err(), "another kind than the name");
}
