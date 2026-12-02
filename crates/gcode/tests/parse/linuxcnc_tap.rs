//! The LinuxCNC dialect reads `P` on `G84` as the bottom dwell, so CamCraft reads back its own LinuxCNC tap output (#5195).
//! Provenance: LinuxCNC G-code reference (`G84`, `P` dwell in seconds), behaviour only.

use camcraft_gcode::{Dialect, GcodeError, ParseOptions, ReferencePositions};

use crate::parse_in_time;

/// The posted golden of `linuxcnc.cps` for a floating tap with a 2 s dwell, then a tap with none.
const LINUXCNC_TAP_DWELL: &str = include_str!("../../../post/tests/golden/tap_dwell/linuxcnc.nc");

fn opts(dialect: Dialect) -> ParseOptions {
    ParseOptions {
        dialect,
        references: ReferencePositions::zero(),
        ..Default::default()
    }
}

/// The words of the golden's preamble line 3 that the reader does not know yet (#5214).
const PREAMBLE_GAP: [&str; 2] = [" G92.1", " G97"];

/// The golden with the `PREAMBLE_GAP` words removed (line 3 stays, so the
/// line numbers do not move). This pin is about `P` on `G84`.
fn cycle_text() -> String {
    let mut g = LINUXCNC_TAP_DWELL.replace("\r\n", "\n");
    let line3 = g.lines().nth(2).unwrap_or_default().to_string();
    for w in PREAMBLE_GAP {
        assert!(line3.contains(w), "line 3 of the golden changed: {line3}");
        g = g.replacen(w, "", 1);
    }
    g
}

#[test]
fn the_full_linuxcnc_golden_is_refused_at_its_preamble() {
    // #5214: when the reader learns G92.1 and G97, this becomes a read-back test.
    let e = parse_in_time(LINUXCNC_TAP_DWELL, &opts(Dialect::linuxcnc()))
        .expect_err("G92.1 is not known to the reader yet (#5214)");
    assert!(
        matches!(&e, GcodeError::UnsupportedCode { line: 3, code, .. } if code == "G92.1"),
        "{e:?}"
    );
}

fn dwells(p: &camcraft_gcode::ParsedProgram) -> Vec<f64> {
    p.sections
        .iter()
        .flat_map(|s| s.toolpath.cycles.iter().map(|c| c.dwell))
        .collect()
}

#[test]
fn linuxcnc_tap_dwell_golden_reads_back_with_the_linuxcnc_dialect() {
    let p = parse_in_time(&cycle_text(), &opts(Dialect::linuxcnc()))
        .unwrap_or_else(|e| panic!("own LinuxCNC tap output must read back: {e:?}"));
    assert_eq!(
        dwells(&p),
        vec![2.0, 0.0],
        "G84 P2 is a 2 s dwell; the G84 after G80 has none"
    );
}

#[test]
fn the_strict_rs274_dialect_still_refuses_the_linuxcnc_tap_dwell_golden() {
    let e = parse_in_time(&cycle_text(), &opts(Dialect::rs274()))
        .expect_err("rs274 stays the strict RS-274/NGC reader");
    // Before #5195 the name `linuxcnc` read with `rs274`: this refusal at
    // the `G84 ... P2` line is the bug.
    assert!(matches!(e, GcodeError::InvalidCycle { line: 18, .. }), "{e:?}");
    eprintln!("rs274 on the LinuxCNC golden: {e}");
}

#[test]
fn linuxcnc_differs_from_rs274_only_by_the_tap_dwell_and_the_name() {
    let l = Dialect::linuxcnc();
    assert!(l.tap_dwell);
    assert_eq!(l.name, "linuxcnc");
    let as_rs274 = Dialect {
        name: "rs274".to_string(),
        tap_dwell: false,
        ..l
    };
    assert_eq!(as_rs274, Dialect::rs274());
}

#[test]
fn only_fanuc_tormach_and_linuxcnc_read_p_on_g84() {
    for (d, want) in [
        (Dialect::rs274(), false),
        (Dialect::haas(), false),
        (Dialect::grblhal(), false),
        (Dialect::tinyg(), false),
        (Dialect::carvera(), false),
        (Dialect::fanuc(), true),
        (Dialect::tormach(), true),
        (Dialect::linuxcnc(), true),
    ] {
        assert_eq!(d.tap_dwell, want, "{}", d.name);
    }
}
