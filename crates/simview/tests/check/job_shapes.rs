//! #2588: the stock check reads the cutter shapes that only a sim job states, the holder
//! segments and the bull corner.
//!
//! Gate map: covers camcraft-simview src/check/job, src/check/stock.rs and src/check/stopped.rs.
//!
//! Provenance: the jobs of `job.rs`; the cone of a tapered holder and the corner circle of a
//! bull nose are textbook geometry.

use camcraft_simview::check::args::{parse, Parsed};

use super::job::{analytic, job, run, tool, Job};

#[test]
fn the_stock_holder_law_reads_the_holder_segments_of_the_job() {
    // The tip runs at Z-30 along the stock face X-40, 6 mm from the tool axis. The holder
    // starts 20 mm over the tip and widens from 8 to 40 mm: judged as its larger diameter
    // (radius 20) it reaches X-26, in the stock, and as its smaller (radius 4) only X-42.
    // No workholding: only the stock check can find it.
    let t1 = tool("1", 4.0, 0.0, r#","stickout_mm":20,"holder":{"segments":[{"height_mm":30,"dia_lower_mm":8,"dia_upper_mm":40}]}"#);
    let stock = analytic("rectangular", [-40.0, -20.0, -40.0, 40.0, 20.0, 0.0]);
    let body = "G21 G90 G17\nG54\nT1 M6\nS8000 M3\nG0 X-46. Y-30. Z10.\nG0 Z-30.\nG1 Y30. F300.\nG0 Z10.\nM30\n";
    let (code, out) = run(&Job { stock, tools: vec![t1], solids: vec![], ..job() }.write(), body, &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        holder law: line 7: the holder of T1 meets material"), "{out}");
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL        stock"), "{out}");
}

#[test]
fn a_stopped_spindle_is_proved_on_the_flat_bottom_of_a_bull_nose_only() {
    // T1 is 10 mm with a 3 mm corner, so its flat bottom has radius 2. It is fed 0.5 mm under
    // the stock top, along the face X-40.
    let t1 = tool("1", 10.0, 3.0, r#","stickout_mm":20"#);
    let dir = Job { tools: vec![t1], solids: vec![], ..job() }.write();
    let body = |x: &str| format!("G21 G90 G17\nG54\nT1 M6\nG0 X{x} Y-35. Z10.\nG0 Z-0.5\nG1 Y35. F300.\nG0 Z10.\nM30\n");
    let judged = |x| run(&dir, &body(x), &["--cell", "0.25"]).1;
    // The face is 1 mm from the axis, under the flat bottom: a proved cut.
    let under = judged("-41.");
    assert!(under.contains("FAIL        spindle: line 6: the spindle is stopped while T1 cuts stock"), "{under}");
    // The face is 4 mm from the axis, where the corner stands 0.76 mm over the tip: only the
    // full radius at the tip would reach the stock.
    let corner = judged("-44.");
    assert!(corner.contains("NOT JUDGED  spindle: line 6: the spindle is stopped and T1 runs within the stock resolution"), "{corner}");
    assert!(!corner.contains("FAIL        spindle") && !corner.contains("PASS        spindle"), "{corner}");
}

/// #2589: the arguments that CamCraft's Simulate button gives to the window binary, which
/// parses them with this parser and no subcommand (`camcraft_app::sim_launch`).
#[test]
fn the_command_line_of_the_simulate_button_is_read_whole() {
    let raw = ["--job", "/tmp/x/job", "--post", "/tmp/x/post/haas.cps", "/tmp/x/nc/op 10.nc"].map(str::to_owned);
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the button's command line is refused") };
    assert_eq!((a.job.as_deref(), a.post.as_deref(), a.program.as_str()), (Some("/tmp/x/job"), Some("/tmp/x/post/haas.cps"), "/tmp/x/nc/op 10.nc"));
    // The word `check` belongs to `camcraft-sim`: here it would be a second program.
    let with_check: Vec<String> = std::iter::once("check".to_owned()).chain(raw).collect();
    assert!(parse(&with_check).is_err());
}

#[test]
fn a_cylinder_stock_along_x_is_judged_as_one_and_a_tilted_axis_is_not_judged() {
    let lying = |axis: &str| analytic("cylindrical", [-30.0, -20.0, -20.0, 30.0, 20.0, 20.0]).replace("[0,0,1]", axis);
    let holder = r#""holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
    let small = tool("1", 6.0, 0.0, &format!(r#","stickout_mm":30,{holder}"#));
    let run_at = |axis: &str, y: f64, z: f64| {
        let job = Job { stock: lying(axis), tools: vec![small.clone()], solids: vec![], ..job() };
        run(&job.write(), &format!("%\nG21\nG90 G54\nT1 M6\nS8000 M3\nG0 X-50. Y{y}. Z50.\nG0 Z{z}.\nG0 X50.\nM30\n%\n"), &[])
    };
    for axis in ["[1,0,0]", "[-1,0,0]"] {
        let (code, out) = run_at(axis, 22.0, -15.0);
        assert!(code == Some(2) && out.contains("FAIL        stock: line 8"), "{out}");
        assert!(out.contains("job stock: cylinder along X in X-30.000..30.000"), "{out}");
        let (_, out) = run_at(axis, 19.0, 19.0);
        assert!(out.contains("PASS        stock: ") && !out.contains("FAIL        stock"), "{out}");
    }
    let (code, out) = run_at("[0.6,0,0.8]", 19.0, 19.0);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  stock: the job's cylinder stock does not state a cyl_axis along X, Y or Z"), "{out}");
}
