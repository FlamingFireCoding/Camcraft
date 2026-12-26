//! Unit pins of a tangent lead under the post gate's workholding law
//! (#8079 round 7): which boxes, which frame, and what is never proved
//! clear. The whole wiring is pinned by `rotary_flow_lead_beside`.
//! Our own fixtures; no vendor material consulted.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::multiaxis::LeadSteel;
use crate::multiaxis::axis::Axis;
use camcraft_tools::holder_profile::HolderStack;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ball() -> crate::tools::ToolGeom {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t.geom()).expect("catalog ball")
}

fn rot(name: &str, axis: [f64; 3], turns_part: bool) -> AxisLimits {
    AxisLimits { name: name.into(), rotary: true, axis: Some(axis), turns_part: Some(turns_part), ..Default::default() }
}

/// A 3 mm feed along the axis `dir` at 10 mm out along `u`, the tool on `u`.
fn feed(dir: [f64; 3], u: [f64; 3]) -> Toolpath {
    let at = |s: f64| p3(10.0 * u[0] + s * dir[0], 10.0 * u[1] + s * dir[1], 10.0 * u[2] + s * dir[2]);
    Toolpath::new(vec![Move::new(MoveKind::Rapid, at(0.0), at(0.0), None).with_axis(u), Move::new(MoveKind::Feed, at(0.0), at(3.0), Some(100.0)).with_axis(u)])
}

fn gate<'a>(tool: (&'a crate::tools::ToolGeom, &'a HolderStack), steel: (&'a [FixtureBox], &'a [FixtureBox]), dir: [f64; 3]) -> LeadGate<'a> {
    LeadGate {
        tool,
        steel,
        axis: (Some(verify::RotaryAxis { origin: p3(0.0, 0.0, 0.0), dir }), false),
        spindle: None,
        meshes: &[],
        machine: None,
        stamp: (None, 0.05, "Rotary Flow"),
        law: None,
    }
}

#[test]
fn each_box_is_read_where_it_stands_and_the_part_that_strikes_is_named() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let tool = (&geom, &holder);
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    assert!(gate(tool, (&[], &[]), x).law().is_none(), "no workholding, no law");
    // Over +Z and over +Y, 55 to 80 mm out: the holder's height.
    let up = [FixtureBox { min: p3(-20.0, -10.0, 70.0), max: p3(20.0, 10.0, 90.0) }];
    let side = [FixtureBox { min: p3(-20.0, 70.0, -10.0), max: p3(20.0, 90.0, 10.0) }];
    for (steel, u, strikes, what) in [
        ((&up[..], &[][..]), z, true, "a turning box over the tool"),
        ((&up[..], &[][..]), y, false, "a turning box off the pose"),
        ((&[][..], &up[..]), y, true, "a fixed box stands on the spindle side, whatever the station"),
        ((&[][..], &side[..]), y, false, "a fixed box the turned part's radial points at"),
    ] {
        let g = gate(tool, steel, x);
        let why = g.law().expect("workholding").strikes(&feed(x, u), &feed(x, u));
        assert_eq!(why.is_some(), strikes, "{what}: {why:?}");
        assert!(why.is_none_or(|w| w.contains("holder would strike the workholding") && w.contains("by the post gate's own check")), "{what}");
    }
    // Each of these the tool meets with one part alone: the flutes on the
    // feed, the body on the rapid that comes before it.
    let low = |x0: f64, x1: f64| [FixtureBox { min: p3(x0, -1.0, 12.0), max: p3(x1, 1.0, 14.0) }];
    let mut run = feed(x, z);
    run.moves.insert(1, Move::new(MoveKind::Rapid, p3(-12.0, 0.0, 10.0), p3(0.0, 0.0, 10.0), None).with_axis(z));
    run.moves[0] = Move::new(MoveKind::Rapid, p3(-12.0, 0.0, 10.0), p3(-12.0, 0.0, 10.0), None).with_axis(z);
    for (b, part) in [(low(5.0, 7.0), Some("flutes")), (low(-7.0, -6.0), Some("body on a rapid")), (low(7.0, 9.0), None)] {
        let why = gate(tool, (&b, &[]), x).strikes(&run, &run);
        assert_eq!(why.is_some(), part.is_some(), "{part:?}: {why:?}");
        assert!(why.zip(part).is_none_or(|(w, p)| w.contains(&format!("the tool's {p} would strike"))), "{part:?}");
    }
    // The spindle housing over the holder.
    let far = [FixtureBox { min: p3(-20.0, 25.0, 110.0), max: p3(20.0, 60.0, 400.0) }];
    let bare = gate(tool, (&[], &far), x);
    assert_eq!(bare.strikes(&feed(x, z), &feed(x, z)), None);
    let housed = LeadGate { spindle: Some((40.0, 100.0)), ..bare };
    assert!(housed.strikes(&feed(x, z), &feed(x, z)).is_some_and(|w| w.contains("spindle housing")), "{:?}", housed.strikes(&feed(x, z), &feed(x, z)));
}

#[test]
fn fixed_steel_on_stacked_rotaries_is_never_proved_clear_of_a_lead() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let x = [1.0, 0.0, 0.0];
    let far = [FixtureBox { min: p3(900.0, 900.0, 900.0), max: p3(901.0, 901.0, 901.0) }];
    let on = |a: bool, c: bool| ("m".to_owned(), vec![rot("A", x, a), rot("C", [0.0, 0.0, 1.0], c)]);
    let (cradle, split) = (on(true, true), on(false, true));
    let read = |m, steel| LeadGate { machine: Some(m), ..gate((&geom, &holder), steel, x) }.strikes(&feed(x, [0.0, 0.0, 1.0]), &feed(x, [0.0, 0.0, 1.0]));
    assert!(read(&cradle, (&[], &far)).is_some_and(|w| w.contains("stacked rotaries")));
    assert_eq!(read(&cradle, (&far, &[])), None, "what turns with the part is read by the pose alone");
    assert_eq!(read(&split, (&[], &far)), None, "a head and a table do not stack");
}

/// Under the axis a pose reads B -180 or 180 by the sign of a zero alone
/// (#8085). A lone A posts a small turn there the short way; on any other
/// chain the letters run the long way, the tool end over end along the axis.
#[test]
fn a_turn_under_the_axis_is_read_the_way_the_machine_posts_it() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let (s, c) = 2f64.to_radians().sin_cos();
    let (u, w) = ([1e-15, s, -c], [-1e-15, -s, -c]);
    let at = |v: [f64; 3]| p3(0.0, 10.0 * v[1], 10.0 * v[2]);
    let path = Toolpath::new(vec![Move::new(MoveKind::Rapid, at(u), at(u), None).with_axis(u), Move::new(MoveKind::Feed, at(u), at(w), Some(100.0)).with_axis(w)]);
    let beside = [-90.0, 60.0].map(|x| FixtureBox { min: p3(x, -10.0, -20.0), max: p3(x + 30.0, 10.0, 20.0) });
    let long = gate((&geom, &holder), (&[], &beside), [1.0, 0.0, 0.0]);
    let short = LeadGate { axis: (long.axis.0, true), ..long };
    assert_eq!(short.strikes(&path, &path), None, "a lone A turns upright over the axis");
    assert!(long.strikes(&path, &path).is_some(), "end over end the tool meets the steel along the axis");
}

/// On the spindle's C the tool stands on +X and the part turns under it:
/// a fixed box there is struck from any station, which only the C words say.
#[test]
fn on_the_spindle_s_c_fixed_steel_is_read_at_the_station_the_machine_holds() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let z = [0.0, 0.0, 1.0];
    let station = [FixtureBox { min: p3(70.0, -10.0, -20.0), max: p3(90.0, 10.0, 20.0) }];
    let path = feed(z, [0.0, 1.0, 0.0]);
    let line = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    let g = LeadGate { stamp: (Some(line), 0.05, "Rotary Flow"), ..gate((&geom, &holder), (&[], &station), z) };
    assert!(g.strikes(&path, &path).is_some_and(|w| w.contains("holder")), "{:?}", g.strikes(&path, &path));
    // A line that is no spindle's cannot be stamped: never proved clear.
    // With no workholding too: the stamp would refuse the whole op.
    let lying = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(1.0, 0.0, 0.0) };
    let g = LeadGate { stamp: (Some(lying), 0.05, "Rotary Flow"), steel: (&[], &[]), ..g };
    let g = g.law().expect("the C is judged with no workholding");
    assert!(g.strikes(&path, &path).is_some_and(|w| w.contains("the spindle's C cannot hold it")));
}

/// The C words of a lead are unwound as the finished program's are: a
/// station outside the C travel is a whole turn away from one inside it.
#[test]
fn a_station_a_whole_turn_outside_the_c_travel_is_held_by_the_spindle() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let z = [0.0, 0.0, 1.0];
    let line = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    let c = ("m".to_owned(), vec![AxisLimits { travel: Some((0.0, 360.0)), ..rot("C", z, true) }]);
    let g = LeadGate { stamp: (Some(line), 0.05, "Rotary Flow"), machine: Some(&c), ..gate((&geom, &holder), (&[], &[]), z) };
    for y in [1.0, -1.0] {
        let path = feed(z, [0.0, y, 0.0]);
        assert_eq!(g.strikes(&path, &path), None, "the station at Y {y}");
    }
}

fn law(threshold: f64) -> LeadLaw {
    LeadLaw { limits: None, threshold, base: None, barred: Vec::new(), blind: 0 }
}

/// The ruling, in one table: under the threshold a lead may stand only
/// where lead-off stands as near.
#[test]
fn a_lead_is_too_near_only_under_the_threshold_and_nearer_than_lead_off() {
    for (lead, off, threshold, near) in [
        (0.07, Some(1.0), 0.5, true),
        (13.12, Some(14.03), 0.5, false),
        (0.499, Some(1.0), 0.5, true),
        (0.5, Some(1.0), 0.5, false),
        (0.501, Some(1.0), 0.5, false),
        (0.3, Some(0.3), 0.5, false),
        (0.2, Some(0.3), 0.5, true),
        (0.3, Some(0.2), 0.5, false),
        (0.3, None, 0.5, true),
        (0.07, Some(1.0), 0.05, false),
    ] {
        assert_eq!(too_near(lead, off, threshold), near, "{lead} beside {off:?} under {threshold}");
    }
}

#[test]
fn each_part_of_the_tool_is_measured_to_each_fixture_beside_lead_off_s_own_move() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let (x, z) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let to = |reach: f64| {
        let mut p = feed(x, z);
        p.moves[1].to.x = reach;
        p
    };
    // A block 0.3 mm past the shank (R 4) at the lead's far end, X 3.
    let block = [FixtureBox { min: p3(7.3, -10.0, 35.0), max: p3(20.0, 10.0, 45.0) }];
    for steel in [(&block[..], &[][..]), (&[][..], &block[..])] {
        let read = |threshold: f64, on: f64, off: f64| {
            let law = law(threshold);
            LeadGate { law: Some(&law), ..gate((&geom, &holder), steel, x) }.strikes(&to(on), &to(off))
        };
        assert!(read(0.5, 3.0, 1.0).is_some_and(|w| w.contains("within 0.300 mm of the workholding") && w.contains("0.500 mm clearance threshold")));
        assert_eq!(read(0.5, 3.0, 3.0), None, "lead-off stands as near");
        assert!(read(0.5, 3.1, 3.0).is_some(), "nearer than lead-off, which is under the threshold too");
        assert_eq!(read(0.2, 3.0, 1.0), None, "over the threshold in force");
        assert_eq!(read(0.0, 3.0, 1.0), None, "no threshold");
        assert_eq!(read(0.5, 2.0, 1.0), None, "1.3 mm left");
        // The user's threshold, a thousandth to each side of it.
        assert!(read(0.5, 2.801, 1.0).is_some_and(|w| w.contains("within 0.499 mm")), "0.499 mm");
        assert_eq!(read(0.5, 2.799, 1.0), None, "0.501 mm, though lead-off keeps 2.3 mm");
    }
    // The holder and the spindle housing, each alone beside a block 0.3 mm
    // past its own radius at the lead's far end.
    let band = &holder.bands[0];
    for (r, above, housing) in [(band.r, band.above, None), (40.0, holder.top, Some((40.0, 100.0)))] {
        let block = [FixtureBox { min: p3(3.3 + r, -10.0, 15.0 + above), max: p3(20.0 + r, 10.0, 20.0 + above) }];
        for steel in [(&block[..], &[][..]), (&[][..], &block[..])] {
            let law = law(0.5);
            let g = LeadGate { spindle: housing, law: Some(&law), ..gate((&geom, &holder), steel, x) };
            assert!(g.strikes(&to(3.0), &to(1.0)).is_some_and(|w| w.contains("within 0.300 mm")), "R {r}: {:?}", g.strikes(&to(3.0), &to(1.0)));
            assert_eq!(g.strikes(&to(2.0), &to(1.0)), None, "R {r}: 1.3 mm left");
        }
    }
    // On the spindle's C the clearance report measures no fixed steel: the
    // gate's own check reads it, grown by the threshold.
    let line = Axis { origin: p3(0.0, 0.0, 0.0), dir: p3(0.0, 0.0, 1.0) };
    let law = law(0.5);
    let along = feed(z, [0.0, 1.0, 0.0]);
    for (gap, near) in [(0.3, true), (1.0, false)] {
        let station = [FixtureBox { min: p3(35.0, -10.0, 7.0 + gap), max: p3(45.0, 10.0, 20.0) }];
        let g = LeadGate { stamp: (Some(line), 0.05, "Rotary Flow"), law: Some(&law), ..gate((&geom, &holder), (&[], &station), z) };
        assert_eq!(g.strikes(&along, &along).is_some_and(|w| w.contains("near to the workholding")), near, "{gap} mm");
    }
}

/// What the net found on the finished program holds the lead that ends there.
#[test]
fn a_lead_through_a_barred_point_is_held() {
    let geom = ball();
    let holder = HolderStack::cylinder(&geom);
    let (x, z) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let path = feed(x, z);
    for (at, held) in [(p3(3.0, 0.0, 10.0), true), (p3(0.0, 0.0, 10.0), false), (p3(3.0, 0.0, 10.1), false)] {
        let law = LeadLaw { barred: vec![at], ..law(0.5) };
        let g = LeadGate { law: Some(&law), ..gate((&geom, &holder), (&[], &[]), x) };
        assert_eq!(g.law().expect("a law with a barred point alone").strikes(&path, &path).is_some(), held, "{at:?}");
    }
}
