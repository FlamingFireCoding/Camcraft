//! #5091 / #5120: `camcraft-sim check --indexed-a +X|-X` states the machine's indexed A
//! axis (about X, through the work offset's Y0 Z0). The stock and the strokes judge the
//! moves cut at an A index other than 0 in the part frame (#5120): a rapid that is clear
//! in the machine frame but runs into the turned stock is convicted, a holder band that
//! meets the turned stock only in the part frame is convicted, and an index outside the
//! machine's stated stroke is refused by name. The fixture law and the machine model are
//! not judged on a tilted tool; the judge names them.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis.

use super::{check, program, text, tmp, STOCK, TOOLS};

/// The slot program, then a retract, an index to A90, two rapids at A90 (lines 14-15), and A0.
/// The rapid to X0 Y-5 Z5 is clear of the stock in the machine frame, but in the part frame
/// (turned +90 about X) it ends at (0, -5, -5), inside the stock: judged as a 3-axis move it
/// passes, judged in the part frame it fails.
fn run(name: &str, flags: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program("G0 Z50.\nG0 A90.\nG0 X0 Y-5. Z5.\nG0 Z50.\nG0 A0.\n"));
    run_nc(&nc, flags)
}

/// Run `nc` (already written) with the family's flags plus `flags`.
fn run_nc(nc: &str, flags: &[&str]) -> (Option<i32>, String) {
    let mut args = vec![nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    args.extend_from_slice(flags);
    let o = check(&args);
    (o.status.code(), text(&o))
}

/// A machine-frame program: the A0 slot, a clear-out, an index to A90, an approach and a
/// plunge whose holder band (20 mm out along the turned tool, a 40 mm holder) stands over
/// the stock only in the part frame. In machine words the plunge reads Y-5 Z-15: its tip
/// is part (0, 15, -5), and the holder disc rides the part plane Y-5, over full stock.
const HOLDER_PROGRAM: &str = "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\nG0 Z50.\nG0 X0 Y40. Z40.\nG0 A90.\n\
G0 X0 Y25. Z-15.\nG1 Y-5. Z-15. F300.\nM5\nM30\n%\n";

/// A clean program: the A0 slot, then at A90 a plunge and a slot cut at part Y-10, whose
/// holder band rides the part plane Y-30, clear of the stock (part Y-20..20). The retract
/// slides along the turned tool axis (machine Z60, part Y-60), the only retract that
/// clears the stock body of a leaned tool. Every move stays inside the strokes.
const CLEAN_PROGRAM: &str = "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\nG0 Z50.\nG0 X0 Y40. Z40.\nG0 A90.\n\
G0 X-30. Y40. Z10.\nG1 Y-10. F300.\nG1 X30. F600.\nG0 Z60.\nG0 A0.\nG0 Z50.\nM5\nM30\n%\n";

/// The A0 slot, an index to A90, and one rapid to Y350: the program ends there, so the
/// out-of-stroke position is the finding of one line only.
const TRAVEL_PROGRAM: &str = "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n\
G0 X-30. Y0. Z10.\nG0 Z2.\nG1 Z-2. F300.\nG1 X30. F600.\nG0 Z50.\nG0 A90.\nG0 Y350.\nM5\nM30\n%\n";

#[test]
fn check_convicts_an_indexed_rapid_that_the_machine_frame_reads_clean() {
    let (code, out) = run("index-rapid.nc", &["--indexed-a", "+X"]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 14: the rapid runs T1 through material"), "{out}");
    assert!(out.contains("FAIL        stock: line 15: the rapid runs T1 through material"), "{out}");
    assert!(!out.contains("FAIL        holder law"), "{out}");
    assert!(out.contains("indexed A") && out.contains("A90") && out.contains("lines 14-15"), "{out}");
    assert!(!out.contains("stock: line 8"), "the A0 rapid is clear (--indexed-a +X):\n{out}");
}

#[test]
fn check_convicts_an_indexed_holder_band_in_the_part_frame() {
    // The A0 slot and the approach read clean; the plunge's holder band meets the
    // turned stock. An upright probe (the bands read at tip + off over the tip)
    // reads the holder plane high over the stock and passes: the conviction is the
    // part frame's.
    let nc = tmp("index-holder.nc", HOLDER_PROGRAM);
    let (code, out) = run_nc(&nc, &["--indexed-a", "+X"]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        holder law: line 16: the holder of T1 meets material"), "{out}");
    assert!(!out.contains("FAIL        stock"), "the plunge is a cut, not a rapid:\n{out}");
}

#[test]
fn check_judges_a_clean_indexed_program() {
    // Both slots cut, each judged move is clear of the stock, and the indexed moves
    // stay inside the strokes. The fixture law and the machine model do not judge the
    // indexed section, and the A travel and rate stay with #2592: the judge names
    // them, so the run is not a full pass (a check that did not run never reads as
    // one). The A0-only programs keep their full-pass results (exits.rs).
    let nc = tmp("index-clean.nc", CLEAN_PROGRAM);
    let post = super::at("assets/posts/fanuc.cps");
    let mch = super::tree_mch();
    let o = check(&[
        &nc, "--post", &post, "--machine", &mch, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50",
        "--start", "-30,0,100", "--indexed-a", "+X",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    for check in ["post", "stock", "holder law", "fixture law", "machine limits", "machine model"] {
        assert!(out.contains(&format!("PASS        {check}: ")), "{check} must pass:\n{out}");
    }
    assert!(!out.contains("FAIL"), "{out}");
    assert!(out.contains("NOT JUDGED  indexed A: lines 15-18: cut at A90"), "{out}");
    assert!(out.contains("the fixture law and the machine model are not judged"), "{out}");
}

#[test]
fn check_convicts_an_indexed_move_past_the_stroke_by_the_turn_back() {
    // Line 14 rapids to Y350 at A90. The stroke is program-coordinate: the part-frame
    // move (30, -50, 350) turns back to machine Y350, past the stroke -200..200. Read
    // as the part frame alone it would pass (part Z350 is inside the Z stroke), so the
    // finding pins the turn back about X, not only the X pass-through.
    let nc = tmp("index-travel.nc", TRAVEL_PROGRAM);
    let post = super::at("assets/posts/fanuc.cps");
    let mch = super::tree_mch();
    let o = check(&[
        &nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50",
        "--start", "-30,0,100", "--indexed-a", "+X",
    ]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(
        out.contains("FAIL        machine limits: line 14: the move reaches 350.000 in Y, the stroke is -200.000..200.000"),
        "{out}"
    );
    assert_eq!(out.lines().filter(|l| l.starts_with("FAIL ")).count(), 1, "only the travel fails:\n{out}");
}

#[test]
fn check_refuses_an_a_word_without_the_flag_and_names_the_flag() {
    let (code, out) = run("index-none.nc", &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("line 13") && out.contains("--indexed-a"), "{out}");
}

#[test]
fn check_names_an_indexed_section_not_judged_by_the_fixture_law() {
    // A fixture box stands clear of every judged move: the A0 lines pass the fixture
    // law, and the indexed lines are named as not judged by it (the check does not
    // know which fixtures turn with A).
    let nc = tmp("index-fixture.nc", CLEAN_PROGRAM);
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,50", "--start", "-30,0,100", "--indexed-a", "+X", "--fixture", "0,25,-10,40,40,5"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("PASS        fixture law: "), "the A0 lines are still judged:\n{out}");
    assert!(out.contains("NOT JUDGED  indexed A: lines 15-18: cut at A90"), "{out}");
    assert!(out.contains("the fixture law and the machine model are not judged"), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
}

#[test]
fn check_refuses_an_indexed_a_value_that_is_not_x() {
    for bad in ["", "Y", "+Y", "x2", "1,0,0"] {
        let (code, out) = run("index-bad.nc", &["--indexed-a", bad]);
        assert_eq!(code, Some(1), "--indexed-a {bad:?}:\n{out}");
        assert!(out.contains("--indexed-a") && !out.contains("unknown option"), "--indexed-a {bad:?}:\n{out}");
    }
}

#[test]
fn check_help_names_the_indexed_a_flag() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("--indexed-a"), "{out}");
}
