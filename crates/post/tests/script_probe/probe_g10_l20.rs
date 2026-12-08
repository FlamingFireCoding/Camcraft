//! #4521 and #2682 acceptance:
//! - #4521: `linuxcnc.cps` and `tormach.cps` guard the probe `G10 L20` write
//!   (and tolerance checks) with `#<_task> EQ 1`, so the UI preview interpreter
//!   (`#<_task> = 0`) reaches `M30` without stopping on `M2` or mutating the
//!   target work offset. A probe program with no offset write on `linuxcnc.cps`
//!   is unchanged.
//! - #2682: evaluating the posted probe programs of `linuxcnc.cps` and
//!   `tormach.cps` in a LinuxCNC controller model (`linuxcnc_probe`) with an
//!   active WCS (`G54`) and a different target WCS (`G55` or `G59`) with
//!   different origins, active `G43` tool length offset, and `G92`, sets
//!   `target_new = active_origin + shift` on the probed axes in both mm and
//!   inch.
//! - #6172: a measure-only `linuxcnc.cps` program (no offset to write)
//!   shows each axis's deviation in a `#<_task>`-guarded DEBUG line before
//!   that axis's out-of-tolerance `M2`, and its closing MSG names no `#`
//!   parameter (a MSG comment puts in no values).
//!
//! Provenance: LinuxCNC G-code reference (`G10 L20`, `G38.2`, `G38.3`, `G43`,
//! `G92`, `#<_task>`, `#5061-#5063`, `#5420-#5422`); Tormach PathPilot G-code
//! reference (`#<_task>`, `G10 L20`); our own fixtures.
//!
//! Gate map (M4.4): covers `assets/posts/linuxcnc.cps`,
//! `assets/posts/tormach.cps`, `camcraft_post::post::engine`.

use crate::linuxcnc_probe::{self, Config, Pt, Stop};
use crate::recorded;

use camcraft_post::post::engine;
use serde_json::{json, Value};
use std::collections::HashMap;

const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");

const G54: Pt = [100.0, 50.0, -405.0];
const G55: Pt = [250.0, -80.0, -350.0];
const G59: Pt = [-140.0, 310.0, -380.0];
const SHIFT: Pt = [0.37, -0.21, -0.13];
const TLO: f64 = 45.0;
const BALL_R: f64 = 2.0;
const TOL_MM: f64 = 0.004;

enum Shape {
    Solid(Vec<(Pt, Pt)>),
    Bore(Pt, f64),
    Boss(Pt, f64),
}

impl Shape {
    fn holds(&self, c: Pt) -> bool {
        let rho = |o: Pt| ((c[0] - o[0]).powi(2) + (c[1] - o[1]).powi(2)).sqrt();
        match self {
            Shape::Solid(faces) => faces
                .iter()
                .all(|(q, n)| (c[0] - q[0]) * n[0] + (c[1] - q[1]) * n[1] + (c[2] - q[2]) * n[2] < BALL_R),
            Shape::Bore(o, rad) => rho(*o) > rad - BALL_R && c[2] - o[2] < BALL_R,
            Shape::Boss(o, rad) => rho(*o) < rad + BALL_R && c[2] - o[2] < BALL_R,
        }
    }
}

struct Case {
    name: &'static str,
    input: &'static str,
    target_slot: usize,
    found: &'static [usize],
    shape: Shape,
}

fn cases() -> Vec<Case> {
    let up = |t: Pt| (t, [0.0, 0.0, 1.0]);
    let wall_xp = ([0.0, 0.0, 20.0], [-1.0, 0.0, 0.0]);
    let wall_yp = ([0.0, 0.0, 20.0], [0.0, -1.0, 0.0]);
    vec![
        Case {
            name: "face -Z -> G55",
            input: "probe_t99_face_g55.cnc",
            target_slot: 1,
            found: &[2],
            shape: Shape::Solid(vec![up([10.0, 5.0, 20.0])]),
        },
        Case {
            name: "edge +X -> G55",
            input: "probe_t99_edge_g55.cnc",
            target_slot: 1,
            found: &[0],
            shape: Shape::Solid(vec![wall_xp, up([0.0, 5.0, 20.0])]),
        },
        Case {
            name: "corner +X+Y -> G55",
            input: "probe_t99_corner_g55.cnc",
            target_slot: 1,
            found: &[0, 1],
            shape: Shape::Solid(vec![wall_xp, wall_yp, up([0.0, 0.0, 20.0])]),
        },
        Case {
            name: "bore -> G55",
            input: "probe_t99_bore_g55.cnc",
            target_slot: 1,
            found: &[0, 1],
            shape: Shape::Bore([30.0, 30.0, 20.0], 10.0),
        },
        Case {
            name: "boss -> G55",
            input: "probe_t99_boss_g55.cnc",
            target_slot: 1,
            found: &[0, 1],
            shape: Shape::Boss([30.0, 30.0, 20.0], 10.0),
        },
        Case {
            name: "bore -> G59",
            input: "probe_t7_bore_g59.cnc",
            target_slot: 5,
            found: &[0, 1],
            shape: Shape::Bore([30.0, 30.0, 20.0], 10.0),
        },
    ]
}

fn posts() -> [(&'static str, &'static str, Value); 2] {
    [
        ("linuxcnc", LINUXCNC, json!({ "retractMode": "g28" })),
        ("tormach", TORMACH, Value::Null),
    ]
}

fn post(cps: &str, stream: &str, opts: &Value) -> String {
    let out = engine::run_with(cps, &Value::Null, stream, opts).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn with_units(opts: &Value, units: &str) -> Value {
    let mut map = opts.as_object().cloned().unwrap_or_default();
    map.insert("Units".into(), json!(units));
    Value::Object(map)
}

fn base_config(task: bool, g92: Pt) -> Config {
    let mut offsets = [[0.0; 3]; 9];
    offsets[0] = G54;
    offsets[1] = G55;
    offsets[5] = G59;
    let mut tool_tlo = HashMap::new();
    tool_tlo.insert(7, TLO);
    tool_tlo.insert(99, TLO);
    Config { offsets, rotations: [0.0; 9], tool_tlo, g92, task }
}

fn eval(program: &str, shape: &Shape, cfg: Config, shift: Pt) -> linuxcnc_probe::Run {
    let material = |tip: Pt| {
        let ball_center = [
            tip[0] - G54[0] - shift[0],
            tip[1] - G54[1] - shift[1],
            tip[2] - G54[2] - shift[2] + BALL_R,
        ];
        shape.holds(ball_center)
    };
    linuxcnc_probe::run(program, cfg, &material).unwrap_or_else(|e| panic!("{e}\n{program}"))
}

fn assert_two_wcs_result(run: &linuxcnc_probe::Run, c: &Case, old_target: Pt, shift: Pt, label: &str) {
    assert_eq!(run.stop, Stop::M30, "{label}");
    assert!(!run.probe_tlos.is_empty(), "{label}: expected G38.2 probe moves");
    assert!(
        run.probe_tlos.iter().all(|&t| (t - TLO).abs() < 1e-9),
        "{label}: expected G43 TLO {TLO} during probing, got {:?}",
        run.probe_tlos
    );
    assert_eq!(
        run.debug_lines.len(),
        c.found.len(),
        "{label}: expected {} live DEBUG lines, got {:?}",
        c.found.len(),
        run.debug_lines
    );
    assert_eq!(run.offsets[0], G54, "{label}: active G54 must stay unchanged");
    for a in 0..3 {
        let got = run.offsets[c.target_slot][a];
        if c.found.contains(&a) {
            let want = G54[a] + shift[a];
            assert!((got - want).abs() <= TOL_MM, "{label} axis {a}: got {got}, want {want} (G54 + shift)");
        } else {
            assert_eq!(got, old_target[a], "{label} axis {a}: unprobed axis must stay unchanged");
        }
    }
}

#[test]
fn g10_l20_and_tolerance_checks_are_guarded_by_task_for_both_posts() {
    for (name, cps, opts) in posts() {
        for (input, want_axes) in [
            ("probe_t99_face_g55.cnc", 1usize),
            ("probe_t99_edge_g55.cnc", 1),
            ("probe_t99_corner_g55.cnc", 2),
            ("probe_t99_bore_g55.cnc", 2),
        ] {
            let prog = post(cps, &recorded::input(input), &opts);
            let lines: Vec<&str> = prog.lines().collect();
            let g10_idx = lines.iter().position(|l| l.starts_with("G10 L20 ")).expect("G10 L20 line");
            let task_if_idx = lines
                .iter()
                .rposition(|l| l.ends_with(" if [#<_task> EQ 1]"))
                .expect("task guard if");
            assert!(task_if_idx < g10_idx && g10_idx + 1 < lines.len(), "{name} {input}:\n{prog}");
            let o_num = lines[task_if_idx].split(' ').next().unwrap_or("");
            assert_eq!(lines[g10_idx + 1], format!("{o_num} endif"), "{name} {input}:\n{prog}");

            let debug_idxs: Vec<usize> =
                lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG, PROBE ")).map(|(i, _)| i).collect();
            assert_eq!(debug_idxs.len(), want_axes, "{name} {input}: expected {want_axes} DEBUG lines:\n{prog}");
            for d_idx in debug_idxs {
                assert!(
                    d_idx > task_if_idx && d_idx < g10_idx,
                    "{name} {input}: DEBUG line {d_idx} must sit inside #<_task> guard before G10 L20:\n{prog}"
                );
            }

            let tol_aborts: Vec<usize> =
                lines.iter().enumerate().filter(|(_, l)| l.ends_with(" OUT OF TOLERANCE)")).map(|(i, _)| i).collect();
            assert_eq!(tol_aborts.len(), want_axes, "{name} {input}: expected tolerance checks:\n{prog}");
            for idx in tol_aborts {
                assert!(
                    idx >= 1 && idx + 2 < lines.len(),
                    "{name} {input}: tolerance abort out of bounds:\n{prog}"
                );
                assert!(
                    lines[idx - 1].contains(" if [[#<_task> EQ 1] AND [ABS[#"),
                    "{name} {input}: tolerance check at line {idx} lacks #<_task> guard:\n{prog}"
                );
                assert_eq!(lines[idx + 1], "M2", "{name} {input}");
                let tol_o = lines[idx - 1].split(' ').next().unwrap_or("");
                assert_eq!(lines[idx + 2], format!("{tol_o} endif"), "{name} {input}");
            }
        }
    }
}

#[test]
fn preview_mode_skips_g10_l20_and_keeps_target_offset_unchanged() {
    for (name, cps, opts) in posts() {
        for c in cases().into_iter().filter(|c| c.target_slot == 1) {
            let prog = post(cps, &recorded::input(c.input), &opts);
            let run = eval(&prog, &c.shape, base_config(false, [0.0; 3]), SHIFT);
            assert_eq!(run.stop, Stop::M30, "{name} {} preview must reach M30", c.name);
            assert!(run.debug_lines.is_empty(), "{name} {}: DEBUG lines must be suppressed in preview: {:?}", c.name, run.debug_lines);
            assert_eq!(run.offsets[0], G54, "{name} {}: G54 unchanged in preview", c.name);
            assert_eq!(run.offsets[1], G55, "{name} {}: G55 unchanged in preview", c.name);

            // Negative control: removing the #<_task> guard around DEBUG + G10 L20 leaks DEBUG and corrupts G55 in preview.
            let unguarded = prog.replace("if [#<_task> EQ 1]", "if [1 EQ 1]");
            let bad = eval(&unguarded, &c.shape, base_config(false, [0.0; 3]), SHIFT);
            assert_eq!(bad.stop, Stop::M30, "{name} {}: negative control reaches M30", c.name);
            assert_eq!(bad.debug_lines.len(), c.found.len(), "{name} {}: unguarded DEBUG runs in preview", c.name);
            assert_ne!(bad.offsets[1], G55, "{name} {}: unguarded G10 L20 mutates G55 in preview", c.name);
        }
    }
}

/// The measure-only probe programs of `linuxcnc.cps` (`set_wcs` none), with
/// the shape each one probes: a face at Z20 (one axis) and a bore of R10 at
/// (30, 30) (two axes). The recorded tolerance is 0.5 mm.
fn measure_only() -> [(&'static str, Shape, usize); 2] {
    [
        ("probe_t99_face_none.cnc", Shape::Solid(vec![([10.0, 5.0, 20.0], [0.0, 0.0, 1.0])]), 1),
        ("probe_t99_bore_none.cnc", Shape::Bore([30.0, 30.0, 20.0], 10.0), 2),
    ]
}

#[test]
fn linuxcnc_measure_only_probe_has_no_offset_write_or_offset_guard() {
    let opts = json!({ "retractMode": "g28" });
    for (input, _, axes) in measure_only() {
        let prog = post(LINUXCNC, &recorded::input(input), &opts);
        assert!(!prog.contains("G10"), "{input} writes no offset:\n{prog}");
        assert!(prog.contains("(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)\nM0\n"), "{input}:\n{prog}");
        // #6172: one #<_task> test for each axis's report and one in each
        // tolerance test; no guard of an offset write.
        let task_ifs = prog.matches("#<_task> EQ 1").count();
        let out_of_tol = prog.matches("OUT OF TOLERANCE)").count();
        assert_eq!((out_of_tol, task_ifs), (axes, 2 * axes), "{input}:\n{prog}");
    }
}

/// #6172 (text): in a measure-only program each axis's DEBUG line stands
/// alone in an `o<n> if [#<_task> EQ 1]` block, before the tolerance test
/// of that axis and its `M2`; the closing MSG names no `#` parameter, as a
/// MSG comment shows its text as written. Inch and mm alike.
#[test]
fn linuxcnc_measure_only_reports_each_axis_before_its_m2_inside_a_task_test() {
    for units in ["mm", "inch"] {
        let opts = with_units(&json!({ "retractMode": "g28" }), units);
        let unit = if units == "inch" { " IN)" } else { " MM)" };
        for (input, _, axes) in measure_only() {
            let prog = post(LINUXCNC, &recorded::input(input), &opts);
            let lines: Vec<&str> = prog.lines().collect();
            let debug: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("(DEBUG, PROBE ")).map(|(i, _)| i).collect();
            let tests: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.ends_with(" OUT OF TOLERANCE)")).map(|(i, _)| i).collect();
            assert_eq!((debug.len(), tests.len()), (axes, axes), "{units} {input}:\n{prog}");
            for (k, (&d, &t)) in debug.iter().zip(&tests).enumerate() {
                assert!(lines[d].ends_with(unit), "{units} {input}: unit word:\n{prog}");
                assert!(lines[d].contains(&format!(" ERROR #{} ", 190 + k)), "{units} {input}: axis {k} reads #19{k}:\n{prog}");
                let o = lines[d - 1].strip_suffix(" if [#<_task> EQ 1]").unwrap_or_else(|| panic!("{units} {input}: DEBUG at {d} has no task test:\n{prog}"));
                assert_eq!(lines[d + 1], format!("{o} endif"), "{units} {input}: the task test holds the DEBUG line only:\n{prog}");
                // The report comes after this axis's deviation is computed and
                // before its own tolerance test and M2.
                assert!(lines[d - 2].starts_with(&format!("#{}=[", 190 + k)), "{units} {input}:\n{prog}");
                assert_eq!(t, d + 3, "{units} {input}: the tolerance test follows the report:\n{prog}");
                assert_eq!(lines[t + 1], "M2", "{units} {input}:\n{prog}");
            }
            let msg: Vec<&&str> = lines.iter().filter(|l| l.starts_with("(MSG,")).collect();
            assert!(msg.iter().all(|l| !l.contains('#')), "{units} {input}: a MSG puts in no parameter:\n{prog}");
        }
    }
}

/// #6172 (run): the measure-only programs run in the LinuxCNC model. Out of
/// tolerance, the program ends on `M2` with the deviation already shown; in
/// tolerance, it shows each axis and stops on `M0`; in the UI preview
/// (`#<_task>` = 0) it shows nothing. The old order (DEBUG after the `M2`)
/// shows nothing out of tolerance, and an unguarded DEBUG shows in preview.
#[test]
fn linuxcnc_measure_only_shows_the_deviation_before_an_out_of_tolerance_stop() {
    let opts = json!({ "retractMode": "g28" });
    for (input, shape, axes) in measure_only() {
        // 1 mm off on the first probed axis: past the 0.5 mm tolerance.
        let out: Pt = if axes == 1 { [0.0, 0.0, -1.0] } else { [1.0, 0.0, 0.0] };
        let prog = post(LINUXCNC, &recorded::input(input), &opts);

        let bad = eval(&prog, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!(bad.stop, Stop::M2, "{input}: out of tolerance ends the program:\n{prog}");
        assert_eq!(bad.debug_lines.len(), 1, "{input}: the first axis is shown before its M2: {:?}", bad.debug_lines);

        let good = eval(&prog, &shape, base_config(true, [0.0; 3]), SHIFT);
        assert!(matches!(good.stop, Stop::Halt(_)), "{input}: in tolerance stops on M0: {:?}", good.stop);
        assert_eq!(good.debug_lines.len(), axes, "{input}: each axis is shown: {:?}", good.debug_lines);

        let preview = eval(&prog, &shape, base_config(false, [0.0; 3]), out);
        assert!(preview.debug_lines.is_empty(), "{input}: no unprobed value in preview: {:?}", preview.debug_lines);

        // Negative controls: the report moved after the M2 test, and the
        // report with no task test.
        let unguarded = prog.replace("if [#<_task> EQ 1]", "if [1 EQ 1]");
        let leaked = eval(&unguarded, &shape, base_config(false, [0.0; 3]), out);
        assert_eq!(leaked.debug_lines.len(), axes, "{input}: an unguarded report shows in preview");
        let late = report_after_tolerance_test(&prog);
        assert_ne!(late, prog, "{input}: the control moved a line");
        let hidden = eval(&late, &shape, base_config(true, [0.0; 3]), out);
        assert_eq!((hidden.stop, hidden.debug_lines.len()), (Stop::M2, 0), "{input}: the old order hides the value");
    }
}

/// Moves each `o<n> if [#<_task> EQ 1]` / DEBUG / endif block to after the
/// tolerance test that follows it: the order before #6172.
fn report_after_tolerance_test(prog: &str) -> String {
    let mut lines: Vec<String> = prog.lines().map(str::to_owned).collect();
    let mut i = 0;
    while i + 7 <= lines.len() {
        if lines[i].ends_with(" if [#<_task> EQ 1]") && lines[i + 1].starts_with("(DEBUG,") && lines[i + 4].ends_with(" OUT OF TOLERANCE)") {
            let report: Vec<String> = lines.drain(i..i + 3).collect();
            lines.splice(i + 4..i + 4, report);
            i += 7;
        } else {
            i += 1;
        }
    }
    lines.join("\n") + "\n"
}

#[test]
fn two_wcs_probe_writes_active_offset_plus_deviation_in_mm_and_inch() {
    for (name, cps, opts) in posts() {
        for (units, want_code) in [("mm", "G21"), ("inch", "G20")] {
            let u_opts = with_units(&opts, units);
            for c in cases() {
                let prog = post(cps, &recorded::input(c.input), &u_opts);
                assert!(
                    prog.lines().any(|l| l.split_whitespace().any(|w| w == want_code)),
                    "{name} {units} {}: missing {want_code}:\n{prog}",
                    c.name
                );
                let run = eval(&prog, &c.shape, base_config(true, [0.0; 3]), SHIFT);
                let old_target = if c.target_slot == 1 { G55 } else { G59 };
                assert_two_wcs_result(&run, &c, old_target, SHIFT, &format!("{name} {units} {}", c.name));
            }
        }
    }
}

#[test]
fn two_wcs_cancels_g92_and_places_subsequent_target_wcs_move_on_part() {
    let face_stream = recorded::input("probe_t99_face_g55.cnc");
    let face_shape = Shape::Solid(vec![([10.0, 5.0, 20.0], [0.0, 0.0, 1.0])]);
    let g92 = [0.2, -0.1, 0.25];

    for (name, cps, opts, expect_cleared) in [
        ("linuxcnc_default_clears_g92", LINUXCNC, json!({ "retractMode": "g28" }), true),
        ("linuxcnc_keep_g92", LINUXCNC, json!({ "retractMode": "g28", "clearG92": false }), false),
        ("tormach_with_g92", TORMACH, Value::Null, false),
    ] {
        let mut prog = post(cps, &face_stream, &opts);
        // Append a second section moving in G55 to (10, 5, 25) (5 mm above the probed surface).
        prog = prog.replace("M30\n", "G55\nG0 X10 Y5 Z25\nM30\n");
        let run = eval(&prog, &face_shape, base_config(true, g92), SHIFT);
        assert_eq!(run.stop, Stop::M30, "{name}");
        assert_eq!(run.g92, if expect_cleared { [0.0; 3] } else { g92 }, "{name}: G92 vector");
        let active_g92_z = if expect_cleared { 0.0 } else { g92[2] };
        assert!(
            (run.offsets[1][2] + active_g92_z - (G54[2] + SHIFT[2])).abs() <= TOL_MM,
            "{name}: offsets={:?} g92={:?}",
            run.offsets[1],
            run.g92
        );
        let tip_z = run.last_tip.expect("final position")[2];
        // Tool tip in G55 Z25 lands 5 mm above the physical shifted part surface regardless of G92.
        let want_tip_z = G54[2] + SHIFT[2] + 25.0;
        assert!((tip_z - want_tip_z).abs() <= TOL_MM, "{name}: tip Z {tip_z} != {want_tip_z}");
    }
}

#[test]
fn two_wcs_pin_rejects_broken_arithmetic() {
    let corner_stream = recorded::input("probe_t99_corner_g55.cnc");
    let corner = cases().into_iter().find(|c| c.input == "probe_t99_corner_g55.cnc").expect("corner");
    for (name, cps, opts) in posts() {
        let prog = post(cps, &corner_stream, &opts);
        // Bug 1: wrong deviation sign (`+#190` instead of `-#190`).
        let flipped = prog.replace("X[#5420-#190]", "X[#5420+#190]");
        let run = eval(&flipped, &corner.shape, base_config(true, [0.0; 3]), SHIFT);
        assert!(
            (run.offsets[1][0] - (G54[0] + SHIFT[0])).abs() > 0.5,
            "{name}: flipped sign must fail the two-WCS pin"
        );
        // Bug 2: activating target WCS before G10 L20 reads #5420 in old G55 instead of G54.
        let wrong_wcs = prog.replace("G10 L20 P2", "G55\nG10 L20 P2");
        let run = eval(&wrong_wcs, &corner.shape, base_config(true, [0.0; 3]), SHIFT);
        assert!(
            (run.offsets[1][0] - (G54[0] + SHIFT[0])).abs() > 100.0,
            "{name}: reading #5420 in target WCS must fail the two-WCS pin"
        );
    }
}
