//! Pins of the #9241 bound on a ring arc's depth past the wall. Each
//! bound is pinned by a pair of fixed numbers on its two sides.

use super::super::ring_fit;
use super::*;
use crate::machining2d::arc_proof::ProofTally;
use crate::geo2d::{Loop, Region};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The point at the angle `t` from the +Y axis, toward -X, on the circle
/// of radius `r` about the origin: a rising `t` walks counter-clockwise.
fn on(r: f64, t: f64) -> Point2 {
    p(-r * t.sin(), r * t.cos())
}

/// A run of two chords, each `2 * half` long, on a circle about the
/// origin that bows `bow` past each chord, walked counter-clockwise; and
/// the points of the same circle before and after it (a walk that turns
/// toward the centre all the way).
fn hollow(half: f64, bow: f64) -> (Vec<Point2>, Option<Point2>, Option<Point2>) {
    let r = (half * half + bow * bow) / (2.0 * bow);
    let h = (half / r).asin();
    (vec![on(r, -2.0 * h), on(r, 0.0), on(r, 2.0 * h)], Some(on(r, -4.0 * h)), Some(on(r, 4.0 * h)))
}

/// A point before `run` from which the walk turns by `t` to the right at
/// `run[0]`: toward the wall, with the area on the left.
fn turned(run: &[Point2], t: f64) -> Option<Point2> {
    let (dx, dy) = (run[1].x - run[0].x, run[1].y - run[0].y);
    Some(p(run[0].x - (dx * t.cos() - dy * t.sin()), run[0].y - (dx * t.sin() + dy * t.cos())))
}

/// One counter-clockwise arc about the origin over the whole of `run`.
fn arc_over(run: &[Point2]) -> Vec<Seg> {
    vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[run.len() - 1] }]
}

/// [`super::proved`] with the count of held arcs dropped.
fn proved(run: &[Point2], segs: Vec<Seg>, (side, rho): (bool, f64), before: Option<Point2>, after: Option<Point2>) -> Vec<Seg> {
    super::proved(&Walk { run, side, sides: &[], rho, ends: (before, after) }, segs, &mut 0)
}

fn is_arc(segs: &[Seg]) -> bool {
    matches!(segs, [Seg::Arc { .. }])
}

/// The offset radius of a 3 mm tool, and of a 12 mm tool.
const SMALL: f64 = 1.5;
const LARGE: f64 = 6.0;

// A hollow of the wall (the centre on the area's side, every turn toward
// the area): the arc bows off its chords by their sagitta. 0.0069 mm
// stays an arc; 0.0071 mm goes back to its two lines.
#[test]
fn a_hollow_arc_is_held_past_seven_microns_of_bow() {
    for (bow, kept) in [(0.002, true), (0.0069, true), (0.0071, false), (0.0091, false)] {
        let (run, before, after) = hollow(0.5, bow);
        let out = proved(&run, arc_over(&run), (true, SMALL), before, after);
        assert_eq!(is_arc(&out), kept, "bow {bow}: {out:?}");
        if !kept {
            assert_eq!(out, vec![Seg::Line(vec![run[1]]), Seg::Line(vec![run[2]])], "the lines of its own vertices");
        }
    }
}

// The same run mirrored (clockwise, the area on the right) reads alike,
// and with the centre on the wall's side the bow is into the area.
#[test]
fn the_side_of_the_area_is_read_not_the_turn_direction() {
    let (run, before, after) = hollow(0.5, 0.0091);
    let flip = |q: Point2| p(-q.x, q.y);
    let mirror: Vec<Point2> = run.iter().map(|q| flip(*q)).collect();
    let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: false, to: mirror[2] }];
    let out = proved(&mirror, arc.clone(), (false, SMALL), before.map(flip), after.map(flip));
    assert!(!is_arc(&out), "a hollow arc 0.0091 mm past its chords is held on either hand: {out:?}");
    let out = proved(&mirror, arc, (true, SMALL), before.map(flip), after.map(flip));
    assert!(is_arc(&out), "an arc round a boss bows into the area: {out:?}");
}

// A short chord with a turn toward the wall at an end may be a chord of
// a round join. At a 12 mm tool a 0.4 mm chord can stand 0.00333 mm
// inside the offset, so 0.0036 mm of bow stays and 0.0038 mm is held.
// Without the turn the same chord is an edge and both stay.
#[test]
fn a_short_chord_beside_a_turn_toward_the_wall_is_a_join_chord() {
    for (bow, kept) in [(0.0036, true), (0.0038, false)] {
        let (run, before, after) = hollow(0.2, bow);
        let out = proved(&run, arc_over(&run), (true, LARGE), turned(&run, 0.05), after);
        assert_eq!(is_arc(&out), kept, "bow {bow} beside a join: {out:?}");
        assert!(is_arc(&proved(&run, arc_over(&run), (true, LARGE), before, after)), "bow {bow} on edges stays");
    }
}

// A chord whose sagitta on the offset's circle is over 0.006 mm is too
// long to be a join chord: 0.0059 mm is one (0.0012 mm of bow is then
// 0.0071 mm), 0.0061 mm is an edge.
#[test]
fn a_chord_longer_than_a_join_chord_is_an_edge() {
    for (sag, kept) in [(0.0059, false), (0.0061, true)] {
        let half = (LARGE * LARGE - (LARGE - sag) * (LARGE - sag)).sqrt();
        let (run, _, after) = hollow(half, 0.0012);
        let out = proved(&run, arc_over(&run), (true, LARGE), turned(&run, 0.05), after);
        assert_eq!(is_arc(&out), kept, "sagitta {sag} on the offset's circle: {out:?}");
    }
    // The 1 mm chords of a hollow beside a corner of a 3 mm tool's area.
    let (run, _, after) = hollow(0.5, 0.0069);
    assert!(is_arc(&proved(&run, arc_over(&run), (true, SMALL), turned(&run, 0.05), after)));
}

// An offset radius that is not a number gives no sagitta: the chord is
// read at the bound, 0.006 mm.
#[test]
fn a_radius_that_is_not_a_number_reads_the_join_at_its_bound() {
    for rho in [f64::NAN, 0.0, -1.0] {
        for (bow, kept) in [(0.0009, true), (0.0011, false)] {
            let (run, _, after) = hollow(0.2, bow);
            let out = proved(&run, arc_over(&run), (true, rho), turned(&run, 0.05), after);
            assert_eq!(is_arc(&out), kept, "radius {rho}, bow {bow}: {out:?}");
        }
    }
}

// An end with no neighbour is read as a turn toward the wall.
#[test]
fn an_unknown_neighbour_is_read_as_a_turn() {
    let (run, before, after) = hollow(0.2, 0.0038);
    assert!(is_arc(&proved(&run, arc_over(&run), (true, LARGE), before, after)), "0.0038 mm on edges stays");
    assert!(!is_arc(&proved(&run, arc_over(&run), (true, LARGE), None, after)), "with no point before it is held");
    assert!(!is_arc(&proved(&run, arc_over(&run), (true, LARGE), before, None)), "with no point after it is held");
}

// A turn is read from a sine of one millionth: a turn of 1e-5 toward
// the wall makes its chord a join chord, a turn of 1e-7 does not, and a
// turn toward the area never does.
#[test]
fn a_turn_toward_the_wall_is_read_from_a_millionth() {
    let (run, _, after) = hollow(0.2, 0.0038);
    let out = |t: f64| proved(&run, arc_over(&run), (true, LARGE), turned(&run, t), after);
    assert!(!is_arc(&out(1e-5)), "a turn of 1e-5 is a join");
    assert!(is_arc(&out(1e-7)), "a turn of 1e-7 is rounding");
    assert!(is_arc(&out(-1e-2)), "a turn toward the area is no join");
}

/// A run of three chords, each `2 * half` long, about a circle of radius
/// `r`: its two middle vertices stand `mid` past the circle, and its
/// last one `last`. Walked counter-clockwise, the area on the right.
fn boss(r: f64, half: f64, mid: f64, last: f64) -> Vec<Point2> {
    let h = (half / r).asin();
    vec![on(r, -3.0 * h), on(r + mid, -h), on(r + mid, h), on(r + last, 3.0 * h)]
}

// The centre on the wall's side: a vertex past the circle is where the
// arc stands past the wall, and the budget is 0.005 mm. Round a boss
// every chord turns toward the wall. The 0.4 mm chords at a 12 mm tool
// can be join chords 0.00333 mm inside the offset; the arc of radius 8
// stands 0.0025 mm off a chord on it. With both ends of the middle
// chord 0.002 mm past the circle the arc stands 0.0005 mm off it and
// reads 0.0048 mm; with 0.0026 mm it reads 0.0059 mm.
#[test]
fn a_vertex_past_a_boss_arc_counts_as_bow() {
    for (excess, kept) in [(0.0020, true), (0.0026, false)] {
        let run = boss(8.0, 0.2, excess, 0.0);
        let out = proved(&run, arc_over(&run), (false, LARGE), None, None);
        assert_eq!(is_arc(&out), kept, "excess {excess}: {out:?}");
    }
}

// An arc on the circle of a round join has no depth, though each of its
// chords stands 0.0055 mm inside that circle: it stays. An arc of four
// times the radius stands 0.0014 mm off the same chords. With the ends
// of the middle chord 0.0015 mm past it, it is deeper than the chord all
// along (0.0055 + 0.0015 mm) and is held. With one end only past it, by
// as much, the chord is the deeper one somewhere: lines would cut deeper
// than the arc, so the arc stays.
#[test]
fn a_boss_arc_goes_back_to_lines_only_where_it_is_deeper_than_they_are() {
    let half = (LARGE * LARGE - (LARGE - 0.0055) * (LARGE - 0.0055)).sqrt();
    let read = |run: &[Point2]| is_arc(&proved(run, arc_over(run), (false, LARGE), None, None));
    assert!(read(&boss(LARGE, half, 0.0, 0.0)), "the join's own circle");
    assert!(read(&boss(4.0 * LARGE, half, 0.0, 0.0)), "off its chords, away from the wall");
    assert!(!read(&boss(4.0 * LARGE, half, 0.0015, 0.0)), "0.007 mm all along the middle chord");
    let mut one_end = boss(4.0 * LARGE, half, 0.0, 0.0);
    one_end[2] = boss(4.0 * LARGE, half, 0.0015, 0.0)[2];
    assert!(read(&one_end), "one end past the circle only");
    // The larger end radius is the circle that is read: with the end
    // vertex as far out, no vertex stands past it.
    assert!(read(&boss(4.0 * LARGE, half, 0.0015, 0.0015)), "the end vertex as far out");
}

// The pieces of a fit are walked in order: a line before an arc moves
// the arc's start, and an arc whose end is not a vertex is left alone.
#[test]
fn lines_and_unknown_arcs_pass_through() {
    let (three, _, _) = hollow(0.5, 0.0091);
    let mut run = vec![p(5.0, 20.0)];
    run.extend(three);
    let arc = Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[3] };
    let out = proved(&run, vec![Seg::Line(vec![run[1]]), arc], (true, SMALL), None, None);
    assert_eq!(out, vec![Seg::Line(vec![run[1]]), Seg::Line(vec![run[2]]), Seg::Line(vec![run[3]])]);
    let stray = Seg::Arc { center: p(0.0, 0.0), ccw: true, to: p(99.0, 99.0) };
    assert_eq!(proved(&run, vec![stray.clone()], (true, SMALL), None, None), vec![stray]);
}

// Two arcs of one run: each goes back to its own vertices, once.
#[test]
fn each_arc_of_a_run_is_walked_from_the_end_of_the_one_before() {
    let (three, _, _) = hollow(0.5, 0.0091);
    let r = three[1].y;
    let h = (0.5 / r).asin();
    let run: Vec<Point2> = (-2..=2).map(|k| on(r, 2.0 * h * f64::from(k))).collect();
    let arc = |k: usize| Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[k] };
    let out = proved(&run, vec![arc(2), arc(4)], (true, SMALL), None, None);
    let lines: Vec<Seg> = run[1..].iter().map(|q| Seg::Line(vec![*q])).collect();
    assert_eq!(out, lines);
}

// The control reads the larger of an arc's two end radii. An end 0.003 mm
// farther out puts a 0.005 mm bow at 0.008 mm; read at the smaller
// radius it would pass.
#[test]
fn the_larger_end_radius_is_read() {
    let (mut run, before, after) = hollow(0.5, 0.005);
    assert!(is_arc(&proved(&run, arc_over(&run), (true, SMALL), before, after)), "0.005 mm stays");
    let k = (run[1].y + 0.003) / run[1].y;
    run[2] = p(run[2].x * k, run[2].y * k);
    assert!(!is_arc(&proved(&run, arc_over(&run), (true, SMALL), before, after)), "0.008 mm at the larger radius is held");
}

// The widest chord sets the depth, not the first one.
#[test]
fn every_chord_of_the_arc_is_read() {
    let (three, before, _) = hollow(0.3, 0.003);
    let r = three[1].y;
    let h = (0.3 / r).asin();
    // A third chord twice as long bows four times as far: 0.012 mm.
    let run = vec![three[0], three[1], three[2], on(r, 6.0 * h)];
    let out = proved(&run, arc_over(&run), (true, SMALL), before, Some(on(r, 8.0 * h)));
    assert!(!is_arc(&out), "the last chord is past the budget: {out:?}");
}

// A centre that is not a number gives no depth: the arc is not proved.
#[test]
fn an_arc_with_no_centre_is_held() {
    let (run, before, after) = hollow(0.5, 0.002);
    for c in [p(f64::NAN, 0.0), p(0.0, f64::NAN)] {
        for ccw in [true, false] {
            let arc = vec![Seg::Arc { center: c, ccw, to: run[2] }];
            let out = proved(&run, arc, (true, SMALL), before, after);
            assert_eq!(out, vec![Seg::Line(vec![run[1]]), Seg::Line(vec![run[2]])], "{c:?} {ccw}");
        }
    }
}

// The bounds are fixed numbers: the allowance (0.010) less the solid
// law's chord widening (0.002) and the arc centre's lattice (0.001),
// and round a boss less the sagitta of its swept chords (0.002) too.
#[test]
fn the_bounds_are_the_stated_numbers() {
    assert_eq!(HOLLOW_BUDGET.to_bits(), 0.007_f64.to_bits());
    assert_eq!(BOSS_BUDGET.to_bits(), 0.005_f64.to_bits());
    assert_eq!(JOIN_SAG_MAX.to_bits(), 0.006_f64.to_bits());
    assert_eq!(RING_BOW_LEAVE.to_bits(), 0.02_f64.to_bits());
}

/// A closed ring of `n` chords on the circle of radius 18 about the
/// origin, counter-clockwise, and the area it bounds.
fn ring(n: usize) -> (Vec<Point2>, Region) {
    let pts: Vec<Point2> = (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| p(18.0 * t.cos(), 18.0 * t.sin())).collect();
    let Ok(l) = Loop::new(pts.clone()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let mut pass = pts;
    pass.push(pass[0]);
    (pass, area)
}

fn arcs(segs: &[Seg]) -> usize {
    segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count()
}

// The ring on a round wall of 99 chords bows 0.00906 mm past each chord:
// no arc at stock to leave 0, every arc again from a leave of 0.02 mm.
#[test]
fn a_coarse_round_ring_walks_its_chords_until_the_leave_holds_the_bow() {
    let (pass, area) = ring(99);
    let fitted = arcs(&ring_fit(&pass, 0.01, &area, (3.0, 0.3), &mut ProofTally::default()));
    for leave in [0.0, 0.019, -0.2, f64::NAN] {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, &area, (3.0, leave), &mut tally);
        assert_eq!((arcs(&out), out.len()), (0, 99), "leave {leave}: each arc is held");
        // The path's arc note counts each of them as not proved.
        assert_eq!((tally.refused, tally.arcs), (fitted, 0), "leave {leave}");
    }
    for leave in [0.02, 0.3] {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, &area, (3.0, leave), &mut tally);
        assert_eq!(arcs(&out), out.len(), "leave {leave}: the ring is arcs only");
        assert!(arcs(&out) >= 2, "leave {leave}: {out:?}");
        assert_eq!(tally.refused, 0, "leave {leave}: nothing is held");
    }
}

// 120 chords bow 0.00617 mm: under the budget, so the ring stays arcs
// all round, the pieces at its seam too. The walk runs on past the seam:
// at a 60 mm tool these chords are short enough for join chords, and an
// end read as unknown there would hold the seam's arcs.
#[test]
fn a_finer_round_ring_stays_arcs_across_its_seam() {
    let (pass, area) = ring(120);
    for diameter in [3.0, 60.0] {
        let out = ring_fit(&pass, 0.01, &area, (diameter, 0.0), &mut ProofTally::default());
        assert_eq!(arcs(&out), out.len(), "tool {diameter}: arcs only: {out:?}");
        assert!(arcs(&out) >= 2, "{out:?}");
    }
}

// The radius of a join is the tool radius plus the stock to leave. A
// vertex of the round ring pushed 0.06 mm toward the wall makes the walk
// turn toward the wall at its two neighbours, so the 0.942 mm chords
// beside them may be join chords: their sagitta is 0.00617 mm on a
// circle of radius 18 (an edge: over 0.006) and 0.00584 mm on one of
// radius 19 (a join chord, and with the arc's bow over the budget).
#[test]
fn the_join_radius_is_the_tool_radius_plus_the_leave() {
    let (mut pass, _) = ring(120);
    let k = 60;
    pass[k] = p(pass[k].x * (1.0 + 0.06 / 18.0), pass[k].y * (1.0 + 0.06 / 18.0));
    let Ok(l) = Loop::new(pass[..120].to_vec()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let held = |diameter: f64, leave: f64| {
        let mut tally = ProofTally::default();
        ring_fit(&pass, 0.01, &area, (diameter, leave), &mut tally);
        tally.refused
    };
    assert_eq!(held(36.0, 0.0), 0, "radius 18: the chords are edges");
    assert_eq!(held(38.0, 0.0), 2, "radius 19: the arc on each side of the notch is held");
    assert_eq!(held(40.0, -2.0), 0, "radius 20 - 2");
    assert_eq!(held(34.0, 0.019), 0, "radius 17.019");
    assert_eq!(held(38.0, -0.4), 2, "radius 19 - 0.4");
}

// The fit reads the area's side on the first chord of a run that has
// one. Here the first chord has the area on its right (a patch outside
// the ring) and each other chord has it on the left. By the fit's side
// the arcs of the coarse ring would have their centre on the wall's
// side and stay; each chord is read by its own side, so they are the
// hollow arcs that bow 0.00906 mm, and none posts.
#[test]
fn a_chord_is_read_by_its_own_side_of_the_area() {
    let (ring, _) = ring(99);
    let pass = ring[..=40].to_vec();
    let mut fan = vec![p(0.0, 0.0)];
    fan.extend_from_slice(&pass[1..]);
    let mid = p((pass[0].x + pass[1].x) * 0.5, (pass[0].y + pass[1].y) * 0.5);
    let patch = [(0.01, -0.2), (0.4, -0.2), (0.4, 0.2), (0.01, 0.2)].map(|(dx, dy)| p(mid.x + dx, mid.y + dy)).to_vec();
    let loops: Vec<Loop> = [fan, patch].into_iter().map(|l| Loop::new(l).unwrap_or_else(|_| panic!("loop"))).collect();
    let Ok(area) = Region::new(loops) else { panic!("region") };
    assert_eq!(super::super::area_left(&area, &pass[..2]), Some(false), "the first chord");
    assert_eq!(super::super::area_left(&area, &pass[1..3]), Some(true), "the next one");
    let fit = |leave: f64| {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, &area, (3.0, leave), &mut tally);
        (arcs(&out), out.len(), tally.refused)
    };
    // A leave that holds the bow: the fit is main's.
    let (fitted, _, held) = fit(0.02);
    assert!(fitted >= 1 && held == 0, "{fitted} arcs, {held} held");
    assert_eq!(fit(0.0), (0, 40, fitted), "each arc is walked and counted");
}
