//! #5446 on the #4698 crossing law: the helix of a flat band level leads
//! into its own pass. A bore on the other rib's band, then a hop and a
//! straight feed down through the uncut stock at the pass start, is no
//! entry. Provenance: our own fixture, the rib plate of the 3d/rest
//! catalog case (60 x 50 plate, two ribs). No vendor mesh.
//!
//! Gate map (#5446): covers camcraft_motion::machining3d (descent_place, level_ctx).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| -> [Triangle; 2] {
        [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))]
    };
    let mut t = Vec::with_capacity(12);
    t.extend(quad(4, 5, 7, 6));
    t.extend(quad(0, 2, 3, 1));
    t.extend(quad(0, 1, 5, 4));
    t.extend(quad(2, 6, 7, 3));
    t.extend(quad(1, 3, 7, 5));
    t.extend(quad(2, 0, 4, 6));
    t
}

/// A 60 x 50 x 4 plate with two ribs on top (X-17..-4 and X4..17,
/// Y-15..15, tops at Z14): the 3d/rest catalog part.
fn rib_plate() -> Vec<Triangle> {
    let mut f = box_facets([-30.0, -25.0, 0.0], [30.0, 25.0, 4.0]);
    f.extend(box_facets([-17.0, -15.0, 4.0], [-4.0, 15.0, 14.0]));
    f.extend(box_facets([4.0, -15.0, 4.0], [17.0, 15.0, 14.0]));
    f
}

fn footprint() -> Region {
    let (x, y) = (36.0, 31.0);
    Region::new(vec![
        Loop::new(vec![Point2::new(-x, -y), Point2::new(x, -y), Point2::new(x, y), Point2::new(-x, y)]).unwrap(),
    ])
    .unwrap()
}

/// The catalog's 12 mm rough: 6 mm stepover, 0.2 mm leave, 2 mm steps
/// from the Z18 stock top, a 2.5 mm helix.
fn params() -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 12.0,
        stepover: 6.0,
        stock_to_leave: 0.2,
        clearance_z: 43.0,
        top_z: 18.0,
        bottom_z: 4.0,
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 2.5,
        optimal_load: 0.4,
    }
}

fn descends(m: &Move) -> bool {
    m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-6
}

/// The moves of the descent into the rib-top band level (Z14.2), from the
/// rapid after the Z16 level to the first planar feed at Z14.2.
fn band_entry(path: &Toolpath) -> &[Move] {
    let mv = &path.moves;
    let first = mv
        .iter()
        .position(|m| m.kind != MoveKind::Rapid && (m.to.z - 14.2).abs() < 1e-3)
        .expect("a Z14.2 level");
    let start = mv[..first].iter().rposition(|m| m.kind != MoveKind::Rapid && m.to.z > 14.2 + 1e-3 && !descends(m)).map_or(0, |i| i + 1);
    let end = mv[first..]
        .iter()
        .position(|m| m.kind != MoveKind::Rapid && (m.from.z - 14.2).abs() < 1e-3 && (m.to.z - 14.2).abs() < 1e-3 && !descends(m))
        .map_or(mv.len(), |i| first + i);
    &mv[start..=end.min(mv.len() - 1)]
}

#[test]
fn the_band_level_helix_leads_into_its_own_pass() {
    let path = pocket3d(&rib_plate(), &footprint(), &params()).expect("rib plate plan");
    let entry = band_entry(&path);
    // No orphan bore: a descent to Z14.2 is never followed by a lift.
    for w in entry.windows(2) {
        assert!(
            !(descends(&w[0]) && (w[0].to.z - 14.2).abs() < 1e-3 && w[1].kind == MoveKind::Rapid && w[1].to.z > w[1].from.z),
            "the Z14.2 entry bores at ({:.3}, {:.3}) and lifts away from it: {entry:#?}",
            w[0].to.x,
            w[0].to.y
        );
    }
    // No straight feed down through the Z16 plane into the stock under it.
    for m in entry {
        let vertical = (m.from.x - m.to.x).abs() < 1e-9 && (m.from.y - m.to.y).abs() < 1e-9;
        assert!(
            !(vertical && descends(m) && m.from.z > 16.0 + 1e-3 && m.to.z < 16.0 - 1e-3),
            "the Z14.2 entry feeds straight down from Z{:.3} to Z{:.3} at ({:.3}, {:.3}): {entry:#?}",
            m.from.z,
            m.to.z,
            m.to.x,
            m.to.y
        );
    }
}
