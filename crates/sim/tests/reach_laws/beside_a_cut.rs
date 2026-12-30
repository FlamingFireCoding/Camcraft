//! #9658: the height at which a cut leaves the stock beside it, at the edges of the law. A rapid
//! straight down into a wall or an edge that no sample stands on is held. A clear rapid over a part
//! is not held because of one cut that the part stands beside. The plunge advice names no less than
//! the true bite. The random jobs beside these are in `rapid_field`.
//!
//! Provenance: our own fixtures, specced from the Prime Directive and from the reviews of #9739;
//! the depths are plane geometry of a ball and a corner arc.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, cut_read, plunge_depth).

use super::sideways_rapids::{at, rect};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

fn tool(radius: f64) -> ToolGeom {
    ToolGeom { radius, nose_radius: 0.0, flute_len: 60.0, shank_radius: radius, shank_len: 20.0, holder_radius: radius, holder_len: 1.0 }
}

struct Job<'a> {
    stock: &'a Region,
    model: Option<&'a [Triangle]>,
    top: f64,
    radius: f64,
    corner: f64,
}

impl Job<'_> {
    fn judge(&self, moves: &[Move], stepdown: Option<f64>) -> Vec<Warning> {
        let tool = tool(self.radius);
        let cx = VerifyContext {
            region: self.stock,
            stock: Some(self.stock),
            model: self.model,
            tool: &tool,
            cutter: Some(Cutter { corner_r: self.corner, ..Cutter::flat(&tool) }),
            mode: if self.model.is_some() { Mode::Envelope } else { Mode::Area },
            stock_top_z: self.top,
            clearance_z: self.top + 10.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            plunge_stepdown: stepdown,
            ..Default::default()
        };
        verify(&Toolpath { moves: moves.to_vec(), ..Toolpath::default() }, &cx)
    }

    /// Whether the last move is a rapid in stock.
    fn held(&self, moves: &[Move]) -> bool {
        self.judge(moves, None).contains(&Warning::RapidInStock { at: moves.len() - 1 })
    }
}

/// A flat end goes 2.28 mm into the edge of the stock beside a slope that it cut, over 0.18 mm2 of its
/// face: no sample is there. 0.1 mm over the corner of the stock's top it is clear.
#[test]
fn a_dive_beside_a_slope_into_the_edge_of_the_stock_is_held() {
    let stock = rect(12.0);
    let job = Job { stock: &stock, model: None, top: 10.0, radius: 3.0, corner: 0.0 };
    let slope = at(MoveKind::Feed, (4.0466, -11.7773, 7.8258), (15.2010, 0.9552, 5.3796));
    let dive = |z: f64| [slope, at(MoveKind::Rapid, (12.3326, -4.9720, 20.0), (12.3326, -4.9720, z))];
    assert!(job.held(&dive(7.7163)), "2.28 mm under the top");
    assert!(!job.held(&dive(10.1)), "over the top");
    // A dive that starts under the top of the stock is read in the same way.
    assert!(job.held(&[slope, at(MoveKind::Rapid, (12.3326, -4.9720, 9.0), (12.3326, -4.9720, 7.7163))]), "from under the top");
}

/// A deep pass beside the axis, under a level that took all the stock down to `level`. The wall of the
/// level stands between the middle of a band and its sample.
#[test]
fn a_dive_into_the_wall_of_an_earlier_level_is_held() {
    let stock = rect(80.0);
    // Diameter, corner, the pass beside the axis, its depth, the rapid, and how deep that is in metal.
    for (d, corner, off, deep, z, bite) in [
        (50.0, 6.0, 1.5, 10.0, 32.5, 3.454),
        (20.0, 5.0, 0.6, 25.0, 34.0, 1.366),
        (12.0, 6.0, 0.35, 26.0, 33.0, 1.014),
        (10.0, 5.0, 0.3, 26.0, 34.0, 0.699),
        (10.0, 1.0, 0.3, 26.0, 37.4, 0.312),
        (10.0, 0.0, 0.3, 26.0, 37.5, 0.5),
    ] {
        let r = d / 2.0;
        let job = Job { stock: &stock, model: None, top: 40.0, radius: r, corner };
        let mut cuts = Vec::new();
        let mut x = -80.0;
        while x <= 80.0 {
            cuts.push(at(MoveKind::Feed, (x, -120.0, 38.0), (x, 120.0, 38.0)));
            x += r * 0.1;
        }
        cuts.push(at(MoveKind::Feed, (-off, -120.0, deep), (-off, 120.0, deep)));
        let dive = |z: f64| [&cuts[..], &[at(MoveKind::Rapid, (0.0, 0.0, 50.0), (0.0, 0.0, z))]].concat();
        assert!(job.held(&dive(z)), "D{d} R{corner}: {bite} mm in metal at Z{z}");
        assert!(!job.held(&dive(38.2)), "D{d} R{corner}: over the level");
        // Straight down in the middle of its own pass it is clear.
        let own = [&cuts[..], &[at(MoveKind::Rapid, (-off, 0.0, 50.0), (-off, 0.0, deep + 0.1))]].concat();
        assert!(!job.held(&own), "D{d} R{corner}: in its own pass");
    }
}

/// Feed 2 is low at its far end, so it stands last in the order of the cuts, and the part stands beside it.
/// Feed 1 is the one that cleared the way.
#[test]
fn a_rapid_that_another_cut_cleared_is_not_held_for_the_part_beside_one() {
    let p = |x: f64, y: f64| Point2::new(x, y);
    let stock = Region::new(vec![Loop::new(vec![p(-40.0, -40.0), p(40.0, -40.0), p(40.0, 60.0), p(-40.0, 60.0)]).expect("a loop")]).expect("a region");
    let part = cube(Point3::new(0.0, -30.0, 0.0), Point3::new(30.0, 10.0, 4.0)).facets.to_vec();
    let job = Job { stock: &stock, model: Some(&part), top: 10.0, radius: 3.0, corner: 3.0 };
    let level = at(MoveKind::Feed, (-2.5, -20.0, 3.0), (-2.5, 12.0, 3.0));
    let slope = at(MoveKind::Feed, (1.0, 0.0, 8.0), (1.0, 40.0, 0.0));
    for cuts in [[level, slope], [slope, level]] {
        let back = |z: f64| [&cuts[..], &[at(MoveKind::Rapid, (0.2, 1.0, z), (0.2, 3.0, z))]].concat();
        for z in [8.1, 8.5, 9.0, 9.5, 9.9] {
            assert!(!job.held(&back(z)), "clear at Z{z}");
        }
        assert!(job.held(&back(7.0)), "in the stock beside the slope at Z7");
    }
}

/// A wedge whose top rises 10 mm over its length, with one pass up its slope.
#[test]
fn a_rapid_back_over_a_long_slope_on_a_part_is_clear() {
    for length in [10.0, 40.0, 80.0] {
        let ring = [(0.0, 0.0), (length, 0.0), (length, 10.0)];
        let q = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
        let mut part = Vec::new();
        part.push(Triangle::new(q(ring[0], -15.0), q(ring[1], -15.0), q(ring[2], -15.0)));
        part.push(Triangle::new(q(ring[0], 15.0), q(ring[2], 15.0), q(ring[1], 15.0)));
        for k in 0..3 {
            let (a, b) = (ring[k], ring[(k + 1) % 3]);
            part.push(Triangle::new(q(a, -15.0), q(a, 15.0), q(b, 15.0)));
            part.push(Triangle::new(q(a, -15.0), q(b, 15.0), q(b, -15.0)));
        }
        let stock = rect(100.0);
        for (name, corner) in [("flat", 0.0), ("bull", 1.0)] {
            // The uphill rim of a flat end stands 0.02 mm over the part.
            let up = |x: f64| (x + 3.0) * 10.0 / length + 0.02;
            let (from, to) = (3.0, length - 3.0);
            let high = up(to);
            let job = Job { stock: &stock, model: Some(&part), top: high + 5.0, radius: 3.0, corner };
            let pass = at(MoveKind::Feed, (from, 0.0, up(from)), (to, 0.0, high));
            let back = |z: f64, y: f64| [pass, at(MoveKind::Rapid, (to, y, z), (from, y, z))];
            assert!(!job.held(&back(high + 1.0, 0.0)), "{name}, {length} mm: 1 mm over the pass");
            assert!(job.held(&back(high + 1.0, 0.5)), "{name}, {length} mm: 0.5 mm into the wall of the slot");
            assert!(job.held(&back(high - 1.0, 0.0)), "{name}, {length} mm: under the high end");
        }
    }
}

/// A ball that plunges beside the edge of the stock. The advice names the true bite or more. In a hole
/// that the ball cut before, it names what is left and not the rise of its own rim.
#[test]
fn the_plunge_advice_names_no_less_than_the_bite() {
    let r = 5.0_f64;
    for (edge, z) in [(4.45_f64, 3.0), (4.45, 3.8), (4.70, 3.0)] {
        let p = |x: f64, y: f64| Point2::new(x, y);
        let stock = Region::new(vec![Loop::new(vec![p(edge, -30.0), p(40.0, -30.0), p(40.0, 30.0), p(edge, 30.0)]).expect("a loop")]).expect("a region");
        let job = Job { stock: &stock, model: None, top: 10.0, radius: r, corner: r };
        let bite = 10.0 - (z + r - (r * r - edge * edge).sqrt());
        let named = |moves: &[Move]| {
            job.judge(moves, Some(3.0)).into_iter().find_map(|w| match w {
                Warning::PlungeTooDeep { mm, .. } => Some(mm),
                _ => None,
            })
        };
        let plunge = |from: f64, z: f64| at(MoveKind::Plunge, (0.0, 0.0, from), (0.0, 0.0, z));
        let mm = named(&[plunge(20.0, z)]);
        assert!(mm.is_some_and(|mm| mm >= bite - 1e-6 && mm < bite + 1.0), "edge {edge}, to Z{z}: {mm:?}, the bite is {bite}");
        // The first plunge took all but 2 mm, so the second one is under the limit.
        assert_eq!(named(&[plunge(20.0, 7.5), plunge(20.0, 5.5)]), None, "edge {edge}: a second plunge of 2 mm");
    }
}

/// The lift of an upright cutter does not say how a tool that leans leaves a slope. There the slope
/// clears nothing under its high end, as before #9658.
#[test]
fn a_slope_that_a_leaning_tool_cut_is_read_at_its_high_end() {
    let stock = rect(30.0);
    let job = Job { stock: &stock, model: None, top: 10.0, radius: 3.0, corner: 0.0 };
    for (tilt, stock_left) in [(0.0_f64, false), (0.35, true)] {
        let mut slope = at(MoveKind::Feed, (-10.0, 0.0, 9.0), (10.0, 0.0, 3.0));
        slope.axis = Some([tilt.sin(), 0.0, tilt.cos()]);
        // The tool goes up and stands upright again before the dive. At X5 the tip of the slope was at Z4.5.
        let mut turn = at(MoveKind::Rapid, (10.0, 0.0, 20.0), (5.0, 0.0, 20.0));
        turn.axis = Some([0.0, 0.0, 1.0]);
        let dive = at(MoveKind::Rapid, (5.0, 0.0, 20.0), (5.0, 0.0, 7.0));
        assert_eq!(job.held(&[slope, turn, dive]), stock_left, "tilt {tilt}");
    }
}

/// A cut that is under the top of the part by more than its tolerance clears no stock over it, and a rapid
/// through that stock is held. A pass that is under it by less than its tolerance takes the stock.
#[test]
fn a_cut_under_a_roof_clears_no_stock_over_it() {
    let q = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let ring = [(-10.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 8.0), (-10.0, 6.0)];
    let mut roof = Vec::new();
    for k in 1..4 {
        roof.push(Triangle::new(q(ring[0], -10.0), q(ring[k], -10.0), q(ring[k + 1], -10.0)));
        roof.push(Triangle::new(q(ring[0], 10.0), q(ring[k + 1], 10.0), q(ring[k], 10.0)));
    }
    for k in 0..5 {
        let (a, b) = (ring[k], ring[(k + 1) % 5]);
        roof.push(Triangle::new(q(a, -10.0), q(a, 10.0), q(b, 10.0)));
        roof.push(Triangle::new(q(a, -10.0), q(b, 10.0), q(b, -10.0)));
    }
    // Without its floor it is an open mesh.
    let open: Vec<Triangle> = roof.iter().filter(|t| t.a.z.max(t.b.z).max(t.c.z) > 0.1).copied().collect();
    assert_eq!(open.len(), roof.len() - 2);
    let stock = rect(20.0);
    for (name, part) in [("closed", &roof), ("no floor", &open)] {
        for corner in [0.0, 1.0, 3.0] {
            let job = Job { stock: &stock, model: Some(part), top: 12.0, radius: 3.0, corner };
            // Along the crest, and across it, so that points of the read are in line with the crest.
            for (from, to) in [((0.0, -30.0), (0.0, 30.0)), ((-30.0, 0.0), (30.0, 0.0))] {
                let pass = |z: f64| at(MoveKind::Feed, (from.0, from.1, z), (to.0, to.1, z));
                let back = |deep: f64, z: f64| [pass(deep), at(MoveKind::Rapid, (from.0 / 6.0, from.1 / 6.0, z), (to.0 / 6.0, to.1 / 6.0, z))];
                for deep in [1.0, 5.0, 7.0, 7.95] {
                    assert!(job.held(&back(deep, 10.0)), "{name}, corner {corner}: 2 mm into the stock on the roof, over a cut at Z{deep}");
                }
                assert!(!job.held(&back(7.996, 8.1)), "{name}, corner {corner}: over the pass on the roof");
                assert!(job.held(&back(7.996, 7.5)), "{name}, corner {corner}: into the roof");
            }
        }
    }
}

/// The walls of a block with a floor and no lid. The one facet over a point in them is the floor, but the section
/// at the cut is solid there. So a cut through the walls, over the floor, clears no stock.
#[test]
fn a_cut_over_the_floor_of_an_open_block_clears_no_stock() {
    let block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 6.0)).facets;
    let open: Vec<Triangle> = block.iter().filter(|t| t.a.z.min(t.b.z).min(t.c.z) < 5.9).copied().collect();
    assert_eq!(open.len(), 10);
    let stock = rect(20.0);
    for corner in [0.0, 1.0, 3.0] {
        let job = Job { stock: &stock, model: Some(&open), top: 12.0, radius: 3.0, corner };
        for deep in [0.5, 3.0, 5.5] {
            let cut = at(MoveKind::Feed, (-30.0, 0.5, deep), (30.0, 0.5, deep));
            assert!(job.held(&[cut, at(MoveKind::Rapid, (5.0, 0.5, 8.0), (-5.0, 0.5, 8.0))]), "corner {corner}, over a cut at Z{deep}");
        }
    }
}
