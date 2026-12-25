//! #8079: the workholding within a tangent arc or line lead's reach.

use super::{Near, Stance, steel_near, steel_past, steel_window, upright_reach};
use crate::geometry::Point3;
use crate::multiaxis::RotaryLead;
use crate::multiaxis::axis::Axis;
use crate::multiaxis::rotary_lead::reach::{End, Reach};

/// Round 3's blocker: tagged workholding within a lead's reach past a
/// model end holds that end - strict, named - though no stock is stated
/// past it; steel beyond the reach, along or out from the axis, does not.
#[test]
fn steel_within_a_lead_s_reach_past_an_end_holds_it() {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    // A chuck 3.5 mm past the low end at -16, about the axis.
    let chuck = [(Point3::new(-60.0, -14.0, -14.0), Point3::new(-19.5, 14.0, 14.0))];
    let reach = (6.0, 60.0);
    assert!(steel_past(&ax, &chuck, -16.0, -1.0, reach), "the chuck past the low end");
    assert!(!steel_past(&ax, &chuck, 16.0, 1.0, reach), "nothing past the high end");
    assert!(!steel_past(&ax, &chuck, -16.0, -1.0, (3.0, 60.0)), "beyond the axial reach");
    // A table far under the axis, along the whole part: out of reach.
    let table = [(Point3::new(-500.0, -200.0, -400.0), Point3::new(500.0, 200.0, -90.0))];
    assert!(!steel_past(&ax, &table, -16.0, -1.0, reach), "a table 90 mm under the axis");
    assert!(steel_past(&ax, &table, -16.0, -1.0, (6.0, 90.5)), "within the radial reach");
    // A box off the axis's line in a tilted frame: read along the axis.
    let tilted = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(0.0, 0.6, 0.8) };
    let jaw = [(Point3::new(-2.0, 13.0, 17.0), Point3::new(2.0, 14.0, 18.0))];
    assert!(steel_past(&tilted, &jaw, 20.0, 1.0, (4.0, 2.0)), "the jaw about station 22");
    assert!(!steel_past(&tilted, &jaw, 30.0, 1.0, (4.0, 2.0)), "short of the high end at 30");
    let held = Reach::stated((-16.0, 16.0), (-16.0, 16.0), None, (true, false));
    assert_eq!((held.lo.1, held.hi.1), (End::Steel, End::Free));
    let arc = RotaryLead::TangentArc { radius: 1.0 };
    let e = held.holds(arc, 2.0, [-16.5]).unwrap_err();
    for want in ["0.500 mm past the model's end, where workholding (a tagged fixture or the machine table) stands within a lead's reach past it at -16.000 mm", "a lead stays within the part's axial ends"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    assert!(held.holds(arc, 2.0, [16.5]).is_ok(), "the free high end still lets the half circle's reach");
    // A stated stock past the end reads as held first; a window first of all.
    assert_eq!(Reach::stated((-16.0, 16.0), (-16.0, 16.0), Some((-30.0, 16.0)), (true, false)).lo.1, End::Held);
    assert_eq!(Reach::stated((-16.0, 16.0), (-10.0, 16.0), None, (true, false)).lo.1, End::Window);
}

/// A ball R 2 on a shank R 3 (flute 10, shank 20) in a holder R 10, 30
/// long: its widest radius is 10, its top 60 mm over the tip.
pub(in crate::multiaxis) fn stack_tool() -> crate::tools::Tool {
    let mut t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    (t.diameter, t.shank_d, t.holder_d, t.flute_len, t.shank_len, t.holder_len) = (4.0, 6.0, 20.0, 10.0, 20.0, 30.0);
    t
}

/// Round 4 (S3): the steel window's every term, pinned by a chuck and a
/// plate just inside and just outside it. Hop R 14, plunge from R 20,
/// model -16..16 along X: axially `0.5 * 14 + 10 = 17` past the end, out
/// from the axis `hypot(20 + 60, 10) = 80.623`; with the spindle housing
/// (R 40, its top 120 over the tip) `7 + 40 = 47` and `hypot(140, 40)`;
/// a 5 mm shift stands the body `hypot(80, 15)` out.
#[test]
fn the_steel_window_is_half_the_hop_plus_the_widest_band_along_and_the_whole_stack_out() {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let t = stack_tool();
    let ends = |steel: &[(Point3, Point3, bool)], stack: Option<(f64, f64)>, shift: f64| steel_near(&ax, steel, (-16.0, 16.0), (14.0, 20.0), &t, Stance { stack, shift, ..Stance::default() }).ends.0;
    let chuck = |face: f64| [(Point3::new(-200.0, -14.0, -14.0), Point3::new(face, 14.0, 14.0), false)];
    let plate = |top: f64| [(Point3::new(-20.0, -50.0, -400.0), Point3::new(-16.5, 50.0, top), false)];
    // Along the axis: half the hop plus the widest radius (MW, MA).
    assert!(ends(&chuck(-16.0 - 17.0 + 0.01), None, 0.0), "a chuck 0.01 inside the axial window");
    assert!(!ends(&chuck(-16.0 - 17.0 - 0.01), None, 0.0), "a chuck 0.01 beyond it");
    // Out from the axis: the plunge cylinder plus the whole tool (MR).
    let out = 80.0_f64.hypot(10.0);
    assert!(ends(&plate(-out + 0.01), None, 0.0), "a plate 0.01 inside the radial window");
    assert!(!ends(&plate(-out - 0.01), None, 0.0), "a plate 0.01 beyond it");
    // The lateral shift stands the body farther out.
    let shifted = 80.0_f64.hypot(15.0);
    assert!(ends(&plate(-shifted + 0.01), None, 5.0) && !ends(&plate(-shifted - 0.01), None, 5.0), "the shift's window");
    // Round 4 (B1): the spindle housing the gate sweeps widens both terms.
    let housing = Some((40.0, 120.0));
    assert!(ends(&chuck(-16.0 - 47.0 + 0.01), housing, 0.0), "a chuck 0.01 inside the housing's axial reach");
    assert!(!ends(&chuck(-16.0 - 47.0 - 0.01), housing, 0.0), "a chuck 0.01 beyond it");
    let tall = 140.0_f64.hypot(40.0);
    assert!(ends(&plate(-tall + 0.01), housing, 0.0) && !ends(&plate(-tall - 0.01), housing, 0.0), "the housing's radial reach");
    // A stack narrower and shorter than the tool reads the tool.
    assert!(ends(&chuck(-16.0 - 17.0 + 0.01), Some((1.0, 1.0)), 0.0) && ends(&plate(-out + 0.01), Some((1.0, 1.0)), 0.0));
}

/// Round 4 (S3, MS): the gap from the axis to a box is read at its least
/// over the window, not only at the window's ends or its middle (round
/// 5's N2, MS2). Along the diagonal axis the box spans stations 4.24 to
/// 26.16; its nearest, 5 mm off, are 8.49 to 9.90, about a quarter in.
/// The ends stand 5.83 and 12.54 off, the middle 6.25.
#[test]
fn the_steel_gap_is_read_at_its_least_inside_the_window() {
    let h = 0.5_f64.sqrt();
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(h, 0.0, h) };
    let plate = [(Point3::new(6.0, 5.0, 0.0), Point3::new(7.0, 6.0, 30.0))];
    assert!(steel_past(&ax, &plate, 0.0, 1.0, (40.0, 5.3)), "5 mm off about station 9.2");
    assert!(!steel_past(&ax, &plate, 0.0, 1.0, (40.0, 4.9)), "never nearer than 5 mm");
}

/// Round 5 (S1): a FIXED box is judged by the gate in the machine frame,
/// the tool upright over the axis, so it holds an end only where the
/// stack's sweep reaches it: no lower than `r + wide + lead + g` under the
/// axis and no farther than `wide + |shift| + lead + g` beside it. With the
/// housing (R 40, top 120): `s = 0.5 / 120`, `grow = 0.5 + 120 s + 0.1`,
/// and `g = grow + (hypot(140, 40) + 40 + grow) s`. The same box turning
/// holds; so does a fixed one on an axis that is not level, which the gate
/// reads as turning.
#[test]
fn a_fixed_box_holds_an_end_only_where_the_upright_stack_reaches_it() {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let t = stack_tool();
    let housing = Some((40.0, 120.0));
    let s = 0.5 / 120.0;
    let grow = 0.5 + 120.0 * s + 0.1;
    let g = grow + (140.0_f64.hypot(40.0) + 40.0 + grow) * s;
    let reach = |shift, lead, tilt_deg| upright_reach((14.0, 20.0), &t, Stance { stack: housing, shift, lead, tilt_deg });
    let (down, side) = reach(0.0, 0.0, 0.0);
    assert!((down - (2.0 + 40.0 + g)).abs() < 1e-9 && (side - (40.0 + g)).abs() < 1e-9, "{down} {side}");
    assert!((reach(5.0, 0.0, 0.0).1 - side - 5.0).abs() < 0.05, "the shift stands it across");
    // Round 6: the lead's own size, along a pass that turns about the axis
    // or in, and a lean about the axis of a centre at the clearance R 20.
    let sized = reach(0.0, 6.0, 0.0);
    assert!((sized.0 - down - 6.0).abs() < 0.05 && (sized.1 - side - 6.0).abs() < 0.05, "a 6 mm lead: {sized:?}");
    let leaned = reach(0.0, 0.0, 30.0);
    assert!((leaned.1 - side - 10.0).abs() < 0.3 && (leaned.0 - down).abs() < 0.3, "a 30 degree lean about the axis: {leaned:?}");
    let at = |a: &Axis, steel: &[(Point3, Point3, bool)], shift: f64| steel_near(a, steel, (-16.0, 16.0), (14.0, 20.0), &t, Stance { stack: housing, shift, ..Stance::default() }).ends;
    // The table: a box along the whole part, its top under the axis.
    let table = |top: f64, fixed: bool| [(Point3::new(-300.0, -300.0, top - 200.0), Point3::new(300.0, 300.0, top), fixed)];
    assert_eq!(at(&ax, &table(-100.0, true), 0.0), (false, false), "the table 100 mm under the axis: both ends free");
    assert_eq!(at(&ax, &table(-100.0, false), 0.0), (true, true), "the same box turning holds both");
    let stack = steel_near(&ax, &table(-100.0, false), (-16.0, 16.0), (14.0, 20.0), &t, Stance { stack: housing, ..Stance::default() }).stack;
    assert_eq!(stack, (40.0, 120.0), "the stack a lead is read with is the housing's");
    assert_eq!(at(&ax, &table(-down + 0.01, true), 0.0), (true, true), "0.01 inside the stack's reach under the axis");
    assert_eq!(at(&ax, &table(-down - 0.01, true), 0.0), (false, false), "0.01 beyond it");
    // A fixed plate beside the bar's high end, at tool height: held.
    let plate = |y0: f64| [(Point3::new(20.0, y0, -5.0), Point3::new(30.0, y0 + 50.0, 5.0), true)];
    assert_eq!(at(&ax, &plate(-25.0), 0.0), (false, true), "a fixed plate over the high end");
    assert_eq!(at(&ax, &plate(side - 0.01), 0.0), (false, true), "0.01 inside the reach beside the axis");
    assert_eq!(at(&ax, &plate(side + 0.01), 0.0), (false, false), "0.01 beyond it");
    assert_eq!(at(&ax, &plate(side + 0.01), 5.0), (false, true), "a lateral shift reaches it");
    // An axis that is not level: the gate reads the fixed box as turning.
    let leaning = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(0.999_999, 0.0, 0.001_414) };
    assert_eq!(at(&leaning, &table(-100.0, true), 0.0), (true, true), "read as turning");
    // An axis along Y: across is X.
    let along_y = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(0.0, 1.0, 0.0) };
    let beside = |x0: f64| [(Point3::new(x0, 20.0, -5.0), Point3::new(x0 + 50.0, 30.0, 5.0), true)];
    assert_eq!((at(&along_y, &beside(side - 0.01), 0.0).1, at(&along_y, &beside(side + 0.01), 0.0).1), (true, false));
}

/// Round 6: the window counts the lead's own size across the axis, and a
/// lean carries the stack's top along it. Hop 14, plunge from R 20, the
/// tool R 10 and 60 tall: a 6 mm lead reads `hypot(80, 16)` out; leaned
/// 30 degrees, `7 + 10 + 30 = 47` along and `20 + hypot(60, 10)` out.
#[test]
fn the_steel_window_counts_the_lead_s_size_and_the_lean() {
    let t = stack_tool();
    let at = |lead, tilt_deg| steel_window(14.0, 20.0, &t, Stance { lead, tilt_deg, ..Stance::default() });
    let near = |got: (f64, f64), want: (f64, f64)| assert!((got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9, "{got:?} is not {want:?}");
    near(at(0.0, 0.0), (17.0, 80.0_f64.hypot(10.0)));
    near(at(6.0, 0.0), (17.0, 80.0_f64.hypot(16.0)));
    near(at(0.0, 30.0), (47.0, 20.0 + 60.0_f64.hypot(10.0)));
    near(at(0.0, -30.0), (47.0, 20.0 + 60.0_f64.hypot(10.0)));
}

/// Round 6 (mkinney's pre-read of round 4): past an end workholding
/// stands at, the whole stack - the spindle housing R 40 to 120 over the
/// tip too - stands no farther than at the lead's own join, whatever the
/// rest of the program does. His case: the program's farthest pass leans
/// 9.5 degrees, the lead 10; the holders reach alike, the housing does not.
#[test]
fn beside_workholding_a_lead_s_whole_stack_stands_no_farther_than_at_its_join() {
    let near = Near { ends: (true, false), stack: (40.0, 120.0) };
    let back = Point3::new(-1.0, 0.0, 0.0);
    let pose = |deg: f64| [-deg.to_radians().sin(), 0.0, deg.to_radians().cos()];
    let ahead = |deg: f64| near.ahead(2.0, pose(deg), back);
    let want = 118.0 * 10.0_f64.to_radians().sin() + 40.0 * 10.0_f64.to_radians().cos();
    assert!((ahead(10.0) - want).abs() < 1e-9, "the housing's rim at its top: {}", ahead(10.0));
    assert!((near.ahead(2.0, [0.0, 0.0, 1.0], back) - 40.0).abs() < 1e-12, "upright: its radius");
    assert!((near.ahead(2.0, pose(10.0), Point3::new(1.0, 0.0, 0.0)) - (2.0 * 10.0_f64.to_radians().sin() + 40.0 * 10.0_f64.to_radians().cos())).abs() < 1e-9, "the way it leans from: its foot");
    let reach = Reach::model((0.0, 40.0)).beside(near);
    let line = RotaryLead::TangentLine { length: 1.0 };
    let k = ahead(10.0);
    let join = |v: f64| (v - k, v + k);
    let e = reach.stack_holds(line, [(4.6, k, k)], join(5.0)).unwrap_err();
    for want in ["the 1.000 mm tangent line lead's steel stack reaches", "past the model's end at 0.000 mm, 0.400 mm farther than at its join with the pass", "beside workholding (a tagged fixture or the machine table)"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    assert!(reach.stack_holds(line, [(5.0, k, k), (6.0, k, k)], join(5.0)).is_ok(), "no farther than at the join");
    assert!(reach.stack_holds(line, [(39.0, k, k)], join(35.0)).is_ok(), "nothing stands past the high end");
    assert!(reach.stack_holds(line, [(k + 1.0, k, k)], join(k + 9.0)).is_ok(), "within the end, anywhere");
    assert!(reach.stack_holds(line, [(f64::NAN, k, k)], join(5.0)).is_err(), "a reach that does not read is refused");
    assert!(reach.stack_holds(RotaryLead::Tangential { radius: 1.0 }, [(-9.0, k, k)], join(5.0)).is_ok(), "the half circle keeps main's program");
    // No workholding near either end: not read.
    let clear = Reach::model((0.0, 40.0)).beside(Near { ends: (false, false), ..near });
    assert!(clear.near.is_none() && clear.stack_holds(line, [(-9.0, k, k)], join(5.0)).is_ok());
}
