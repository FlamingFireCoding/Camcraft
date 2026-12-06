//! #5446: a flat floor's level stays on that floor. It does not add a
//! full lap over the rest of the region, and a flat within one axial
//! allowance of a ladder plane takes that plane's place on the floor only.
//! Provenance: our own fixture, from the issue's two blocks. No vendor mesh.
//!
//! Gate map (#5446): covers camcraft_motion::machining3d (ladder, floor_levels).

use camcraft_motion::cl::MoveKind;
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
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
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

/// Block 120 x 80 x 25 with pocket A (50 x 40, floor Z-20, x 10..60,
/// y 20..60) and pocket B (30 x 20, floor Z-6.7, x 75..105, y 30..50).
/// The walls run from the deep floor up to Z0 with both holes open, and
/// pocket B's floor is its own slab, so the only up-facing face at
/// Z-6.7 is that floor. The boxes overlap by 0.5 so a slice does not
/// weld two corners into one edge.
fn two_pockets() -> Vec<Triangle> {
    let mut f = Vec::new();
    f.extend(box_facets([0.0, 0.0, -25.0], [120.0, 80.0, -20.0]));
    f.extend(box_facets([-0.5, -0.5, -20.5], [10.5, 80.5, 0.0]));
    f.extend(box_facets([59.5, -0.5, -20.5], [75.5, 80.5, 0.0]));
    f.extend(box_facets([104.5, -0.5, -20.5], [120.5, 80.5, 0.0]));
    f.extend(box_facets([10.0, -0.5, -20.5], [60.0, 20.5, 0.0]));
    f.extend(box_facets([10.0, 59.5, -20.5], [60.0, 80.5, 0.0]));
    f.extend(box_facets([75.0, -0.5, -20.5], [105.0, 30.5, 0.0]));
    f.extend(box_facets([75.0, 49.5, -20.5], [105.0, 80.5, 0.0]));
    f.extend(box_facets([75.0, 30.0, -20.0], [105.0, 50.0, -6.7]));
    f
}

fn footprint() -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(120.0, 0.0),
            Point2::new(120.0, 80.0),
            Point2::new(0.0, 80.0),
        ])
        .unwrap(),
    ])
    .unwrap()
}

fn params(leave: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 10.0,
        stepover: 4.0,
        stock_to_leave: leave,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -25.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: 0.4,
    }
}

fn feed_at(
    path: &camcraft_motion::cl::Toolpath,
    z: f64,
) -> impl Iterator<Item = &camcraft_motion::cl::Move> {
    path.moves.iter().filter(move |m| {
        m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-3 && (m.from.z - m.to.z).abs() < 1e-3
    })
}

#[test]
fn a_shallow_floor_level_does_not_lap_the_deeper_pocket() {
    let facets = two_pockets();
    let path = pocket3d(&facets, &footprint(), &params(0.3)).expect("two pockets plan");
    // Pocket B's floor is Z-6.7. With 0.3 leave the level is Z-6.4.
    // Pocket A is x 10..60. A full lap at Z-6.4 reaches it. The floor
    // band (tool radius 5) stays at x >= 70.
    assert!(
        feed_at(&path, -5.0).any(|m| m.to.x < 60.0),
        "Z-5 still cuts pocket A"
    );
    let shallow: Vec<_> = feed_at(&path, -6.4).collect();
    assert!(!shallow.is_empty(), "Z-6.4 cuts pocket B");
    for m in &shallow {
        assert!(
            m.from.x >= 70.0 - 1e-3 && m.to.x >= 70.0 - 1e-3,
            "Z-6.4 feed {:?} reaches pocket A",
            (m.from, m.to)
        );
    }
}

/// Posts whose tops are Z-2 and Z-5 on a block floor at Z-10.
fn posts() -> Vec<Triangle> {
    let mut f = box_facets([0.0, 0.0, -12.0], [80.0, 40.0, -10.0]);
    f.extend(box_facets([8.0, 8.0, -10.0], [22.0, 22.0, -2.0]));
    f.extend(box_facets([40.0, 8.0, -10.0], [54.0, 22.0, -5.0]));
    f
}

fn post_footprint() -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(80.0, 0.0),
            Point2::new(80.0, 40.0),
            Point2::new(0.0, 40.0),
        ])
        .unwrap(),
    ])
    .unwrap()
}

#[test]
fn a_flat_within_the_allowance_of_a_ladder_plane_is_not_a_second_full_lap() {
    let mut p = params(0.3);
    p.bottom_z = -10.0;
    p.top_z = 0.0;
    let path = pocket3d(&posts(), &post_footprint(), &p).expect("posts plan");
    // Post top Z-5 plus 0.3 leave is Z-4.7. The ladder plane Z-5 is 0.3
    // under it. That plane must not cut the post (x 40..54, y 8..22).
    // The tool band is one radius, so the kept lap stays outside x 35..59.
    let on_post: Vec<_> = feed_at(&path, -5.0)
        .filter(|m| m.to.x > 35.0 && m.to.x < 59.0 && m.to.y > 3.0 && m.to.y < 27.0)
        .collect();
    assert!(
        on_post.is_empty(),
        "Z-5 still laps the post that Z-4.7 already finishes: {on_post:?}"
    );
    assert!(
        feed_at(&path, -5.0).any(|m| m.to.x < 30.0),
        "Z-5 still cuts the floor away from the post"
    );
    assert!(
        feed_at(&path, -4.7).any(|m| m.to.x > 40.0 && m.to.x < 54.0),
        "Z-4.7 cuts the post top"
    );
}
