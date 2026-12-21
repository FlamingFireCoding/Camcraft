//! Which picked open runs may cross in one 2D Contour (#7858): runs whose
//! tool centre rides the picked line itself may, runs cut beside their line
//! may not - there one run's cut goes through the other's wall.
//!
//! Gate map: covers app::operation (generate), motion
//! machining2d (contour_open_cross, contour_run_side), app::posting, sim::verify (crossing).
//! Provenance: our own prisms and boxes; no vendor material.

use super::*;
use camcraft_app::verify::Warning;

/// A 70 x 70 x 10 slab without its +X +Y quarter. The inside corner at
/// (0, 0) is cut off from (3, 0) to (0, 3), so the two walls of the notch
/// are two open edges that share no end.
fn notched_slab() -> Mesh {
    let pts = [(35.0, -35.0), (35.0, 0.0), (3.0, 0.0), (0.0, 3.0), (0.0, 35.0), (-35.0, 35.0), (-35.0, -35.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::with_capacity(pts.len() * 4);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(-15.0, -15.0, 10.0), p(a, 10.0), p(b, 10.0)));
        f.push(Triangle::new(Point3::new(-15.0, -15.0, 0.0), p(b, 0.0), p(a, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 10.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 10.0), p(a, 10.0)));
    }
    Mesh::from_facets(f)
}

/// Create and generate "C1" over `picks`: its crossed move pairs, its notes
/// and the post's answer.
fn cut(w: &World, h: &mut History, picks: Vec<GeoSel>, p: OpParams) -> (Vec<[usize; 2]>, Vec<String>, Result<(), String>) {
    h.execute(w, CreateOperation::new(w, "C1", TOOL, SrcRef::Selection(picks), p).expect("create"));
    h.execute(w, GenerateOperation::new(w, "C1").expect("generate"));
    let e = model::find_by_name(w, "C1").expect("op");
    let c = model::toolpath_of(w, &e).expect("a toolpath");
    let crossed = c.warnings.iter()
        .filter_map(|x| if let Warning::Crossing { moves } = x { Some(*moves) } else { None }).collect();
    (crossed, c.path.notes.clone(), posting::post_setup_unwritten(w).map(|_| ()).map_err(|e| e.to_string()))
}

#[test]
fn stock_runs_cut_through_each_others_wall_are_held() {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("slab", notched_slab()));
    // The finished part, clear of both cuts: the post wants one to judge.
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(-20.0, -20.0, 10.0))));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "slab".into() }, Location::default()).expect("stock"));
    h.execute(&w, SetStockSourceOnly::new(&w, true).expect("raw stock only"));
    add_flat_tool(&w, &mut h, TOOL, 10.0);
    let name = stock_name(&w);
    let mut picks = pick(&name, rim_of(&w, &name, 10.0, |q| q[1].abs() < 1e-9 && q[0] > 1.0));
    picks.extend(pick(&name, rim_of(&w, &name, 10.0, |q| q[0].abs() < 1e-9 && q[1] > 1.0)));
    let (crossed, notes, post) = cut(&w, &mut h, picks, contour(10.0, 0.0, Side::Outside));
    assert!(notes.iter().any(|n| n.contains("open run on the stock is cut to its Outside")), "{notes:?}");
    // The run along Y 0 ends with the tool centre at (3, 5): a 10 mm cutter
    // there reaches X -2, 2 mm into the wall the other run finishes at X 0.
    assert!(!crossed.is_empty(), "the crossing is not reported, the post says {post:?}");
    let why = post.expect_err("a crossing holds the post");
    assert!(why.contains("cross in XY"), "{why}");
}

#[test]
fn part_edges_the_tool_centre_rides_may_cross() {
    let w = new_world();
    let mut h = History::default();
    // Two bars, one on the other, both under the lowest cut level.
    h.execute(&w, ImportModel::from_mesh("low", cube(Point3::new(-5.0, -20.0, 0.0), Point3::new(5.0, 20.0, 2.0))));
    h.execute(&w, ImportModel::from_mesh("high", cube(Point3::new(-20.0, -5.0, 2.0), Point3::new(20.0, 5.0, 4.0))));
    let shape = StockShape::Box { dx: 70.0, dy: 70.0, dz: 10.0 };
    h.execute(&w, SetStock::new(&w, shape, Location::default()).expect("stock"));
    add_flat_tool(&w, &mut h, TOOL, 10.0);
    let mut picks = pick("low", rim_of(&w, "low", 2.0, |q| (q[0] - 5.0).abs() < 1e-9));
    picks.extend(pick("high", rim_of(&w, "high", 4.0, |q| (q[1] - 5.0).abs() < 1e-9)));
    let (crossed, notes, post) = cut(&w, &mut h, picks, contour(10.0, 5.0, Side::Auto));
    assert!(notes.iter().any(|n| n.contains("the tool centre rides its line")), "{notes:?}");
    assert!(crossed.is_empty(), "two rides on their own lines may cross: {crossed:?}");
    assert!(post.is_ok(), "{post:?}");
}

#[test]
fn a_ride_on_its_line_across_a_closed_rings_pass_is_held() {
    let w = new_world();
    let mut h = History::default();
    // The block's ring is cut 8 mm off its wall. The low bar's edge ends 6 mm
    // off it, so the tool that rides it stays clear and crosses the ring's pass.
    h.execute(&w, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    h.execute(&w, ImportModel::from_mesh("low", cube(Point3::new(-20.0, 11.0, 0.0), Point3::new(0.0, 30.0, 2.0))));
    let shape = StockShape::Box { dx: 70.0, dy: 70.0, dz: 10.0 };
    h.execute(&w, SetStock::new(&w, shape, Location::default()).expect("stock"));
    add_flat_tool(&w, &mut h, TOOL, 10.0);
    let mut picks = pick("block", top_face(&w, "block", 10.0));
    picks.extend(pick("low", rim_of(&w, "low", 2.0, |q| q[0].abs() < 1e-9)));
    let mut p = contour(10.0, 5.0, Side::Outside);
    if let OpParams::Contour { stock_to_leave, .. } = &mut p {
        *stock_to_leave = 3.0;
    }
    let (crossed, notes, post) = cut(&w, &mut h, picks, p);
    assert!(notes.iter().any(|n| n.contains("the tool centre rides its line")), "{notes:?}");
    assert!(!crossed.is_empty(), "the crossing is not reported, the post says {post:?}");
}
