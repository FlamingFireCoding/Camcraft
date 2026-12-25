//! #8781: the row guide gives one row where one pass covers the area. An
//! area one step wide or less, with a closing ring, gets one row in its
//! middle; just over one step it gets the evenly spaced rows of before. An
//! area of no width (within the tolerance) gets one row, with or without
//! the ring; an area of exactly the tool diameter has no centre area and
//! is refused by name. Without a ring a band of some width keeps its two
//! rows on the walls. The coverage (of the material that the tool can
//! reach) and the load (the load stage's reading) are read, not assumed.
//! Provenance: our own tests of `docs/decisions/8781-rows-one-row.md`.

use super::guide_kit::{center, pocket, rect, tool, xy, xy_of};
use super::rings_limit::Stock;
use camcraft_pathkernel::guide::{Family, GuideChoice, GuidePlanner, GuideSet, RowPlanner, RowsChoice};
use camcraft_pathkernel::load::{LimitInput, PLAN_TOL, load_limit};
use camcraft_pathkernel::region::EMPTY_CENTER;
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, Point2, Region, Selection, Verdict, region};

const TOL: f64 = 1e-3;
const R: f64 = 3.0;
const STEP: f64 = 4.0;

/// A 40 long pocket of height `h` for a tool of radius 3: its centre area
/// is 34 long and `h - 6` across, from y 3.
fn band(h: f64) -> KernelRegion {
    pocket(rect(0.0, 0.0, 40.0, h), vec![], R)
}

fn plan(r: &KernelRegion, closing: bool, tol: f64) -> Verdict<GuideSet> {
    plan_at(r, STEP, closing, tol)
}

fn plan_at(r: &KernelRegion, step: f64, closing: bool, tol: f64) -> Verdict<GuideSet> {
    RowPlanner.guide(r, &GuideChoice::Rows(RowsChoice::new(0.0, step, closing).unwrap()), tol).unwrap()
}

/// The texts of the notes of a done verdict.
fn notes(v: &Verdict<GuideSet>) -> Vec<String> {
    match v {
        Verdict::Done { notes, .. } => notes.iter().map(|n| n.text().to_string()).collect(),
        _ => Vec::new(),
    }
}

/// The y of each row of the set, in index order.
fn row_ys(set: &GuideSet) -> Vec<f64> {
    set.curves().iter().filter(|c| c.family() == Family::Row).map(|c| xy_of(c)[0].y).collect()
}

/// The area (mm2) of the material that the tool can reach (the centre area
/// grown by the radius, less the flattening) that the tool discs along the
/// set leave uncut.
fn uncut(r: &KernelRegion, set: &GuideSet) -> f64 {
    let walks: Vec<Vec<Point2>> = set
        .curves()
        .iter()
        .map(|c| {
            let mut w = xy_of(c);
            if c.closed() {
                w.push(w[0]);
            }
            w
        })
        .collect();
    let reach = center(r).offset(R - 0.01).unwrap();
    reach.difference(&Region::sweep(&walks, R).unwrap()).unwrap().area()
}

/// The load stage's largest reading (mm) of the set's cuts, the rows first
/// and then the ring, on open stock over the centre area (a face: the band
/// that the rows run over is the material), and its resolution.
fn load(r: &KernelRegion, set: &GuideSet) -> (f64, f64) {
    load_at(r, set, STEP)
}

fn load_at(r: &KernelRegion, set: &GuideSet, step: f64) -> (f64, f64) {
    let (lo, hi) = center(r).bounds().unwrap();
    let stock = Stock(move |q: Point2| q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y);
    let (rows, rings): (Vec<_>, Vec<_>) = set.curves().iter().partition(|c| c.family() == Family::Row);
    let cuts: Vec<Vec<Point2>> = rows.into_iter().chain(rings).map(xy_of).collect();
    let v = load_limit(r, &stock, &LimitInput::new(step, TOL).unwrap(), &cuts).unwrap_or_else(|e| panic!("{}", e.text()));
    let read = v.out().unwrap();
    (read.worst, read.resolution)
}

#[test]
fn a_band_just_under_one_step_with_its_ring_gets_one_row_in_its_middle() {
    let r = band(9.9);
    let v = plan(&r, true, TOL);
    assert!(v.postable(), "{v:?}");
    let set = v.out().unwrap();
    let ys = row_ys(set);
    assert_eq!(ys.len(), 1, "one row: {ys:?}");
    assert!((ys[0] - 4.95).abs() < 1e-6, "in the middle of the band: {}", ys[0]);
    let row = set.curves().iter().find(|c| c.family() == Family::Row).unwrap();
    let ends = xy_of(row);
    assert!((ends[0].x - 3.0).abs() < 1e-3 && (ends[1].x - 37.0).abs() < 1e-3, "the row spans the area: {ends:?}");
    assert_eq!(set.curves().iter().filter(|c| c.family() == Family::Ring).count(), 1, "and the closing ring");
    assert!(notes(&v).iter().any(|n| n.contains("one row in its middle covers it")), "named: {:?}", notes(&v));
    assert!(uncut(&r, set) < 1e-3, "the row and its ring cut what the tool can reach: {}", uncut(&r, set));
    let (w, res) = load(&r, set);
    assert!(w <= STEP * (1.0 + PLAN_TOL) && (w - 3.9).abs() <= res, "the one row takes the band, 3.9 mm, within the step: {w} ({res})");
}

#[test]
fn a_band_just_over_one_step_gets_the_rows_at_the_step_or_less() {
    let r = band(10.1);
    let v = plan(&r, true, TOL);
    assert!(v.postable(), "{v:?}");
    let set = v.out().unwrap();
    let ys = row_ys(set);
    assert_eq!(ys.len(), 3, "two gaps of 2.05: {ys:?}");
    for (y, want) in ys.iter().zip([3.0, 5.05, 7.1]) {
        assert!((y - want).abs() < 1e-6, "row on {want}: {y}");
    }
    assert!(!notes(&v).iter().any(|n| n.contains("one row")), "{:?}", notes(&v));
    assert!(uncut(&r, set) < 1e-3, "{}", uncut(&r, set));
    let (w, _) = load(&r, set);
    assert!(w <= STEP * (1.0 + PLAN_TOL), "each row within the step: {w}");
}

#[test]
fn a_band_near_the_tool_diameter_keeps_its_two_rows_at_a_step_of_the_diameter() {
    // At a step of 6 (the diameter) a band 5.8 across is one step wide, but
    // one row would take nearly the whole diameter: a full-width cut that
    // the load stage refuses. Under 5.7 (the diameter less the plan
    // tolerance) it is one row.
    let r = band(11.8);
    let v = plan_at(&r, 2.0 * R, true, TOL);
    assert!(v.postable(), "{v:?}");
    let set = v.out().unwrap();
    assert_eq!(row_ys(set).len(), 2, "{:?}", row_ys(set));
    let (w, _) = load_at(&r, set, 2.0 * R);
    assert!(w <= 2.0 * R * (1.0 + PLAN_TOL), "{w}");
    let r = band(11.6);
    let set = plan_at(&r, 2.0 * R, true, TOL).out().unwrap().clone();
    assert_eq!(row_ys(&set).len(), 1, "{:?}", row_ys(&set));
    let (w, res) = load_at(&r, &set, 2.0 * R);
    assert!((w - 5.6).abs() <= res, "one row takes the 5.6 mm band: {w} ({res})");
}

#[test]
fn a_band_without_a_ring_keeps_its_two_rows_on_the_walls() {
    // A middle row would leave 1.95 mm at each wall that no ring cuts.
    let r = band(9.9);
    let v = plan(&r, false, TOL);
    assert!(v.postable(), "{v:?}");
    let set = v.out().unwrap();
    let ys = row_ys(set);
    assert_eq!(ys.len(), 2, "{ys:?}");
    assert!((ys[0] - 3.0).abs() < 1e-6 && (ys[1] - 6.9).abs() < 1e-6, "on the two walls: {ys:?}");
    // The two rows cut the walls: what is left lies in the two end strips
    // beyond the row ends (3 by 3.9 mm each), not along the walls.
    assert!(uncut(&r, set) < 2.0 * 3.9 * R, "{}", uncut(&r, set));
}

#[test]
fn an_area_of_no_width_gets_one_row_with_or_without_its_ring() {
    // 4 um across, under the guide tolerance of 10 um: the two rows of
    // before lay on one line.
    let r = band(6.004);
    for closing in [false, true] {
        let v = plan(&r, closing, 0.01);
        assert!(v.postable(), "ring {closing}: {v:?}");
        let set = v.out().unwrap();
        let ys = row_ys(set);
        assert_eq!(ys.len(), 1, "ring {closing}: one row: {ys:?}");
        assert!((ys[0] - 3.002).abs() < 2e-3, "ring {closing}: {ys:?}");
        assert!(uncut(&r, set) < 1e-3, "ring {closing}: {}", uncut(&r, set));
        let (w, res) = load(&r, set);
        assert!(w <= 0.004 + res, "ring {closing}: no width, no load: {w} ({res})");
    }
}

#[test]
fn an_area_of_exactly_the_tool_diameter_is_refused_by_name() {
    let sel = Selection::face(rect(0.0, 0.0, 40.0, 6.0), vec![]).unwrap();
    let b = Bounds::new(None, Region::empty(), 0.0, -5.0).unwrap();
    let e = region(&sel, MaterialSide::Inside, &b, xy(), tool(R), 0.0).unwrap_err();
    assert_eq!(e.reason(), EMPTY_CENTER);
}
