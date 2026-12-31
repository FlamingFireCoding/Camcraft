//! Tests of the spindle nose against the stock (#10179); our own shapes. The block, the channel and the two tools are those of the
//! issue, and each depth is read a second time from the numbers of the shape.

use super::*;
use crate::cl::ArcPlane;
use crate::geo2d::Point2;
use crate::geometry::cube;
use crate::stock_sim::simulate;
use crate::tools::ToolGeom;

const NOSE_R: f64 = 45.0;
const TOP: f64 = 100.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The end mill of the issue: 70 mm from the tip to the nose, and `more`.
fn mill(more: f64) -> Cutter {
    Cutter::flat(&ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 5.0, shank_len: 15.0 + more, holder_radius: 15.0, holder_len: 30.0 })
}

fn nose(more: f64) -> Nose {
    Nose::on(&mill(more), NOSE_R, 0.01)
}

const OWN: OwnCut = OwnCut { radius: 5.0, ball: false, cone: None, corner: None, lift: 0.0 };

/// The block of the issue, 100 x 120 x 100.
fn block(cell: f64) -> Dexel {
    Dexel::from_facets(&cube(p(-50.0, -60.0, 0.0), p(50.0, 60.0, TOP)).facets, cell).expect("a block")
}

/// The block with a channel along Y of half width `half` down to `floor`.
fn channel(half: f64, floor: f64, cell: f64) -> Dexel {
    let mut dex = block(cell);
    let moves = [feed(p(0.0, -200.0, floor), p(0.0, 200.0, floor))];
    simulate(&mut dex, &[SimOp { moves: &moves, radius: half, ball: false, cone: None, corner: None }]).expect("the channel");
    dex
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, None)
}

fn rapid(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Rapid, a, b, None)
}

/// The second slot of the issue at `z`, with its way in and out `end` mm from the middle.
fn slot_from(end: f64, z: f64) -> Toolpath {
    let (a, b) = (p(0.0, -end, z), p(0.0, end, z));
    Toolpath::new(vec![rapid(p(0.0, -end, 120.0), a), feed(a, b), rapid(b, p(0.0, end, 120.0))])
}

/// The nose is beside the block at the two ends.
fn slot(z: f64) -> Toolpath {
    slot_from(110.0, z)
}

fn read(nose: Nose, path: &Toolpath, stock: &Dexel) -> NoseRead {
    nose.read(path, Some(&OWN), stock).expect("a read")
}

#[test]
fn the_nose_of_the_issue_goes_22_mm_into_the_walls() {
    let NoseRead::Meets(hit) = read(nose(0.0), &slot(8.0), &channel(30.0, 10.0, 0.6)) else { panic!("a hit") };
    assert_eq!(hit.at, 1, "the cut, and not the way in beside the block");
    assert!((hit.deep - 22.0).abs() < 1e-6, "{hit:?}");
    // The way in 20 mm from the block is under the nose too: a rapid is read as a cut is.
    assert!(matches!(read(nose(0.0), &slot_from(80.0, 8.0), &channel(30.0, 10.0, 0.6)), NoseRead::Meets(h) if h.at == 0 && (h.deep - 22.0).abs() < 1e-6));
}

#[test]
fn a_long_tool_a_wide_channel_and_no_channel_ahead() {
    let path = slot(8.0);
    assert_eq!(read(nose(22.0), &path, &channel(30.0, 10.0, 0.6)), NoseRead::Clear, "the nose is on the top");
    assert!(matches!(read(nose(21.9), &path, &channel(30.0, 10.0, 0.6)), NoseRead::Meets(h) if (h.deep - 0.1).abs() < 1e-6));
    assert_eq!(read(nose(0.0), &path, &channel(46.0, 10.0, 0.6)), NoseRead::Clear, "1 mm of air on each side");
    assert!(matches!(read(nose(0.0), &path, &channel(44.0, 10.0, 0.6)), NoseRead::Meets(_)), "1 mm in each wall");
}

/// A wall closer to the nose than a cell can tell is never clear, and a finer cell tells it.
#[test]
fn a_wall_in_the_cell_is_near() {
    let path = slot(8.0);
    let mut seen = [false; 2];
    for k in 1..40 {
        let gap = 0.05 * f64::from(k);
        for (i, cell) in [1.0, 0.1].into_iter().enumerate() {
            match read(nose(0.0), &path, &channel(NOSE_R + gap, 10.0, cell)) {
                NoseRead::Meets(_) => panic!("{gap} mm of air is no hit, cell {cell}"),
                NoseRead::Near(_) => seen[i] = true,
                NoseRead::Clear => assert!(gap > 0.0),
            }
        }
        let stock = channel(NOSE_R - gap, 10.0, 0.1);
        assert_ne!(read(nose(0.0), &path, &stock), NoseRead::Clear, "{gap} mm in the wall");
    }
    assert!(seen[0], "a coarse cell cannot tell");
    assert_eq!(read(nose(0.0), &path, &channel(NOSE_R + 0.2, 10.0, 0.1)), NoseRead::Clear);
}

/// The path that clears a floor makes room for its nose. Beside the edge of the block the nose is over nothing.
#[test]
fn the_own_cuts_and_the_edge_make_room() {
    let z = 25.0;
    // Rows along Y from outside of the block to X 50, at most 4 mm apart, in levels of 5 mm: the nose is never under the top.
    let mut moves = Vec::new();
    let level = |z: f64, moves: &mut Vec<Move>| {
        for k in 0..=30 {
            let x = -60.0 + 4.0 * f64::from(k);
            moves.push(rapid(p(x, -70.0, 150.0), p(x, -70.0, z)));
            moves.push(feed(p(x, -70.0, z), p(x, 70.0, z)));
            moves.push(rapid(p(x, 70.0, z), p(x, 70.0, 150.0)));
        }
    };
    level(35.0, &mut moves);
    level(z, &mut moves);
    let path = Toolpath::new(moves);
    assert_eq!(read(nose(0.0), &path, &block(0.6)), NoseRead::Clear);
    // The deep level alone has the block round it.
    let deep = Toolpath::new(path.moves.iter().skip(93).copied().collect());
    assert!(matches!(read(nose(0.0), &deep, &block(0.6)), NoseRead::Meets(_)));
    // The path is no cutter here: nothing goes away.
    assert!(matches!(nose(0.0).read(&path, None, &block(0.6)), Some(NoseRead::Meets(_))));

    let beside = |x: f64| Toolpath::new(vec![feed(p(x, -80.0, 8.0), p(x, 80.0, 8.0))]);
    assert_eq!(read(nose(0.0), &beside(96.0), &block(0.6)), NoseRead::Clear);
    assert!(matches!(read(nose(0.0), &beside(94.0), &block(0.6)), NoseRead::Meets(_)));
}

/// A closed pocket, a drilled hole, a helix and an arc in a vertical plane.
#[test]
fn each_shape_of_a_move_is_read() {
    let deep = |path: &Toolpath, stock: &Dexel| match read(nose(0.0), path, stock) {
        NoseRead::Meets(hit) => hit.deep,
        other => panic!("{other:?}"),
    };
    let hole = Toolpath::new(vec![rapid(p(0.0, 0.0, 120.0), p(0.0, 0.0, 102.0)), feed(p(0.0, 0.0, 102.0), p(0.0, 0.0, 20.0))]);
    assert!((deep(&hole, &block(0.6)) - 10.0).abs() < 1e-6);
    let round = |z0: f64, z1: f64| {
        let run = Move::new(MoveKind::Feed, p(10.0, 0.0, z0), p(-10.0, 0.0, z1), None);
        Toolpath::new(vec![run.with_arc(Point2::new(0.0, 0.0), true)])
    };
    assert!((deep(&round(40.0, 20.0), &channel(30.0, 0.0, 0.6)) - 10.0).abs() < 0.5);
    assert_eq!(read(nose(0.0), &round(40.0, 30.0), &channel(30.0, 0.0, 0.6)), NoseRead::Clear);
    // The two ends are over the stock, and the middle of the arc is 20 mm under them.
    let dip = [true, false].map(|ccw| {
        let run = Move::new(MoveKind::Feed, p(-20.0, 0.0, 40.0), p(20.0, 0.0, 40.0), None);
        Toolpath::new(vec![run.with_arc_in(Point2::new(0.0, 40.0), ccw, ArcPlane::Xz)])
    });
    let low = |path: &Toolpath| path.moves[0].segments3(1e-3).iter().map(|(a, _)| a.z).fold(f64::INFINITY, f64::min);
    let dip = dip.iter().find(|path| low(path) < 25.0).expect("fixture: one of the two goes down");
    assert!(nose(0.0).goes_under(dip, TOP));
    assert!((deep(dip, &channel(30.0, 0.0, 0.6)) - 10.0).abs() < 0.5);
}

#[test]
fn what_cannot_be_read_is_not_clear() {
    let stock = channel(30.0, 10.0, 0.6);
    let mut leans = slot(8.0);
    leans.moves[1].axis = Some([0.0, 0.5, 0.75_f64.sqrt()]);
    assert_eq!(nose(0.0).read(&leans, Some(&OWN), &stock), None);
    let mut lost = slot(8.0);
    lost.moves[1].to.x = f64::NAN;
    assert_eq!(nose(0.0).read(&lost, Some(&OWN), &stock), None);
    lost.moves[1].to = p(0.0, 80.0, f64::NAN);
    assert!(nose(0.0).goes_under(&lost, TOP));
    assert_eq!(nose(0.0).read(&slot(8.0), Some(&OwnCut { radius: f64::NAN, ..OWN }), &stock), None);
    assert_eq!(Nose { radius: f64::INFINITY, ..nose(0.0) }.read(&slot(8.0), None, &stock), None);
}

/// The stock can be larger than its field by the size under 0.
#[test]
fn an_allowance_under_0_makes_the_nose_larger() {
    let stock = channel(30.0, 10.0, 0.6);
    let with = |allow: f64, more: f64| Nose::on(&mill(more), NOSE_R, allow).read(&slot(8.0), Some(&OWN), &stock);
    assert_eq!(with(0.0, 22.0), Some(NoseRead::Clear));
    assert!(matches!(with(-0.5, 22.4), Some(NoseRead::Meets(_))));
    assert_eq!(with(-0.5, 22.5), Some(NoseRead::Clear));
}

#[test]
fn a_leaning_nose_is_named_only_at_the_block() {
    let b = Aabb { min: p(-50.0, -60.0, 0.0), max: p(50.0, 60.0, TOP) };
    let at = |tip: Point3, axis: [f64; 3]| {
        let path = Toolpath::new(vec![Move { axis: Some(axis), ..feed(tip, tip) }]);
        nose(0.0).leans_into(&path, 110.0, &b)
    };
    let (s, c) = 30f64.to_radians().sin_cos();
    assert!(at(p(0.0, 0.0, 10.0), [s, 0.0, c]), "70 mm along the tool is Z 70.6 less the half width");
    assert!(!at(p(0.0, 0.0, 95.0), [s, 0.0, c]));
    assert!(!at(p(50.0, 0.0, 50.0), [1.0, 0.0, 0.0]), "the nose is beside the block");
}

/// The middle of a face over the block says nothing of a nose with no stated width: 45 degrees over, its low side is under the top.
#[test]
fn a_leaning_nose_of_no_stated_width_is_clear_of_no_block_that_its_face_can_reach() {
    let b = Aabb { min: p(-50.0, -60.0, 0.0), max: p(50.0, 60.0, TOP) };
    let c = std::f64::consts::FRAC_1_SQRT_2;
    let at = |tip: Point3, axis: [f64; 3]| Toolpath::new(vec![Move { axis: Some(axis), ..feed(tip, tip) }]);
    let bare = Nose { radius: 0.0, ..nose(0.0) };
    let path = at(p(-30.0, 0.0, 55.0), [c, 0.0, c]);
    assert!(55.0 + 70.0 * c > TOP && !bare.leans_into(&path, 0.0, &b), "the middle of the face is over the block");
    assert!(nose(0.0).leans_into(&path, 110.0, &b), "a nose of 90 there is not");
    // The far corner of the block is (80 + 45) cos 45 = 88 mm along the tool from this tip, and the face is at 70.
    assert!(bare.any_width_leans_into(&path, &b));
    // 30 mm further on it is (50 + 45) cos 45 = 67 mm: the plane of the face is past the block, and no width reaches it.
    assert!(!bare.any_width_leans_into(&at(p(0.0, 0.0, 55.0), [c, 0.0, c]), &b));
    // Upright, the rule is the one of an upright tool.
    for z in [20.0, 29.9, 30.0, 40.0] {
        let path = at(p(0.0, 0.0, z), [0.0, 0.0, 1.0]);
        assert_eq!(bare.any_width_leans_into(&path, &b), bare.goes_under(&path, TOP), "Z {z}");
    }
}

/// A first feed that goes up starts under the top, and its end is over it.
#[test]
fn the_start_of_a_first_feed_counts() {
    let up = |kind| Toolpath::new(vec![Move::new(kind, p(0.0, 0.0, 8.0), p(0.0, 0.0, 120.0), None)]);
    assert!(nose(0.0).goes_under(&up(MoveKind::Feed), TOP));
    assert!(matches!(read(nose(0.0), &up(MoveKind::Feed), &channel(30.0, 8.0, 0.6)), NoseRead::Meets(h) if h.at == 0));
    assert!(!nose(0.0).goes_under(&up(MoveKind::Rapid), TOP), "where a first rapid comes from is not known");
}
