//! #8072: the place where a stock to leave keeps the ball off ground that
//! the tool fits. Self-made parts: slots of stated width, a round groove, a
//! V groove and square steps, all along Y. Provenance: our own tests.

use super::super::{parallel, GapLink};
use super::*;
use crate::cl::Move;

const R: f64 = 3.0;

fn fp() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.4),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 0.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

/// The section `(x, z)` drawn along Y, from -12 to 12: the part's top side.
fn along_y(section: &[(f64, f64)]) -> Vec<Triangle> {
    section
        .windows(2)
        .flat_map(|w| {
            let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
            let (a, b, c, d) = (p(w[0], -12.0), p(w[1], -12.0), p(w[1], 12.0), p(w[0], 12.0));
            [Triangle::new(a, b, c), Triangle::new(a, c, d)]
        })
        .collect()
}

/// A plate at z 10 with a slot `w` wide and 6 deep about x 0.
fn slot(w: f64) -> Vec<Triangle> {
    let h = w * 0.5;
    along_y(&[(-14.0, 10.0), (-h, 10.0), (-h, 4.0), (h, 4.0), (h, 10.0), (14.0, 10.0)])
}

/// The plate with a round groove of radius `rho`, its axis in the top plane.
fn groove(rho: f64) -> Vec<Triangle> {
    let mut s = vec![(-14.0, 10.0)];
    s.extend((0..=48).map(|k| (f64::from(k) / 48.0 - 1.0) * std::f64::consts::PI).map(|a| (rho * a.cos(), 10.0 + rho * a.sin())));
    s.push((14.0, 10.0));
    along_y(&s)
}

/// The plate with a V groove 6 deep, its sides `half` degrees off vertical.
fn vee(half: f64) -> Vec<Triangle> {
    let w = 6.0 * half.to_radians().tan();
    along_y(&[(-14.0, 10.0), (-w, 10.0), (0.0, 4.0), (w, 10.0), (14.0, 10.0)])
}

/// The pass of `fp` that leaves `s`, and what is read there.
fn run(part: &[Triangle], fp: &Finish3DParams, s: f64, area: Option<&Region>) -> (Toolpath, Option<TightSpot>) {
    let leave = Leave::of(s).expect("an allowance");
    let path = leave.lift(parallel(part, &leave.plan(fp).expect("plan")).expect("path"));
    let spot = tight_spot(part, &path, fp, leave, area).expect("read");
    (path, spot)
}

fn spot(part: &[Triangle], s: f64) -> Option<TightSpot> {
    run(part, &fp(), s, None).1
}

/// The stock on `q`: the nearest ball centre of any cutting move, less `R`.
fn stock_on(path: &Toolpath, q: Point3) -> f64 {
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + R);
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| m.segments3(1.0e-3))
        .map(|(a, b)| dist(q, nearest_on(q, up(a), up(b))) - R)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_slot_that_takes_the_tool_and_not_its_allowance_is_named() {
    // 6.4 wide: the 6 mm ball fits, with 0.3 around it (6.6) it does not.
    let part = slot(6.4);
    let (path, found) = run(&part, &fp(), 0.3, None);
    let found = found.expect("the slot is named");
    assert!(found.at.x.abs() < 3.2 && (found.at.z - 4.0).abs() < 1e-9, "on the slot's floor: {found:?}");
    assert!((found.kept - stock_on(&path, found.at)).abs() < 1e-9, "{found:?} {}", stock_on(&path, found.at));
    assert!(found.kept > 4.0, "the pass stays over the slot: {found:?}");
    // The same operation with no allowance cleans that very point.
    let clean = stock_on(&run(&part, &Finish3DParams { stepover: Some(0.1), ..fp() }, 0.0, None).0, found.at);
    assert!(clean < 0.05, "{clean}");
    let note = found.note(0.3);
    assert!(note.contains("more than the 0.300 mm stock to leave") && note.contains("Z4.00"), "{note}");
}

#[test]
fn a_slot_that_takes_both_balls_or_neither_is_not_named() {
    // 0.1 around the ball needs 6.2: it goes in.
    assert_eq!(spot(&slot(6.4), 0.1), None);
    // 5.8 is too narrow for the tool itself: another tool's work.
    assert_eq!(spot(&slot(5.8), 0.3), None);
    assert_eq!(spot(&slot(12.0), 0.3), None);
}

#[test]
fn corners_that_no_ball_cleans_are_not_named() {
    let pit = {
        // A square pit, 14 wide and 6 deep: corners of three faces.
        let mut t = slot(14.0);
        for (y, back) in [(-7.0, 1.0), (7.0, -1.0)] {
            let p = |x: f64, z: f64| Point3::new(x, y, z);
            t.extend([Triangle::new(p(-7.0, 4.0), p(7.0 * back, 4.0 + 3.0 - 3.0 * back), p(7.0, 10.0)), Triangle::new(p(-7.0, 4.0), p(7.0, 10.0), p(-7.0, 10.0)), Triangle::new(p(-7.0, 4.0), p(7.0, 4.0), p(7.0, 10.0))]);
        }
        t
    };
    for s in [0.1, 0.3, 1.0] {
        let step = along_y(&[(-14.0, 4.0), (0.0, 4.0), (0.0, 10.0), (14.0, 10.0)]);
        assert_eq!(spot(&step, s), None, "{s}: the foot of a wall");
        assert_eq!(spot(&pit, s), None, "{s}: a square pit");
        assert_eq!(spot(&vee(45.0), s), None, "{s}: a square V");
    }
    // The bottom of a sharp V keeps stock under each ball: nothing to name.
    assert_eq!(spot(&vee(25.0), 0.3), None);
}

/// Shallow pits tighter than the ball itself: the pass leaves deep stock in
/// them, and it leaves the same with no allowance at all.
#[test]
fn pits_that_the_tool_itself_bridges_are_not_named() {
    let z = |x: f64, y: f64| 7.0 + 1.5 * (1.4 * x).sin() * (1.2 * y).cos();
    let p = |i: i32, j: i32| Point3::new(f64::from(i) * 0.5, f64::from(j) * 0.5, z(f64::from(i) * 0.5, f64::from(j) * 0.5));
    let part: Vec<Triangle> = (-20..20)
        .flat_map(|i| (-20..20).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (path, found) = run(&part, &fp(), 0.1, None);
    let deepest = (-20..20).flat_map(|i| (-20..20).map(move |j| (i, j))).map(|(i, j)| stock_on(&path, p(i, j))).fold(0.0, f64::max);
    assert!(deepest > 0.5, "the pass bridges the pits: {deepest}");
    assert_eq!(found, None);
}

/// The Waterline pattern cuts walls: a floor beside a wall that it leaves
/// uncut is its own doing, a slot that it cannot enter is the allowance's.
#[test]
fn a_pattern_answers_for_the_ground_it_cuts() {
    let fp = Finish3DParams { pattern: FinishPattern::Waterline, stepover: None, ..fp() };
    let read = |part: &[Triangle]| {
        let leave = Leave::of(0.3).expect("an allowance");
        let path = leave.lift(super::super::waterline(part, &leave.plan(&fp).expect("plan")).expect("path"));
        tight_spot(part, &path, &fp, leave, None).expect("read")
    };
    assert_eq!(read(&slot(14.0)), None, "the floor of a wide slot");
    let found = read(&slot(6.4)).expect("the walls of the narrow slot");
    assert!((found.at.x.abs() - 3.2).abs() < 1e-3, "on a wall: {found:?}");
}

#[test]
fn a_round_groove_between_the_two_balls_is_named() {
    let found = spot(&groove(3.1), 0.3).expect("3.1 lies between 3 and 3.3");
    assert!(found.at.x.abs() < 3.1 && found.kept > 0.6, "{found:?}");
    assert_eq!(spot(&groove(4.0), 0.3), None, "the grown ball fits");
}

#[test]
fn a_slot_outside_the_area_or_the_depths_is_not_named() {
    let part = slot(6.4);
    let rect = |x0: f64, x1: f64| {
        let corners = [(x0, -10.0), (x1, -10.0), (x1, 10.0), (x0, 10.0)].map(|(x, y)| Point2::new(x, y));
        Region::new(vec![crate::geo2d::Loop::new(corners.to_vec()).expect("loop")]).expect("rect")
    };
    assert!(run(&part, &fp(), 0.3, Some(&rect(-10.0, 10.0))).1.is_some());
    assert_eq!(run(&part, &fp(), 0.3, Some(&rect(6.0, 10.0))).1, None, "the tool centre may not stand over the slot");
    let shallow = Finish3DParams { bottom_z: 9.5, ..fp() };
    let named = run(&part, &shallow, 0.3, None).1;
    assert!(named.is_none_or(|t| t.at.z >= 9.0), "the bottom holds the tool itself up: {named:?}");
}

#[test]
fn no_allowance_and_a_pattern_of_chosen_ground_read_nothing() {
    let part = slot(6.4);
    assert_eq!(spot(&part, 0.0), None);
    let leave = Leave::of(0.3).expect("an allowance");
    let path = run(&part, &fp(), 0.3, None).0;
    for (pattern, reads) in [
        (FinishPattern::Flat, false),
        (FinishPattern::Pencil, false),
        (FinishPattern::Corner, false),
        (FinishPattern::Project, false),
        (FinishPattern::Waterline, true),
        (FinishPattern::Scallop, true),
    ] {
        let found = tight_spot(&part, &path, &Finish3DParams { pattern, ..fp() }, leave, None).expect("read");
        assert_eq!(found.is_some(), reads, "{pattern:?}");
    }
}

#[test]
fn a_path_with_no_cut_reads_nothing() {
    let leave = Leave::of(0.3).expect("an allowance");
    assert_eq!(tight_spot(&slot(6.4), &Toolpath::new(Vec::new()), &fp(), leave, None).expect("read"), None);
}

/// One cut along the middle of a slot that the grown ball does not enter.
/// What counts is the stock on the points that the tool touches, not the
/// stock of the columns beside them.
#[test]
fn the_path_answers_at_the_points_that_the_tool_touches() {
    let part = slot(6.9);
    let leave = Leave::of(0.5).expect("an allowance");
    let read = |z: f64| {
        let at = |y: f64| Point3::new(0.0, y, z);
        let path = Toolpath::new(vec![Move::new(MoveKind::Feed, at(-12.0), at(12.0), Some(1000.0))]);
        tight_spot(&part, &path, &fp(), leave, None).expect("read")
    };
    let high = read(6.0).expect("a cut 2 mm over the floor");
    assert!((high.at.z - 4.0).abs() < 1e-9 && high.kept > 1.9, "{high:?}");
    // On the floor: the edges of the floor keep more than 1 mm, and the
    // points that the tool touches keep less than the allowance.
    assert_eq!(read(4.0), None);
}

/// The sides of a steep V are cut by the wall rings only.
#[test]
fn steep_ground_with_no_wall_rings_is_not_named() {
    let read = |waterlines: bool| run(&vee(30.0), &Finish3DParams { waterlines, ..fp() }, 1.0, None).1;
    assert!(read(true).is_some());
    assert_eq!(read(false), None);
}
