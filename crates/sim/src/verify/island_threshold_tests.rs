// Provenance: our own fixtures (cubes and a pyramid) for issue #9327.
use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::{Point3, cube};
use crate::verify::column_top::tests::overhang;
use crate::verify::types::{ToolGeom, VerifyContext};

#[test]
fn each_start_finds_the_one_step() {
    for len in [0usize, 1, 2, 3, 7, 64, 100] {
        for step in 0..=len {
            for start in 0..=len + 2 {
                let holds = |k: usize| {
                    assert!(k < len, "read past the list: {k} of {len}");
                    k < step
                };
                assert_eq!(threshold_from(start, len, &holds), step, "len {len}, start {start}");
            }
        }
    }
}

/// A pyramid 60 mm wide and 30 high on a 100 mm plate (Z -2 to 0).
fn part() -> Vec<Triangle> {
    let p = Point3::new;
    let (base, plate) = ([(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)], [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
    let mut f = Vec::new();
    for k in 0..4 {
        let (a, b, c, d) = (base[k], base[(k + 1) % 4], plate[k], plate[(k + 1) % 4]);
        f.push(Triangle::new(p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(50.0, 50.0, 30.0)));
        f.push(Triangle::new(p(c.0, c.1, 0.0), p(d.0, d.1, 0.0), p(b.0, b.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, 0.0), p(b.0, b.1, 0.0), p(a.0, a.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, -2.0), p(d.0, d.1, -2.0), p(d.0, d.1, 0.0)));
        f.push(Triangle::new(p(c.0, c.1, -2.0), p(d.0, d.1, 0.0), p(c.0, c.1, 0.0)));
    }
    f.push(Triangle::new(p(0.0, 0.0, -2.0), p(100.0, 100.0, -2.0), p(100.0, 0.0, -2.0)));
    f.push(Triangle::new(p(0.0, 0.0, -2.0), p(0.0, 100.0, -2.0), p(100.0, 100.0, -2.0)));
    f
}

/// The answers of the search over a grid of points against 1,000 planes up from
/// `z0`, next to the halving of the whole list on a rest of its own, and the
/// sections that each asked. The first section that failed must be the same too.
fn both(model: &[Triangle], z0: f64, mode: Mode) -> (usize, usize, usize) {
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext { region: &region, model: Some(model), tool: &tool, mode, stock_top_z: 31.0, clearance_z: 40.0, ..Default::default() };
    let moves = (0..1000)
        .map(|k| z0 + f64::from(k) * 0.031)
        .map(|z| Move::new(MoveKind::Feed, Point3::new(-9.0, 0.0, z), Point3::new(-9.0, 9.0, z), Some(500.0)))
        .collect();
    let path = Toolpath { moves, ..Toolpath::default() };
    let (rest, old) = (Rest::new(&path, &cx, 0.01, &[]), Rest::new(&path, &cx, 0.01, &[]));
    let mut points = 0;
    for ix in 0..36 {
        for iy in 0..36 {
            let q = Point2::new(-3.13 + 2.97 * f64::from(ix), -3.29 + 2.99 * f64::from(iy));
            let got = rest.island_threshold(q);
            assert_eq!(got, old.threshold_halved(model, q), "{q:?}");
            points += 1;
        }
    }
    assert_eq!(rest.failed_slice(), old.failed_slice());
    (points, rest.threshold.probes.get(), old.threshold.probes.get())
}

/// #9327: the reported job read about 14 sections for each point, and each point
/// of each plane asks. Over a plain part two or three sections are sufficient.
#[test]
fn a_plain_part_reads_three_sections_for_a_point_and_not_one_for_each_halving() {
    let (points, fast, slow) = both(&part(), 0.0, Mode::Area);
    assert!(fast <= 3 * points, "{fast} sections for {points} points");
    assert!(slow >= 9 * points, "the halving reads {slow}");
}

/// Under a roof the sections hold the point low and high and not between, so
/// the answer depends on the planes that are read: it must stay the halving's.
#[test]
fn an_overhang_keeps_the_answers_of_the_halving() {
    let roof = overhang(|x, y, z| Point3::new(10.0 + 4.0 * x, 10.0 + 8.0 * y, 2.0 * z));
    let ((_, plain, _), (_, fast, slow)) = (both(&part(), 0.0, Mode::Area), both(&roof, 0.0, Mode::Area));
    assert!(fast < slow && fast > plain + 1000, "the columns with the roof are halved: {fast} of {slow}, {plain} without it");
}

/// Review of #9980: law (c) does not read each plane in these modes, so a plane
/// that this search leaves out could take a refusal away.
#[test]
fn a_mode_that_does_not_read_each_plane_is_halved() {
    for mode in [Mode::Engrave, Mode::Carve, Mode::Radial, Mode::Rotary, Mode::Revolve, Mode::Undercut] {
        let (_, fast, slow) = both(&part(), 0.0, mode);
        assert_eq!(fast, slow, "{mode:?}");
    }
    for mode in [Mode::Area, Mode::Boundary, Mode::Cone, Mode::Envelope] {
        let (_, fast, slow) = both(&part(), 0.0, mode);
        assert!(3 * fast < slow, "{mode:?}: {fast} of {slow}");
    }
}

/// Review of #9980: walls with no lids give solid sections with no facet over or
/// under the points in them. The deepest cuts are below the part.
#[test]
fn a_mesh_that_is_not_one_shell_keeps_the_answers_of_the_halving() {
    let block = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 20.0)).facets;
    let walls: Vec<Triangle> = block.iter().filter(|t| t.normal().z.abs() < 0.5).copied().collect();
    let no_lid: Vec<Triangle> = block.iter().filter(|t| t.normal().z < 0.5).copied().collect();
    let no_floor: Vec<Triangle> = block.iter().filter(|t| t.normal().z > -0.5).copied().collect();
    assert_eq!((walls.len(), no_lid.len(), no_floor.len()), (8, 10, 10));
    let mut one_wall_facet_missing = block.to_vec();
    one_wall_facet_missing.retain(|t| *t != walls[0]);
    let mut pyramid = part();
    pyramid.remove(0);
    let two_sided: Vec<Triangle> = walls.iter().flat_map(|t| [*t, Triangle::new(t.a, t.c, t.b)]).collect();
    for (name, model) in [("walls", walls), ("walls with two sides", two_sided), ("no lid", no_lid), ("no floor", no_floor), ("a wall facet", one_wall_facet_missing), ("a side", pyramid)] {
        let (points, fast, slow) = both(&model, -3.0, Mode::Area);
        assert_eq!(fast, slow, "{name}: it is halved at each of the {points} points");
    }
}

/// #9658: a plunge or a slope is sorted by its deeper end among the cuts. The height up to which the part
/// holds a point stays that of the level cuts beside it, and no cut that ends over the part is left out.
#[test]
fn a_plunge_and_a_slope_do_not_hide_the_planes_between_their_ends() {
    let model = part();
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cx = VerifyContext { region: &region, model: Some(&model), tool: &tool, mode: Mode::Area, stock_top_z: 31.0, clearance_z: 40.0, ..Default::default() };
    let feed = |a: (f64, f64), b: (f64, f64)| Move::new(MoveKind::Feed, Point3::new(-9.0, a.0, a.1), Point3::new(-9.0, b.0, b.1), Some(500.0));
    let level = || (0..300).map(|k| 0.1 * f64::from(k)).map(|z| feed((0.0, z), (9.0, z)));
    let path = |first: Vec<Move>| Toolpath { moves: first.into_iter().chain(level()).collect(), ..Toolpath::default() };
    let (plain, with) = (path(Vec::new()), path(vec![feed((0.0, 30.5), (0.0, -1.0)), feed((0.0, -1.0), (9.0, 30.5))]));
    let (plain, with) = (Rest::new(&plain, &cx, 0.01, &[]), Rest::new(&with, &cx, 0.01, &[]));
    for ix in 0..36 {
        for iy in 0..36 {
            let q = Point2::new(-3.13 + 2.97 * f64::from(ix), -3.29 + 2.99 * f64::from(iy));
            let part = with.part_under(with.island_threshold(q));
            // The deeper ends are at Z -1, in the plate: a point over it has at least that plane.
            assert_eq!(part.max(-1.0), plain.part_under(plain.island_threshold(q)).max(-1.0), "{q:?}");
            for rest in [&plain, &with] {
                let from = rest.island_threshold(q);
                let part = rest.part_under(from);
                let first = rest.first_open(from);
                let open = rest.cut().iter().enumerate().find(|(k, c)| (*k < first || c.z_max() <= part) && !rest.island_holds(&model, c.z_max(), q, c.move_idx));
                assert!(open.is_none(), "{q:?}: {open:?} is left out");
            }
        }
    }
}

/// #9658 with the review of #9980: walls with no lids have no section under them, so a cut there must not
/// clear the stock over the part. Each reader of the column says the same, with a flat end and a ball.
#[test]
fn a_cut_under_walls_with_no_lids_clears_nothing_over_them() {
    let block = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 9.5)).facets;
    let walls: Vec<Triangle> = block.iter().filter(|t| t.normal().z.abs() < 0.5).copied().collect();
    // With its floor, the one facet over a point in the block is the floor.
    let floor: Vec<Triangle> = block.iter().filter(|t| t.normal().z < 0.5).copied().collect();
    assert_eq!((walls.len(), floor.len()), (8, 10));
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 30.0 };
    let feed = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(500.0));
    let p = Point3::new;
    let mut moves: Vec<Move> = [8.0, 6.0, 4.0, 2.0].map(|z| feed(p(5.0, 5.0, z), p(95.0, 5.0, z))).to_vec();
    moves.push(feed(p(40.0, 50.0, 12.0), p(40.0, 50.0, -1.0)));
    moves.push(feed(p(40.0, 50.0, -1.0), p(60.0, 50.0, -1.0)));
    let path = Toolpath { moves, ..Toolpath::default() };
    for corner_r in [0.0, 3.0] {
        let cutter = crate::verify::Cutter { corner_r, ..crate::verify::Cutter::flat(&tool) };
        for (name, model) in [("walls", &walls), ("walls and floor", &floor), ("closed", &block.to_vec())] {
            let cx = VerifyContext { region: &region, model: Some(model), tool: &tool, cutter: Some(cutter), mode: Mode::Area, stock_top_z: 10.0, clearance_z: 12.0, ..Default::default() };
            let rest = Rest::new(&path, &cx, 0.01, &[]);
            for q in [Point2::new(50.0, 50.0), Point2::new(55.0, 51.5)] {
                assert_eq!(rest.surface_before(q, 6), 10.0, "{name}, corner {corner_r}, {q:?}");
                assert_eq!(rest.surface_steps(q).before(6), 10.0, "{name}, corner {corner_r}, {q:?}: the steps");
                // A cut is asked alone too, as the capsule read does.
                for z in [2.0, 3.1, 6.0, 9.4] {
                    assert_eq!(rest.opened(&Cut::flat(q, q, z, 0), q, z, 0), None, "{name}, corner {corner_r}, {q:?}: a cut at Z{z}");
                }
            }
        }
    }
}

/// #9658: a ball 1 mm under the top of a block, with its flank over it. The cut of an upright ball cleared the
/// stock on the block. The height of a cut that leaned is not known, so the section at its plane decides.
#[test]
fn a_cut_of_unknown_shape_clears_no_stock_over_the_part_beside_it() {
    let block = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 5.0)).facets.to_vec();
    let ring = [(-20.0, -20.0), (40.0, -20.0), (40.0, 40.0), (-20.0, 40.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 5.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 15.0, holder_len: 30.0 };
    let cutter = Some(crate::verify::Cutter { corner_r: 3.0, ..crate::verify::Cutter::flat(&tool) });
    let cx = VerifyContext { region: &region, model: Some(&block), tool: &tool, cutter, mode: Mode::Envelope, stock_top_z: 9.0, ..Default::default() };
    let left = |axis: Option<[f64; 3]>| {
        let feed = Move { axis, ..Move::new(MoveKind::Feed, Point3::new(-2.0, 0.0, 4.0), Point3::new(-2.0, 20.0, 4.0), Some(500.0)) };
        let path = Toolpath { moves: vec![feed], ..Toolpath::default() };
        Rest::new(&path, &cx, 0.01, &[]).surface_before(Point2::new(0.9, 10.0), 1)
    };
    let ball = 4.0 + 3.0 - (9.0_f64 - 2.9 * 2.9).sqrt();
    assert!((left(None) - ball).abs() < 1e-9, "upright: {} is not {ball}", left(None));
    assert_eq!(left(Some([0.0, 0.1, 0.995])), 9.0, "it leaned");
}
