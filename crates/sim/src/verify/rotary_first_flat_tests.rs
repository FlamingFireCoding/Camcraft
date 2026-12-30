//! Pins of the proof that a first turn is clear (#10108): a flat and a square
//! bar fill little of the cylinder that holds them.
//!
//! What strikes is asked of points of the tool in the exact box, not of the
//! law. Provenance: our own fixtures; the bars, the poses and the holder are
//! those of issue #10108. The rates are inputs, not those of a machine.

use super::super::super::rotary_geom::Shape;
use super::*;

/// Half the length of each bar, mm.
const HALF: f64 = 25.0;
const RATES: [f64; 3] = [10000.0, 1800.0, 10800.0];

/// A box along X, `w` wide in Y, from `z0` to `z1`.
fn boxed(w: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let at = |k: usize| Point3::new(if k & 1 == 0 { -HALF } else { HALF }, if k & 2 == 0 { -w / 2.0 } else { w / 2.0 }, if k & 4 == 0 { z0 } else { z1 });
    let sides = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    sides.iter().flat_map(|&[a, b, c, d]| [Triangle::new(at(a), at(b), at(c)), Triangle::new(at(a), at(c), at(d))]).collect()
}

/// The ball of radius 3 with a holder of d63 from 100 mm.
fn wide() -> Cutter {
    Cutter { shank_len: 90.0, holder_radius: 31.5, holder_len: 60.0, ..cutter() }
}

/// The first pose `a`, `b`, 3 mm past the end of the bar, at the radius of a
/// clearance 10 mm over its corners.
fn pose_at((w, h): (f64, f64), (a, b, a_outer): (f64, f64, bool)) -> FirstTurn {
    let clear = (w / 2.0).hypot(h / 2.0) + 10.0;
    let mut t = FirstTurn { to: Point3::ZERO, from_z: clear, joints: [a, b], a_outer };
    let n = t.axis(1.0, 1.0);
    let r = clear / n[1].hypot(n[2]);
    t.to = Point3::new(-HALF - 3.0, r * n[1], r * n[2]);
    t.from_z = clear.max(t.to.z);
    t
}

fn law_on((w, h): (f64, f64)) -> FirstTurnLaw {
    let coarse = RotaryLaw { cell: 2.0, ..LAW };
    FirstTurnLaw::new(&AX, (None, None), &boxed(w, -h / 2.0, h / 2.0), &wide(), &coarse).unwrap_or_else(|e| panic!("{e}"))
}

/// The way from the nearest point of the tool to the box at one place, mm.
/// The points are on the skin of each piece, at most 6 mm apart along it.
fn way_to_the_box((w, h): (f64, f64), reach: &Reach, tip: Point3, axis: V3) -> f64 {
    let e1 = unit(cross(axis, if axis[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] })).expect("a side");
    let e2 = cross(axis, e1);
    let mut least = f64::INFINITY;
    for (piece, ..) in shapes(&reach.atoms, tip, axis, 0.0, reach.pilot) {
        let (a, b, r) = piece.ends();
        let run = sub(b, a);
        let rows = (dot(run, run).sqrt() / 6.0).ceil().max(1.0) as usize;
        let radii: &[f64] = if matches!(piece, Shape::Cyl { .. }) { &[0.5, 1.0] } else { &[0.7] };
        for (i, k, part) in (0..=rows).flat_map(|i| (0..24).flat_map(move |k| radii.iter().map(move |p| (i, k, p)))) {
            let (s, c) = (f64::from(k) * std::f64::consts::TAU / 24.0).sin_cos();
            let p = add_s(add_s(add_s(a, run, i as f64 / rows as f64), e1, r * part * c), e2, r * part * s);
            let out = [p[0].abs() - HALF, p[1].abs() - w / 2.0, p[2].abs() - h / 2.0];
            let far = out.map(|v| v.max(0.0));
            least = least.min(if out.iter().all(|v| *v < 0.0) { out.into_iter().fold(f64::NEG_INFINITY, f64::max) } else { dot(far, far).sqrt() });
        }
    }
    least
}

/// The nearest that the tool gets to the box with Z, A and B each at any of
/// `n` + 1 fractions: each order and each ratio of the speeds is in there.
fn nearest(size: (f64, f64), reach: &Reach, t: &FirstTurn, n: usize) -> f64 {
    let at = |k: usize| k as f64 / n as f64;
    let mut least = f64::INFINITY;
    for (z, a, b) in (0..=n).flat_map(|z| (0..=n).flat_map(move |a| (0..=n).map(move |b| (z, a, b)))) {
        let (tip, axis) = t.place([at(z), at(a), at(b)]);
        least = least.min(way_to_the_box(size, reach, tip, axis));
    }
    least
}

/// The turns of the issue, that were refused with one stated rate or none.
#[test]
fn a_right_job_on_a_flat_or_square_bar_is_clear_with_each_rate_left_out() {
    let jobs = [((60.0, 8.0), 82.286, 180.0, 5.0), ((20.0, 100.0), 80.485, 180.0, 15.0), ((50.0, 50.0), 90.0, 90.0, 5.0), ((50.0, 50.0), 80.0, 180.0, 5.0), ((50.0, 50.0), 45.0, 180.0, 1.0)];
    for (size, a, b, least) in jobs {
        let (law, t) = (law_on(size), pose_at(size, (a, b, false)));
        let near = nearest(size, &law.reach, &t, 20);
        assert!(near > least, "{size:?} A{a} B{b}: the tool is {near} mm from the bar");
        for mask in 0..8u8 {
            let ways = turn_ways(travel(&t), [0, 1, 2].map(|k| (mask >> k & 1 == 1).then_some(RATES[k])));
            assert_eq!(law.strikes(&t, &ways), Ok(None), "{size:?} A{a} B{b}, stated {mask:03b}");
            let part = boxed(size.0, -size.1 / 2.0, size.1 / 2.0);
            assert_eq!(FirstTurnLaw::stays_out(&t, &ways, &AX, (None, None), &part, &wide(), &LAW), Some(true), "{size:?} A{a} B{b}, stated {mask:03b}: no field is built");
        }
    }
}

/// A sweep of poses in the two nests. Where one place of the axes strikes, the
/// turn is held. A turn that was read to its end keeps its verdict. One that
/// was refused is clear only where no place strikes.
#[test]
fn no_strike_on_a_flat_bar_is_proven_clear() {
    let (mut struck, mut freed, mut same) = (0, 0, 0);
    for size in [(60.0, 8.0), (20.0, 100.0), (50.0, 50.0)] {
        let law = law_on(size);
        let before = FirstTurnLaw { reach: Reach { hull: None, ..law_on(size).reach }, ..law_on(size) };
        let poses = [-100.0, -80.0, -45.0, 20.0, 65.0, 82.0, 110.0].into_iter().flat_map(|a| [0.0, 90.0, 180.0].map(|b| (a, b)));
        for (a, b, a_outer) in poses.flat_map(|(a, b)| [false, true].map(|outer| (a, b, outer))) {
            let t = pose_at(size, (a, b, a_outer));
            let off = t.to.y.hypot(t.to.z);
            if off.is_nan() || off > 300.0 {
                continue; // a tool along the bar has no such pose
            }
            let ways = turn_ways(travel(&t), [None; 3]);
            let (is, near) = (law.strikes(&t, &ways), nearest(size, &law.reach, &t, 10));
            let what = format!("{size:?} A{a} B{b}, A outside {a_outer}: {near} mm, {is:?}");
            // The law reads a place in 1 mm, and lets 0.1 mm go.
            assert!(near > -1.1 || is != Ok(None), "a strike is free: {what}");
            assert!(near > 0.0 || !law.reach.proven(&t, &[None; 3], MOST_PLACES), "a strike is proven clear: {what}");
            struck += usize::from(near <= -1.1);
            match before.strikes(&t, &ways) {
                Err(_) if is == Ok(None) => {
                    assert!(near > 0.0, "{what}");
                    freed += 1;
                }
                was => {
                    assert_eq!(is, was, "{what}");
                    same += 1;
                }
            }
        }
    }
    assert!(struck > 20 && freed > 5 && same > 20, "struck {struck}, freed {freed}, the same {same}");
}

/// Two stated axes go together, and the third is at any place.
#[test]
fn two_stated_rates_are_proven_only_where_no_place_strikes() {
    let size = (50.0, 50.0);
    let law = law_on(size);
    let (mut clear, mut struck) = (0, 0);
    for (a, b) in [30.0, 75.0, 90.0, 150.0].into_iter().flat_map(|a| [90.0, 180.0].map(|b| (a, b))) {
        let t = pose_at(size, (a, b, false));
        for k in 0..3 {
            let mut rates = RATES.map(Some);
            rates[k] = None;
            let Some(TurnWay::Within(times)) = turn_ways(travel(&t), rates).pop() else { panic!("the places are read last") };
            let last = times.iter().flatten().copied().fold(0.0, f64::max);
            let mut near = f64::INFINITY;
            for (i, j) in (0..=40).flat_map(|i| (0..=40).map(move |j| (f64::from(i) / 40.0, f64::from(j) / 40.0))) {
                let (tip, axis) = t.place(times.map(|own| own.map_or(i, |own| (j * last / own).min(1.0))));
                near = near.min(way_to_the_box(size, &law.reach, tip, axis));
            }
            let proven = law.reach.proven(&t, &times, MOST_PLACES);
            assert!(near > 0.0 || !proven, "A{a} B{b}, axis {k} not stated: {near} mm");
            clear += usize::from(proven);
            struck += usize::from(near < 0.0);
        }
    }
    assert!(clear > 3 && struck > 3, "clear {clear}, struck {struck}");
}

/// The field reads the place between the line of the work and its skin as
/// metal. The planes do not free a tool there: it is held, as before.
#[test]
fn a_tool_between_the_work_and_its_line_is_held() {
    let law = FirstTurnLaw::new(&AX, (None, None), &boxed(20.0, -40.0, -30.0), &cutter(), &LAW).unwrap_or_else(|e| panic!("{e}"));
    let t = FirstTurn { to: Point3::new(0.0, 0.0, -20.0), from_z: 30.0, joints: [0.0, 0.0], a_outer: true };
    assert!(matches!(law.strikes(&t, &[TurnWay::Stops(vec![[1.0; 3]])]), Ok(Some(_))));
}

/// The planes see a flat end of the holder as flat, and the tip of the tool
/// goes down no farther than the plane lets it.
#[test]
fn a_piece_is_clear_only_after_the_whole_of_its_move() {
    let ends = [[-HALF, 0.0, 0.0], [HALF, 0.0, 0.0]];
    let hull = Hull::of(ends, [1.0, 0.0, 0.0], (None, None), &boxed(20.0, -10.0, 10.0)).expect("planes");
    let up = [0.0, 0.0, 1.0];
    let (tip, disc) = (Point3::new(0.0, 0.0, 15.0), Shape::Cyl { p0: [0.0, 0.0, 15.0], ax: up, len: 50.0, r: 30.0 });
    let ball = Shape::Sph { c: [0.0, 0.0, 15.0], r: 3.0 };
    assert!(hull.clears(&disc, tip, 4.9, 0.0) && !hull.clears(&disc, tip, 5.1, 0.0));
    assert!(hull.clears(&ball, tip, 1.9, 0.0) && !hull.clears(&ball, tip, 2.1, 0.0));
    // The far rim is 58.3 mm from the tip, and the far side of the ball 3 mm.
    assert!(hull.clears(&disc, tip, 0.0, 4.9 / 58.31) && !hull.clears(&disc, tip, 0.0, 5.1 / 58.31));
    assert!(hull.clears(&ball, tip, 0.0, 1.9 / 3.0) && !hull.clears(&ball, tip, 0.0, 2.1 / 3.0));
    assert!(hull.clears(&disc, tip, 2.4, 2.4 / 58.31) && !hull.clears(&disc, tip, 2.6, 2.6 / 58.31));
}

/// Parts that are left when the count is used up are not clear.
#[test]
fn a_proof_that_is_not_done_is_no_proof() {
    let size = (60.0, 8.0);
    let (law, t) = (law_on(size), pose_at(size, (82.286, 180.0, false)));
    assert!(law.reach.proven(&t, &[None; 3], MOST_PLACES));
    assert!(!law.reach.proven(&t, &[None; 3], 100));
}

/// The field is asked only for places that no plane clears: it is the slow
/// part of a turn that is not proven.
#[test]
fn a_place_in_front_of_a_plane_is_not_looked_up() {
    let size = (100.0, 100.0);
    let (law, t) = (law_on(size), pose_at(size, (80.0, 180.0, false)));
    let bare = Reach { hull: None, ..law_on(size).reach };
    let mut spared = 0;
    for way in turn_ways(travel(&t), [None; 3]) {
        let _ = law.reach.read(&t, &way, &mut |tip, axis| {
            assert!(!law.reach.apart(tip, axis), "{way:?}: {tip:?} {axis:?}");
            false
        });
        let _ = bare.read(&t, &way, &mut |tip, axis| {
            spared += usize::from(law.reach.apart(tip, axis));
            false
        });
    }
    assert!(spared > 0, "the turn goes through the empty part of the cylinder");
}

/// Z goes down along the side of the bar: that way does not go to the plane.
#[test]
fn a_piece_beside_the_bar_can_go_down() {
    let hull = Hull::of([[-HALF, 0.0, 0.0], [HALF, 0.0, 0.0]], [1.0, 0.0, 0.0], (None, None), &boxed(20.0, -10.0, 10.0)).expect("planes");
    let ball = |y: f64| Shape::Sph { c: [0.0, y, 0.0], r: 3.0 };
    assert!(hull.clears(&ball(15.0), Point3::new(0.0, 15.0, 0.0), 50.0, 0.0));
    assert!(!hull.clears(&ball(12.9), Point3::new(0.0, 12.9, 0.0), 50.0, 0.0));
}

/// The mesh of a declared round is inside it (#9852). A ball that is 0.1 mm in
/// the round is outside the planes of the mesh alone.
#[test]
fn the_planes_have_the_true_round_behind_them() {
    let mut mesh = bar(60.0);
    for k in 0..32 {
        let (rim, next) = (mesh[2 * k], mesh[2 * k + 1]);
        mesh.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), rim.b, rim.a));
        mesh.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), next.c, next.b));
    }
    let round = RoundBar::of(&mesh).expect("a round bar");
    let (s, c) = 40f64.to_radians().sin_cos();
    let at = [0.0, -62.9 * c, -62.9 * s];
    let clears = |round| {
        let hull = Hull::of([[-16.0, 0.0, 0.0], [16.0, 0.0, 0.0]], [1.0, 0.0, 0.0], (Some(&mesh), round), &[]).expect("planes");
        hull.clears(&Shape::Sph { c: at, r: 3.0 }, Point3::new(at[0], at[1], at[2]), 0.0, 0.0)
    };
    assert_eq!([clears(None), clears(Some(round))], [true, false]);
}

/// The tool stands beside the work, lies over it half way and goes down into it
/// after that. The middle of the turn is clear, and the turn is not: with B and
/// with A.
#[test]
fn a_turn_that_is_clear_at_its_middle_is_not_proven() {
    let law = |dir| {
        let ax = RotaryAxis { origin: Point3::ZERO, dir };
        FirstTurnLaw::new(&ax, (None, None), &boxed(2.0 * HALF, -10.0, 10.0), &Cutter { shank_len: 90.0, ..cutter() }, &LAW).unwrap_or_else(|e| panic!("{e}"))
    };
    let b = FirstTurn { to: Point3::new(-60.0, 0.0, 30.0), from_z: 30.0, joints: [0.0, 180.0], a_outer: true };
    let a = FirstTurn { to: Point3::new(0.0, 60.0, 30.0), joints: [180.0, 0.0], ..b };
    for (t, dir) in [(b, [1.0, 0.0, 0.0]), (a, [0.0, 1.0, 0.0])] {
        let law = law(dir);
        let (tip, axis) = t.place([1.0, 0.5, 0.5]);
        assert!(law.reach.apart(tip, axis), "{t:?}: clear at its middle");
        assert!(!law.reach.proven(&t, &[None; 3], MOST_PLACES), "{t:?}");
        assert!(matches!(law.strikes(&t, &turn_ways(travel(&t), [None; 3])), Ok(Some(_))), "{t:?}");
    }
}
