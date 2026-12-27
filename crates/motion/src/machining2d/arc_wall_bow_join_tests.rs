//! Pins of the #9241 limit on a vertex past the circle beside a chord
//! that can be one of a round join (`near_join`), and of the arc of the
//! job that showed the need for it (#9276, job `24032-1`).

use super::super::super::*;
use super::super::{circle, hollow, on, out, p};

type Ends = (Option<Point2>, Option<Point2>);

/// Whether the one counter-clockwise arc about the origin over `run`
/// stays, with the area on the left of every chord.
fn kept(run: &[Point2], rho: f64, ends: Ends, far: Ends) -> bool {
    let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[run.len() - 1] }];
    let mut held = 0;
    proved(&Walk { run, side: true, sides: &[], rho, ends, far }, arc, &mut held, &mut |_, _| {});
    held == 0
}

/// A hollow walk on the radius 13.74 of chords with the half lengths
/// `halves`, and its vertex `v` moved `by` past the circle.
fn walk(halves: &[f64], v: usize, by: f64) -> Vec<Point2> {
    let r = 13.74_f64;
    let mut t = 0.0;
    let mut run = vec![on(if v == 0 { r + by } else { r }, 0.0)];
    for (k, half) in halves.iter().enumerate() {
        t += 2.0 * (half / r).asin();
        run.push(on(if k + 1 == v { r + by } else { r }, t));
    }
    run
}

/// Half a chord that bows 0.008 mm on that radius (over the budget), half
/// a chord that is an edge at the 3 mm tool, and half a chord of
/// `sag` mm on the circle of the 3 mm tool's radius.
const BIG: f64 = 0.4689;
const EDGE: f64 = 0.2;
fn join(sag: f64) -> f64 {
    (2.0 * 1.5 * sag - sag * sag).sqrt()
}

// The arc of job `24032-1` (wavy round boss, 1 mm tool, 2D Offset, leave
// 0) as `main` posts it, with the walk's vertices as head 785601779c
// posted them in its place. Its first chord bows 0.00716 mm, over the
// budget. Its fourth vertex stands 0.00214 mm past the circle, between
// two chords of 0.017 mm and 0.002 mm: join chords, and that vertex is
// 0.0021 mm past the wall. The lines cut 0.0020 mm past the wall there
// and the arc 0.0002 mm. The arc stays.
#[test]
fn the_arc_of_job_24032_1_stays_an_arc() {
    let c = p(33.386865, -22.107716);
    let run = [p(8.156552, -7.163805), p(7.520855, -8.293278), p(6.972037, -9.375543), p(6.962153, -9.389658), p(6.964026, -9.39069)];
    let off = |q: Point2| (q.x - c.x).hypot(q.y - c.y);
    let (least, mid) = (off(run[0]).min(off(run[4])), p(0.5 * (run[0].x + run[1].x), 0.5 * (run[0].y + run[1].y)));
    assert!((off(run[3]) - least - 0.002_135).abs() < 2e-6, "the fourth vertex is {} mm past the circle", off(run[3]) - least);
    assert!((off(run[0]) - off(mid) - 0.007_16).abs() < 1e-5, "the first chord bows {} mm", off(run[0]) - off(mid));
    assert!(off(run[3]) - least < off(run[0]) - off(mid), "the arc bows farther than the vertex stands out: the first rule put it back to lines");
    let (ends, far) = ((Some(p(8.518533, -6.653612)), None), (Some(p(8.917382, -6.186892)), None));
    let mut held = 0;
    let segs = proved(&Walk { run: &run, side: true, sides: &[], rho: 0.5, ends, far }, vec![Seg::Arc { center: c, ccw: true, to: run[4] }], &mut held, &mut |_, _| {});
    assert!(matches!(segs[..], [Seg::Arc { .. }]) && held == 0, "the arc of main stays");
}

// A vertex 0.002 mm past the circle, in a walk whose first chord bows
// 0.008 mm. With edges on each side of it (0.4 mm chords at a 3 mm
// tool) the arc goes back to lines. One chord of the two on each side
// that is short enough for a join chord keeps the arc; the third chord
// away does not.
#[test]
fn a_vertex_past_the_circle_beside_a_join_size_chord_keeps_the_arc() {
    let halves = |short: Option<usize>| -> Vec<f64> { (0..8).map(|k| if k == 0 { BIG } else if Some(k) == short { join(0.003) } else { EDGE }).collect() };
    assert!(!kept(&walk(&halves(None), 4, 0.002), 1.5, (None, None), (None, None)), "edges only: lines");
    for (short, stays) in [(1, false), (2, true), (3, true), (4, true), (5, true), (6, false)] {
        assert_eq!(kept(&walk(&halves(Some(short)), 4, 0.002), 1.5, (None, None), (None, None)), stays, "chord {short} is join size, the vertex is between chords 3 and 4");
    }
}

// The bound of a join chord is its sagitta on the circle of the offset
// radius, 0.006 mm: a chord of 0.0059 mm beside the vertex keeps the
// arc, one of 0.0061 mm is an edge. The same chord is an edge at a
// smaller tool.
#[test]
fn a_join_size_chord_is_one_of_at_most_six_microns_of_sagitta() {
    let halves = |half: f64| [BIG, EDGE, EDGE, EDGE, half, EDGE, EDGE, EDGE];
    for (sag, stays) in [(0.0059, true), (0.0061, false)] {
        assert_eq!(kept(&walk(&halves(join(sag)), 4, 0.002), 1.5, (None, None), (None, None)), stays, "a chord of {sag} mm sagitta at the 3 mm tool");
    }
    assert!(!kept(&walk(&halves(join(0.0059)), 4, 0.002), 1.4, (None, None), (None, None)), "the same chord at a 2.8 mm tool is an edge");
}

// Up to 1e-6 mm (the lattice of a path coordinate) a vertex is on the
// circle, and a join chord beside it keeps no arc.
#[test]
fn a_vertex_within_the_lattice_of_the_circle_is_not_read() {
    let halves = [BIG, EDGE, EDGE, join(0.003), join(0.003), EDGE, EDGE, EDGE];
    for (by, stays) in [(5e-7, false), (2e-6, true)] {
        assert_eq!(kept(&walk(&halves, 4, by), 1.5, (None, None), (None, None)), stays, "a vertex {by} mm past the circle between two join chords");
    }
}

// A chord that is not known is read as a join chord. The last vertex of
// the run 0.002 mm past the circle: the two chords after it are the
// walk's, past the run. With both known and edges the arc goes back to
// lines; without the second, or with a join-size one, it stays. And the
// same before the first vertex.
#[test]
fn the_two_chords_past_each_end_of_the_run_are_read() {
    let r = 13.74_f64;
    let step = 2.0 * (EDGE / r).asin();
    let run = walk(&[BIG, EDGE, EDGE], 3, 0.002);
    let last = 2.0 * (BIG / r).asin() + 2.0 * step;
    let (next, far) = (Some(on(r, last + step)), Some(on(r, last + 2.0 * step)));
    assert!(!kept(&run, 1.5, (None, next), (None, far)), "edges past the end: lines");
    assert!(kept(&run, 1.5, (None, next), (None, None)), "the second chord past the end is not known");
    assert!(kept(&run, 1.5, (None, None), (None, far)), "the first chord past the end is not known");
    assert!(kept(&run, 1.5, (None, next), (None, Some(on(r, last + step + 2.0 * (join(0.003) / r).asin())))), "the second chord past the end is join size");
    let run = walk(&[EDGE, EDGE, BIG], 0, 0.002);
    let (prev, far) = (Some(on(r, -step)), Some(on(r, -2.0 * step)));
    assert!(!kept(&run, 1.5, (prev, None), (far, None)), "edges before the start: lines");
    assert!(kept(&run, 1.5, (prev, None), (None, None)), "the second chord before the start is not known");
    assert!(kept(&run, 1.5, (prev, None), (Some(on(r, -step - 2.0 * (join(0.003) / r).asin())), None)), "the second chord before the start is join size");
}

// The control reads the larger of an arc's two end radii. An end 0.003 mm
// farther out puts a 0.005 mm bow at 0.008 mm; read at the smaller
// radius it would pass. The chords are edges, and the walk is known two
// points past the run.
#[test]
fn the_larger_end_radius_is_read() {
    let (r, h) = circle(0.5, 0.005);
    let far = (Some(on(r, -4.0 * h)), Some(on(r, 8.0 * h)));
    let (mut run, ends) = hollow(2, 0.5, 0.005);
    assert!(kept(&run, 1.5, ends, far), "0.005 mm stays");
    run[2] = out(run[2], 0.003);
    assert!(!kept(&run, 1.5, ends, far), "0.008 mm at the larger radius is held");
}
