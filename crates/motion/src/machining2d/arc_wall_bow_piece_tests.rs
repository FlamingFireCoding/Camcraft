//! Pins of the pieces of a #9241 ring arc that stay arcs: the chords at
//! a vertex past the circle that is beside a chord that can be one of a
//! round join (`near_join`) are not put back to lines, because a line
//! there could cut deeper than the arc of `main` (#9276, job `24032-1`).

use super::super::super::*;
use super::super::{on, p};
use crate::machining2d::arc_proof::ProofTally;

type Ends = (Option<Point2>, Option<Point2>);

const R: f64 = 13.74;
/// Half a chord that bows 0.008 mm on the radius [`R`]: over the budget.
const BIG: f64 = 0.4689;
/// Half a chord of 0.4 mm: an edge at the 3 mm tool of these tests.
const EDGE: f64 = 0.2;

/// Half a chord with the sagitta `sag` on the offset radius of a 3 mm tool.
fn join(sag: f64) -> f64 {
    (2.0 * 1.5 * sag).sqrt()
}

/// A hollow walk about the origin on the radius [`R`] of chords with the
/// half lengths `halves`; each vertex of `moved` stands that far off the
/// circle (outward if positive).
fn walk(halves: &[f64], moved: &[(usize, f64)]) -> Vec<Point2> {
    let off = |k: usize| R + moved.iter().find(|(v, _)| *v == k).map_or(0.0, |(_, by)| *by);
    let mut t = 0.0;
    let mut run = vec![on(off(0), 0.0)];
    for (k, half) in halves.iter().enumerate() {
        t += 2.0 * (half / R).asin();
        run.push(on(off(k + 1), t));
    }
    run
}

/// The walk that the one counter-clockwise arc about `c` over `run`
/// becomes, as a word of `L` (a line) and `A` (an arc about `c`), with
/// the end of each arc; and the count of arcs put back. Area on the left.
fn read_at(run: &[Point2], c: Point2, rho: f64, ends: Ends, far: Ends) -> (String, Vec<Point2>, usize) {
    let arc = vec![Seg::Arc { center: c, ccw: true, to: run[run.len() - 1] }];
    let mut held = 0;
    let segs = proved(&Walk { run, side: true, sides: &[], rho, ends, far }, arc, &mut held, &mut |_, _| {});
    let to = segs.iter().filter_map(|s| if let Seg::Arc { center, ccw: true, to } = s { (*center == c).then_some(*to) } else { None }).collect();
    (segs.iter().map(|s| if matches!(s, Seg::Arc { .. }) { 'A' } else { 'L' }).collect(), to, held)
}

/// [`read_at`] the origin with a 3 mm tool, the walk known and made of
/// edges two points past each end of `run`.
fn read(run: &[Point2]) -> (String, Vec<Point2>, usize) {
    let (step, n) = (2.0 * (EDGE / R).asin(), run.len() - 1);
    let last = (-run[n].x).atan2(run[n].y);
    read_at(run, p(0.0, 0.0), 1.5, (Some(on(R, -step)), Some(on(R, last + step))), (Some(on(R, -2.0 * step)), Some(on(R, last + 2.0 * step))))
}

/// A first chord over the budget, then edges, with chord `short` (from
/// 0) of join size where one is named.
fn halves(short: Option<usize>) -> Vec<f64> {
    (0..8).map(|k| if k == 0 { BIG } else if Some(k) == short { join(0.003) } else { EDGE }).collect()
}

// The arc of job `24032-1` (wavy round boss, 1 mm tool, 2D Offset, leave
// 0) as `main` posts it, with the vertices of the walk under it. Its
// first chord bows 0.00716 mm, over the budget. Its fourth vertex stands
// 0.002135 mm past the circle and is itself 0.0021 mm past the wall,
// between chords of 0.0172 mm and 0.0021 mm (join size): the lines of
// head 785601779c cut 0.0020 mm past the wall there, the arc 0.0002 mm.
// The first chord goes back to a line; from its second vertex on, the
// arc of `main` stays.
#[test]
fn the_arc_of_job_24032_1_keeps_its_piece_round_the_vertex_past_the_circle() {
    let c = p(33.386865, -22.107716);
    let run = [p(8.156552, -7.163805), p(7.520855, -8.293278), p(6.972037, -9.375543), p(6.962153, -9.389658), p(6.964026, -9.39069)];
    let off = |q: Point2| (q.x - c.x).hypot(q.y - c.y);
    let (least, mid) = (off(run[0]).min(off(run[4])), p(0.5 * (run[0].x + run[1].x), 0.5 * (run[0].y + run[1].y)));
    assert!((off(run[3]) - least - 0.002_135).abs() < 2e-6, "the fourth vertex is {} mm past the circle", off(run[3]) - least);
    assert!((off(run[2]) - least + 0.000_645).abs() < 2e-6, "the third vertex is {} mm inside it", least - off(run[2]));
    assert!((off(run[0]) - off(mid) - 0.007_16).abs() < 1e-5, "the first chord bows {} mm", off(run[0]) - off(mid));
    let read = read_at(&run, c, 0.5, (Some(p(8.518533, -6.653612)), None), (Some(p(8.917382, -6.186892)), None));
    assert_eq!(read, ("LA".into(), vec![run[4]], 1), "one line, then the arc of main to its end; counted as put back");
}

// A vertex 0.002 mm past the circle. Between edges it is a vertex of
// lines like any other: an edge touches the wall and does not pass it.
// With a join-size chord among the two chords on each side of it, the
// two chords at it stay one piece of the arc, between the vertices on
// the circle on each side; every other chord goes back to a line. The
// third chord away does not count.
#[test]
fn the_chords_at_a_vertex_past_the_circle_beside_a_join_chord_stay_a_piece_of_the_arc() {
    assert_eq!(read(&walk(&halves(None), &[(4, 0.002)])), ("LLLLLLLL".into(), vec![], 1), "edges only: lines");
    assert_eq!(read(&walk(&halves(Some(3)), &[])), ("LLLLLLLL".into(), vec![], 1), "no vertex past the circle: lines");
    for (short, piece) in [(1, false), (2, true), (3, true), (4, true), (5, true), (6, false)] {
        let run = walk(&halves(Some(short)), &[(4, 0.002)]);
        let want = if piece { ("LLLALLL".into(), vec![run[5]], 1) } else { ("LLLLLLLL".into(), vec![], 1) };
        assert_eq!(read(&run), want, "chord {short} is join size; the vertex is between chords 3 and 4");
    }
    let run = walk(&halves(Some(3)), &[(2, 0.002), (5, 0.001)]);
    assert_eq!(read(&run), ("LALALL".into(), vec![run[3], run[6]], 1), "two vertices past the circle: two pieces");
}

// The bound of a join chord is its sagitta on the circle of the offset
// radius, 0.006 mm; the same chord is an edge at a smaller tool. And up
// to 1e-6 mm (the lattice of a path coordinate) a vertex is on the circle.
#[test]
fn a_join_chord_is_one_of_at_most_six_microns_of_sagitta_and_a_vertex_is_past_from_one_nanometre() {
    let with = |half: f64| [BIG, EDGE, EDGE, EDGE, half, EDGE, EDGE, EDGE];
    let word = |half: f64, by: f64, rho: f64| {
        let run = walk(&with(half), &[(4, by)]);
        let (step, last) = (2.0 * (EDGE / R).asin(), (-run[8].x).atan2(run[8].y));
        read_at(&run, p(0.0, 0.0), rho, (Some(on(R, -step)), Some(on(R, last + step))), (Some(on(R, -2.0 * step)), Some(on(R, last + 2.0 * step)))).0
    };
    assert_eq!(word(join(0.0059), 0.002, 1.5), "LLLALLL", "0.0059 mm of sagitta is a join chord");
    assert_eq!(word(join(0.0061), 0.002, 1.5), "LLLLLLLL", "0.0061 mm is an edge");
    assert_eq!(word(join(0.0059), 0.002, 1.4), "LLLLLLLL", "the same chord at a 2.8 mm tool is an edge");
    assert_eq!(word(join(0.003), 5e-7, 1.5), "LLLLLLLL", "5e-7 mm is on the circle");
    assert_eq!(word(join(0.003), 2e-6, 1.5), "LLLALLL", "2e-6 mm is past it");
}

// A piece of the arc must end on a vertex of the circle. A vertex inside
// the circle (0.001 mm here) beside the vertex that is past it is no
// such end: the piece grows to the next vertex on the circle, each way.
// The arc's own end ends a piece.
#[test]
fn a_piece_grows_to_the_next_vertex_on_the_circle() {
    let run = walk(&halves(Some(3)), &[(3, -0.001), (4, 0.002)]);
    assert_eq!(read(&run), ("LLALLL".into(), vec![run[5]], 1), "from the third vertex, past the one inside the circle");
    let run = walk(&halves(Some(3)), &[(4, 0.002), (5, -0.001)]);
    assert_eq!(read(&run), ("LLLALL".into(), vec![run[6]], 1), "to the seventh vertex, past the one inside the circle");
    let run = walk(&halves(Some(6)), &[(7, 0.002)]);
    assert_eq!(read(&run), ("LLLLLLA".into(), vec![run[8]], 1), "to the arc's end");
}

// The arc's own end can be the vertex past the circle: the end with the
// larger radius, read from the smaller one. Beside a join chord its
// chord stays a piece, at the last chord and at the first.
#[test]
fn an_end_of_the_arc_past_the_circle_keeps_its_chord() {
    let run = walk(&halves(Some(7)), &[(8, 0.002)]);
    assert_eq!(read(&run), ("LLLLLLLA".into(), vec![run[8]], 1), "the last vertex is 0.002 mm farther out than the first");
    let mut first: Vec<f64> = halves(Some(1));
    first.swap(0, 3);
    let run = walk(&first, &[(0, 0.002)]);
    assert_eq!(read(&run), ("ALLLLLLL".into(), vec![run[1]], 1), "the first vertex is 0.002 mm farther out than the last");
}

// Lines take the bow away only where each chord over the budget is one
// of them. The first chord here is the one over the budget: with its
// second vertex past the circle beside a join chord, or with the piece
// of the third vertex grown over it, the whole arc stays as on main.
#[test]
fn an_arc_stays_whole_where_a_chord_over_the_budget_is_in_a_piece() {
    let run = walk(&halves(Some(2)), &[(2, 0.002)]);
    assert_eq!(read(&run), ("LALLLLL".into(), vec![run[3]], 1), "control: the piece starts after the first chord");
    for moved in [vec![(1, 0.002)], vec![(1, -0.001), (2, 0.002)]] {
        let run = walk(&halves(Some(2)), &moved);
        assert_eq!(read(&run), ("A".into(), vec![run[8]], 0), "{moved:?}");
    }
}

// A chord that is not known is read as a join chord. The last vertex but
// one of the run is 0.002 mm past the circle: the second chord after it
// is the walk's, past the run. Known and an edge, the vertex is one of
// lines; not known, or of join size, its chords stay a piece. The same
// before the start, where the second point back is needed too.
#[test]
fn the_two_chords_past_each_end_of_the_run_are_read() {
    let o = p(0.0, 0.0);
    let step = 2.0 * (EDGE / R).asin();
    let run = walk(&[BIG, EDGE, EDGE, EDGE], &[(3, 0.002)]);
    let last = (-run[4].x).atan2(run[4].y);
    let (next, far) = (Some(on(R, last + step)), Some(on(R, last + 2.0 * step)));
    assert_eq!(read_at(&run, o, 1.5, (None, next), (None, far)).0, "LLLL", "an edge past the end: lines");
    assert_eq!(read_at(&run, o, 1.5, (None, None), (None, far)).0, "LLA", "the chord past the end is not known");
    assert_eq!(read_at(&run, o, 1.5, (None, Some(on(R, last + 2.0 * (join(0.003) / R).asin()))), (None, far)).0, "LLA", "the chord past the end is join size");
    let run = walk(&[EDGE, EDGE, BIG], &[(1, 0.002)]);
    let (prev, far) = (Some(on(R, -step)), Some(on(R, -2.0 * step)));
    assert_eq!(read_at(&run, o, 1.5, (prev, None), (far, None)).0, "LLL", "edges before the start: lines");
    assert_eq!(read_at(&run, o, 1.5, (None, None), (far, None)).0, "AL", "the chord before the start is not known");
    let run = walk(&[EDGE, EDGE, BIG], &[(0, 0.002)]);
    assert_eq!(read_at(&run, o, 1.5, (prev, None), (far, None)).0, "LLL", "the first vertex past the circle, edges before it: lines");
    assert_eq!(read_at(&run, o, 1.5, (prev, None), (None, None)).0, "ALL", "the second chord before the start is not known");
    assert_eq!(read_at(&run, o, 1.5, (prev, None), (Some(on(R, -step - 2.0 * (join(0.003) / R).asin())), None)).0, "ALL", "the second chord before the start is join size");    // The arc's last vertex, 0.002 mm farther out than its first: the second point past the run is needed.
    let run = walk(&[BIG, EDGE, EDGE, EDGE], &[(4, 0.002)]);
    let last = (-run[4].x).atan2(run[4].y);
    let (next, far) = (Some(on(R, last + step)), Some(on(R, last + 2.0 * step)));
    assert_eq!(read_at(&run, o, 1.5, (None, next), (None, far)).0, "LLLL", "edges past the last vertex: lines");
    assert_eq!(read_at(&run, o, 1.5, (None, next), (None, None)).0, "LLLA", "the second chord past the last vertex is not known");
}

// A chord that lies past the circle keeps the whole arc, also where its
// vertices are beside edges only and make no piece: two vertices in a
// row 0.004 mm past the circle, with a chord between them that is
// 0.0025 mm outside it. (One such vertex between edges is a vertex of
// lines: the first test of this file.)
#[test]
fn a_chord_past_the_circle_keeps_the_whole_arc_between_edges_too() {
    let run = walk(&halves(None), &[(3, 0.004), (4, 0.004)]);
    assert_eq!(read(&run), ("A".into(), vec![run[8]], 0));
    let run = walk(&halves(None), &[(3, 0.004)]);
    assert_eq!(read(&run).0, "LLLLLLLL", "control: one vertex 0.004 mm past the circle between edges");
}

// The arc note counts an arc that went back to lines once, and its
// pieces are no fitted arcs of their own: 12 arcs that stay, 2 that went
// back and left 3 pieces between them are 14 fitted arcs. (The count of
// the pieces by the fit is pinned by the job of the issue, in
// `crates/app/tests/pocket2d_ring_arc_reading.rs`: 52 arcs of 14 fitted.)
#[test]
fn the_pieces_of_a_walked_arc_are_no_fitted_arcs_of_their_own() {
    let tally = ProofTally { arcs: 15, refused: 2, pieces: 3, ..ProofTally::default() };
    let Some(note) = tally.note() else { panic!("no note") };
    assert!(note.contains("of 14 fitted arcs, 2 could not be proved"), "{note}");
}
