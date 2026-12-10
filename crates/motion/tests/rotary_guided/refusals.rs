//! Every refusal of Rotary Guided (#6461), each by its own words: the
//! guides, the lead and agreement limits, the tool and numbers the
//! shared Rotary Flow checks read in this kind's name, the pass cap,
//! the equator contact, and the tilted pose.

use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, rotary_guided};
use camcraft_motion::tools::ToolKind;

use super::parts::*;

fn straight(v0: f64, v1: f64) -> Vec<Point3> {
    vec![gp(12.0, 0.3, v0), gp(12.0, 0.3, v1)]
}

#[test]
fn no_guide_is_refused() {
    let tool = ball(4.0);
    let e = refusal(&[], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided needs at least one picked guide chain; got 0"), "{e}");
}

#[test]
fn a_guide_on_the_axis_line_is_refused() {
    let tool = ball(4.0);
    let g = vec![gp(12.0, 0.0, 2.0), p3(0.0, 0.0, 20.0), gp(12.0, 0.0, 38.0)];
    let e = refusal(&[g], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided: guide chain 1 point 2 stands on the rotation axis line"), "{e}");
}

#[test]
fn a_guide_shorter_than_a_ball_diameter_along_the_axis_is_refused() {
    let tool = ball(4.0);
    let e = refusal(&[straight(10.0, 13.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 spans 3.000 mm along the axis, less than one ball diameter (4.000 mm)"), "{e}");
}

#[test]
fn a_guide_that_turns_back_along_the_axis_is_refused() {
    let tool = ball(4.0);
    let g = vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.5, 20.0), gp(12.0, 1.0, 10.0)];
    let e = refusal(&[g], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 turns back along the axis at point 3"), "{e}");
}

#[test]
fn a_guide_steeper_than_the_lead_limit_is_refused_naming_rotary_contour() {
    let tool = ball(4.0);
    // A 10 mm lead at R 12: under 2 pi 12 / tan 80 = 13.295 mm.
    let e = refusal(&[helix(12.0, 10.0, 5.0, 35.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chain 1 turns too steeply"), "{e}");
    assert!(e.contains("10.000 mm lead is shorter than the 13.295 mm limit"), "{e}");
    assert!(e.contains("R 12.000 mm"), "{e}");
    assert!(e.contains("use Rotary Contour"), "{e}");
    // A stated limit under the guide's lead lets it through.
    let mut p = params(&tool, Some(3.0));
    p.min_lead = Some(9.0);
    assert!(plan(&[helix(12.0, 10.0, 5.0, 35.0)], &cylinder(), &p).is_ok());
}

#[test]
fn two_guides_that_disagree_on_the_same_stations_are_refused() {
    let tool = ball(4.0);
    let a = helix(12.0, 40.0, 5.0, 25.0);
    let b = helix(12.0, -40.0, 15.0, 35.0);
    let e = refusal(&[a, b], &cylinder(), &params(&tool, None));
    assert!(e.contains("guide chains 1 and 2 disagree at axial station"), "{e}");
    assert!(e.contains("40.000 mm lead, right hand against a 40.000 mm lead, left hand"), "{e}");
}

#[test]
fn a_tool_that_is_not_a_ball_is_refused_in_this_kinds_name() {
    let mut tool = ball(4.0);
    tool.kind = ToolKind::EndMill;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &params(&tool, None));
    assert!(e.contains("Rotary Guided cuts with a ball-nose tool"), "{e}");
}

#[test]
fn the_shared_number_and_reach_checks_speak_this_kinds_name() {
    let tool = ball(4.0);
    let mut p = params(&tool, None);
    p.tolerance = 0.0;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("Rotary Guided needs a positive finite tolerance"), "{e}");
    let mut p = params(&tool, None);
    p.clearance = 11.0;
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("Rotary Guided reads its clearance height as a ball-center radius"), "{e}");
}

#[test]
fn a_stepover_that_asks_for_too_many_passes_is_refused() {
    let tool = ball(4.0);
    let mut p = params(&tool, Some(1.0));
    p.max_passes = Some(20);
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("the 1.000 mm stepover asks for more than 20 passes around the part"), "{e}");
}

/// A bar of radius 10 with an axial keyway: parallel walls `w` either
/// side of the +x radial, its floor at x = 7, from station 0 to 30.
fn keyway(w: f64) -> Vec<Triangle> {
    let xw = (100.0 - w * w).sqrt();
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut t = Vec::new();
    t.extend(quad(p3(7.0, -w, 0.0), p3(7.0, w, 0.0), p3(7.0, w, 30.0), p3(7.0, -w, 30.0)));
    for s in [-w, w] {
        t.extend(quad(p3(7.0, s, 0.0), p3(xw, s, 0.0), p3(xw, s, 30.0), p3(7.0, s, 30.0)));
    }
    let a0 = w.atan2(xw);
    let n = 60;
    for k in 0..n {
        let (a, b) = (a0 + (TAU - 2.0 * a0) * k as f64 / n as f64, a0 + (TAU - 2.0 * a0) * (k + 1) as f64 / n as f64);
        t.extend(quad(gp(10.0, a, 0.0), gp(10.0, b, 0.0), gp(10.0, b, 30.0), gp(10.0, a, 30.0)));
    }
    t
}

#[test]
fn a_contact_at_the_balls_equator_is_refused() {
    // The pass runs down the keyway's middle: each wall stands one
    // ball radius plus one and a half chord margins (0.01) beside the
    // ball - inside the touch band, on its equator.
    let tool = ball(4.0);
    let facets = keyway(2.0 + 0.015);
    let g = vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.0, 28.0)];
    let e = refusal(&[g], &facets, &params(&tool, Some(1.0)));
    assert!(e.contains("Rotary Guided: pass 1 touches the part at or above the ball's equator"), "{e}");
    assert!(e.contains("cut by the ball's side or the shank"), "{e}");
}

#[test]
fn a_tilted_tool_axis_is_refused() {
    let tool = ball(4.0);
    let c = AxisControl { lead_deg: 5.0, ..AxisControl::default() };
    let e = rotary_guided(&[straight(2.0, 38.0)], &cylinder(), &stated_axis(), &params(&tool, None), &c)
        .expect_err("a lead is refused")
        .to_string();
    assert!(e.contains("Rotary Guided poses the tool on the radial only"), "{e}");
}

#[test]
fn a_window_that_misses_the_model_is_refused() {
    let tool = ball(4.0);
    let mut p = params(&tool, None);
    p.window = Some((50.0, 60.0));
    let e = refusal(&[straight(2.0, 38.0)], &cylinder(), &p);
    assert!(e.contains("the axial window misses the model"), "{e}");
}
