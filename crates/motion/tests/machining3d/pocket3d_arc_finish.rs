//! #8881: a 3D Pocket ring arc at stock to leave 0 stays out of the finish
//! surface. The issue's 16-sided oval boss held Offset rings (moves 95
//! and 111) and Waterline at stepover 1.2 (moves 72 and 87): two short
//! arcs (r 0.953) at Z 0.5 bowed 0.009 mm out of the cutter-centre area,
//! on top of the offset's round join chords, and `verify` held the post.
//!
//! Gate map: covers camcraft_motion::machining3d (ladder, level_side,
//! ring_arc_hold)
//! Provenance: the issue's clean-room frustum boss (4 x 2 mm at Z 0,
//! 2.5 x 0.5 mm at Z 1, 16 sides) in a 12 x 8 x 2 stock.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, open_sides, pocket3d, stock_band};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const TOOL_D: f64 = 3.175;

fn ring(z: f64, rx: f64, ry: f64) -> Vec<Point3> {
    (0..16)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / 16.0;
            let r = |v: f64| (v * 1e3).round() / 1e3;
            Point3::new(r(10.0 + rx * t.cos()), r(10.0 + ry * t.sin()), z)
        })
        .collect()
}

fn boss() -> Vec<Triangle> {
    let (a, b) = (ring(0.0, 4.0, 2.0), ring(1.0, 2.5, 0.5));
    let mut t = Vec::new();
    for k in 0..16 {
        let m = (k + 1) % 16;
        t.push(Triangle::new(a[k], a[m], b[m]));
        t.push(Triangle::new(a[k], b[m], b[k]));
    }
    for k in 1..15 {
        t.push(Triangle::new(a[0], a[k + 1], a[k]));
        t.push(Triangle::new(b[0], b[k], b[k + 1]));
    }
    t
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()]).unwrap()
}

fn params(strategy: PocketStrategy, stepover: f64, leave: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach.stock_top = Some(2.0);
    Pocket3DParams {
        pass_start: Default::default(),
        links,
        tool_diameter: TOOL_D,
        stepover,
        stock_to_leave: leave,
        clearance_z: 10.0,
        top_z: 2.0,
        bottom_z: 0.0,
        stepdown: 1.5,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.2,
        optimal_load: 0.3,
    }
}

fn check(facets: &[Triangle], region: &Region, path: &Toolpath, leave: f64) -> Vec<Warning> {
    let r = TOOL_D * 0.5;
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 12.0, shank_radius: r, shank_len: 15.0, holder_radius: 10.0, holder_len: 25.0 };
    verify(
        path,
        &VerifyContext {
            region,
            stock: None,
            model: Some(facets),
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: 2.0,
            clearance_z: 10.0,
            stock_to_leave: leave,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
}

fn arcs(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).count()
}

/// The issue's two jobs at stock to leave 0 and at 0.3: each verifies
/// clean and keeps its other arcs; at 0.3 no arc changes (the leave is
/// room the arc may spend).
#[test]
fn ring_arcs_at_stock_to_leave_zero_stay_off_the_finish_surface() {
    let facets = boss();
    let sil = camcraft_motion::geometry::slice::project(&facets, 64).expect("silhouette");
    let stock = rect(4.0, 6.0, 16.0, 14.0);
    let region = open_sides(&sil, TOOL_D * 0.5, &Region::empty(), Some(&stock), stock_band(TOOL_D * 0.5, false)).expect("footprint");
    for (strategy, stepover, want_arcs) in [(PocketStrategy::OffsetRings, 1.27, 10), (PocketStrategy::Waterline, 1.2, 10)] {
        for leave in [0.0, 0.3] {
            let path = pocket3d(&facets, &region, &params(strategy, stepover, leave)).expect("pocket");
            assert_eq!(check(&facets, &region, &path, leave), Vec::new(), "{strategy:?} leave {leave}");
            let n = arcs(&path);
            assert!(n >= want_arcs, "{strategy:?} leave {leave}: only {n} arcs left");
            if leave > 0.0 {
                // The leave is room the arc may spend: no level counts a held arc.
                for note in path.notes.iter().filter(|n| n.contains("could not be proved inside")) {
                    assert!(note.contains(", 0 could not be proved inside"), "{strategy:?} leave {leave}: {note}");
                }
            }
        }
    }
}
