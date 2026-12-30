// Provenance: our own fixture (a foot under a roof) for issue #9658.
use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Loop;
use crate::geometry::Point3;
use crate::verify::column_top::tests::overhang;
use crate::verify::types::{Mode, ToolGeom, VerifyContext};
use crate::verify::{Cutter, cut_index::move_cuts};

/// The move in hand is no alibi under its high end when its tool leans: the lift of an upright
/// cutter does not say what it took on a slope. The completed moves are read so already.
#[test]
fn a_leaning_move_in_hand_clears_hidden_stock_at_its_high_end_only() {
    let ring = [(-5.0, -15.0), (25.0, -15.0), (25.0, 25.0), (-5.0, 25.0)].map(|(x, y)| Point2::new(x, y));
    let stock = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let part = overhang(Point3::new);
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 20.0 };
    let cx = VerifyContext {
        region: &stock,
        stock: Some(&stock),
        model: Some(&part),
        tool: &tool,
        cutter: Some(Cutter::flat(&tool)),
        mode: Mode::Envelope,
        stock_top_z: 12.0,
        gouge_tol: 0.01,
        ..Default::default()
    };
    // Under the roof and beside the foot. The tip is at Z3 over the point, and at Z5 at the high end.
    let p = Point2::new(15.0, 5.0);
    for (tilt, hidden) in [(0.0_f64, false), (0.35, true)] {
        let mut slope = Move::new(MoveKind::Feed, Point3::new(15.0, -10.0, 1.0), Point3::new(15.0, 20.0, 5.0), Some(500.0));
        slope.axis = Some([tilt.sin(), 0.0, tilt.cos()]);
        let partial = move_cuts(&slope, 0.01, 0);
        let path = Toolpath { moves: vec![slope], ..Toolpath::default() };
        let rest = Rest::new(&path, &cx, 0.01, &[]);
        let read = |h: f64, cuts: Option<&[Cut]>| rest.hidden_in_annulus(p, p, 1.0, 1.5, h, (0, cuts));
        assert!(read(3.5, None), "tilt {tilt}: the stock under the roof is there");
        assert_eq!(read(3.5, Some(&partial)), hidden, "tilt {tilt}");
        assert!(!read(5.1, Some(&partial)), "tilt {tilt}: over the high end");
    }
}
