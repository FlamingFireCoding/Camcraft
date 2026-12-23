//! #8172: an undersize wall deeper than a corner radius tool's flat. The
//! gouge check caps the cutting edge at the wall's distance from the axis
//! and holds the rest of its profile to the plain tolerance, so a bull
//! nose's dive into a floor is a gouge at every undersize the door takes,
//! and the generated programs at those values are still clean. Also: an
//! undersize on a picked face that reaches another wall of the part says
//! so, and a finish sequence at a negative stock keeps the floors of 0.
//!
//! Gate map (#8172): covers camcraft_sim::verify (solid, undersize_edge,
//! section) and camcraft_motion::machining2d (contour_region,
//! contour_undersize_reach, contour_finish).
//!
//! Provenance: our own fixtures (common::solid_part and the towers below);
//! a negative wall allowance of published CAM practice, bounded by the
//! tool radius. No vendor material consulted.

use camcraft_app::cl::Move;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::ContourFinish;
use camcraft_app::verify::{Cutter, Mode, VerifyContext, verify};

use super::*;

fn world_of(facets: Vec<Triangle>, tool: &str) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    (world, h)
}

fn params(leave: f64, step: f64, finish: Option<ContourFinish>) -> OpParams {
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, stepdown, finish: f, .. } = &mut p {
        (*stock_to_leave, *stepdown, *f) = (leave, step, finish);
    }
    p
}

/// Create and generate "C": the path and warnings, or why not.
fn cut(world: &World, h: &mut History, tool: &str, src: SrcRef, p: OpParams) -> Result<(Toolpath, Vec<Warning>), String> {
    h.execute(world, CreateOperation::new(world, "C", tool, src, p).map_err(|e| format!("{e:?}"))?);
    h.execute(world, GenerateOperation::new(world, "C").map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, "C").expect("op");
    let tp = model::toolpath_of(world, &e).ok_or("no path")?;
    if tp.path.moves.iter().all(|m| m.kind != MoveKind::Feed) {
        return Err(format!("no cut: {:?} {:?}", tp.warnings, tp.path.notes));
    }
    Ok((tp.path.clone(), tp.warnings.clone()))
}

fn levels(t: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| (m.to.z * 1e6).round() / 1e6).collect();
    z.sort_by(|a, b| b.total_cmp(a));
    z.dedup();
    z
}

/// Gouges of a straight pass along the boss's +X wall of [`bossed_base`]
/// at `leave`, its centre `dx` further out, at Z 5 sunk `dive` into the
/// base top.
fn pass_gouges(tool: &str, leave: f64, dx: f64, dive: f64) -> usize {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    let geom = t.geom();
    let (x, z) = (10.0 + geom.radius + leave + dx, 5.0 - dive);
    let pass = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, Point3::new(x, -20.0, 30.0), Point3::new(x, -20.0, 5.5), None),
        Move::new(MoveKind::Feed, Point3::new(x, -20.0, 5.5), Point3::new(x, -20.0, z), Some(200.0)),
        Move::new(MoveKind::Feed, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z), Some(800.0)),
    ]);
    let facets = bossed_base();
    let square = |p: &[P2]| Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    let region = Region::new(vec![square(&rect(-10.0, -10.0, 10.0, 10.0))]).expect("region");
    gouges(&verify(&pass, &VerifyContext {
        region: &region, model: Some(&facets), tool: &geom, cutter: Some(Cutter::of(&t)),
        mode: Mode::Boundary, stock_top_z: 10.0, clearance_z: 30.0, stock_to_leave: leave,
        gouge_tol: 0.01, z_tol: 1e-6, ..Default::default()
    }))
}

#[test]
fn a_bull_nose_dive_into_the_floor_is_a_gouge_at_every_undersize() {
    // Deeper than the flat (r - R1), where a radial grant alone hid the
    // dive, and the shallower values that were always caught.
    for (tool, leaves) in [("BB-1000-R1", [-0.5, -3.9, -4.1, -4.5, -4.9]), ("BB-0600-R1", [-0.5, -1.9, -2.1, -2.5, -2.9])] {
        for leave in leaves {
            assert_eq!(pass_gouges(tool, leave, 0.0, 0.0), 0, "{tool} {leave}: on the floor beside the undersize wall is clean");
            assert!(pass_gouges(tool, leave, -0.05, 0.0) > 0, "{tool} {leave}: 0.05 mm past the undersize wall is a gouge");
            for (dx, dive) in [(0.0, 0.02), (0.0, 0.05), (0.0, 0.1), (0.0, 0.5), (3.0, 0.1), (3.0, 0.3)] {
                assert!(pass_gouges(tool, leave, dx, dive) > 0, "{tool} {leave}: a {dive} mm dive {dx} mm off the wall is a gouge");
            }
        }
    }
}

#[test]
fn a_bull_nose_program_at_a_deep_undersize_is_clean() {
    for (tool, leave) in [("BB-1000-R1", -4.5), ("BB-1000-R1", -4.9), ("BB-0600-R1", -2.9), ("BB-1000-R1", -0.5)] {
        for whole in [true, false] {
            let (world, mut h) = world_of(bossed_base(), tool);
            let src = if whole { SrcRef::Entity("part".into()) } else { SrcRef::Selection(top_face(&world, 10.0)) };
            let (t, w) = cut(&world, &mut h, tool, src, params(leave, 2.5, None)).expect("an undersize bull nose contour generates");
            assert_eq!(gouges(&w), 0, "{tool} {leave} whole {whole}: {w:?}");
            let lo = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            let floor = if whole { 0.0 } else { 5.0 };
            assert!((lo - floor).abs() < EPS, "{tool} {leave} whole {whole}: the floor stays at Z {floor} ({lo})");
        }
    }
}

#[test]
fn a_finish_sequence_at_an_undersize_keeps_the_floors_of_zero() {
    let mut at = Vec::new();
    for leave in [0.0, -0.05] {
        let (world, mut h) = world_of(bossed_base(), TOOL);
        let (t, w) = cut(&world, &mut h, TOOL, SrcRef::Entity("part".into()), params(leave, 2.5, Some(ContourFinish::DEFAULT)))
            .expect("the whole model with a finish sequence generates");
        assert_eq!(gouges(&w), 0, "leave {leave}: {w:?}");
        at.push(levels(&t));
    }
    assert_eq!(at[0], at[1], "the undersize moves no floor of the finish sequence");
}

fn quad(p: [(f64, f64, f64); 4], out: [f64; 3], f: &mut Vec<Triangle>) {
    let q: Vec<Point3> = p.iter().map(|&(x, y, z)| Point3::new(x, y, z)).collect();
    for (a, b, c) in [(0, 1, 2), (0, 2, 3)] {
        let (u, v) = ((q[b].x - q[a].x, q[b].y - q[a].y, q[b].z - q[a].z), (q[c].x - q[a].x, q[c].y - q[a].y, q[c].z - q[a].z));
        let n = (u.1 * v.2 - u.2 * v.1, u.2 * v.0 - u.0 * v.2, u.0 * v.1 - u.1 * v.0);
        let up = n.0 * out[0] + n.1 * out[1] + n.2 * out[2] > 0.0;
        f.push(if up { Triangle::new(q[a], q[b], q[c]) } else { Triangle::new(q[a], q[c], q[b]) });
    }
}

/// One body: tower A x [-20, 0] to Z 10 and a lower tower B x [g, g + 20]
/// to Z 6 on a base to Z 2, along Y [-20, 20].
fn towers(g: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    let top = |a: f64, b: f64, z: f64, n: f64, f: &mut Vec<Triangle>| quad([(a, -20.0, z), (b, -20.0, z), (b, 20.0, z), (a, 20.0, z)], [0.0, 0.0, n], f);
    let side = |x: f64, z0: f64, z1: f64, n: f64, f: &mut Vec<Triangle>| quad([(x, -20.0, z0), (x, 20.0, z0), (x, 20.0, z1), (x, -20.0, z1)], [n, 0.0, 0.0], f);
    for (a, b) in [(-20.0, 0.0), (0.0, g), (g, g + 20.0)] {
        top(a, b, 0.0, -1.0, &mut f);
    }
    top(0.0, g, 2.0, 1.0, &mut f);
    top(-20.0, 0.0, 10.0, 1.0, &mut f);
    top(g, g + 20.0, 6.0, 1.0, &mut f);
    for (x, z0, z1, n) in [(-20.0, 0.0, 2.0, -1.0), (-20.0, 2.0, 10.0, -1.0), (0.0, 2.0, 10.0, 1.0), (g, 2.0, 6.0, -1.0), (g + 20.0, 0.0, 2.0, 1.0), (g + 20.0, 2.0, 6.0, 1.0)] {
        side(x, z0, z1, n, &mut f);
    }
    for (y, n) in [(-20.0, -1.0), (20.0, 1.0)] {
        for (a, b, z0, z1) in [(-20.0, 0.0, 0.0, 2.0), (0.0, g, 0.0, 2.0), (g, g + 20.0, 0.0, 2.0), (-20.0, 0.0, 2.0, 10.0), (g, g + 20.0, 2.0, 6.0)] {
            quad([(a, y, z0), (b, y, z0), (b, y, z1), (a, y, z1)], [0.0, n, 0.0], &mut f);
        }
    }
    f
}

#[test]
fn an_undersize_on_a_picked_face_that_reaches_another_wall_says_so() {
    // Ø10, A's top face picked, B 9.5 mm away. At 0 the ring stops at B's
    // top (Z 6) to keep B; at -0.3 it goes on to the base at Z 2 and cuts
    // B's wall by 0.2 mm - the undersize reads every wall within reach.
    let tool = "EM-1000-4FL";
    let mut seen = Vec::new();
    for leave in [0.0, -0.05, -0.3] {
        let (world, mut h) = world_of(towers(9.5), tool);
        let (t, w) = cut(&world, &mut h, tool, SrcRef::Selection(top_face(&world, 10.0)), params(leave, 2.0, None)).expect("tower A generates");
        assert_eq!(gouges(&w), 0, "leave {leave}: {w:?}");
        let said = t.notes.iter().find(|n| n.starts_with("undersize wall:")).cloned();
        seen.push((leave, levels(&t).last().copied(), said));
    }
    assert!(seen[0].2.is_none() && seen[1].2.is_none(), "0 and -0.05 reach no other wall: {seen:?}");
    assert_eq!((seen[0].1, seen[1].1), (Some(6.0), Some(6.0)), "{seen:?}");
    assert_eq!(seen[2].1, Some(2.0), "{seen:?}");
    let note = seen[2].2.as_deref().unwrap_or_default();
    assert!(note.contains("end at Z 6.000") && note.contains("Z 2.000") && note.contains("picked or not"), "{seen:?}");
}
