//! #5054: a control-compensated span's programmed moves stand on the
//! centre moves their anchors name, so a plasma THC lock that opens and
//! closes inside the span is written between the right programmed moves;
//! with no anchors such a lock is refused, never misplaced.

use crate::cl::{CompSide, CompSpan, ContourRole, Move, MoveKind, PlasmaCut, Signal, SignalSpan, Toolpath, TorchSpan};
use crate::geometry::Point3;
use crate::post::cnc::Record;
use crate::post::{dump, Dump};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A lit square side cut as four centre moves (1..=4: the lead-in, two
/// contour moves, the lead-out), programmed as three (the engage, one
/// contour move, the cancel), with a THC lock over centre moves 2..=3.
fn locked(anchors: Vec<usize>) -> Toolpath {
    let f = Some(1000.0);
    let moves = vec![
        Move::new(MoveKind::Rapid, p(0.0, -5.0, 5.0), p(0.0, -5.0, 0.0), None),
        Move::new(MoveKind::Feed, p(0.0, -5.0, 0.0), p(0.0, -1.0, 0.0), f),
        Move::new(MoveKind::Feed, p(0.0, -1.0, 0.0), p(5.0, -1.0, 0.0), f),
        Move::new(MoveKind::Feed, p(5.0, -1.0, 0.0), p(10.0, -1.0, 0.0), f),
        Move::new(MoveKind::Feed, p(10.0, -1.0, 0.0), p(10.0, -5.0, 0.0), f),
        Move::new(MoveKind::Rapid, p(10.0, -5.0, 0.0), p(10.0, -5.0, 5.0), None),
    ];
    let programmed = vec![
        Move::new(MoveKind::Feed, p(0.0, -5.0, 0.0), p(0.0, 0.0, 0.0), f),
        Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), Some(500.0)),
        Move::new(MoveKind::Feed, p(10.0, 0.0, 0.0), p(10.0, -5.0, 0.0), f),
    ];
    let mut t = Toolpath::new(moves);
    t.comps.push(CompSpan { side: CompSide::Right, radius: 1.0, wear: false, first: 1, last: 4, programmed, anchors });
    t.plasma = Some(PlasmaCut {
        kerf: 2.0,
        control_comp: true,
        torches: vec![TorchSpan { contour: 0, role: ContourRole::Outer, parent: None, on: 1, off: 4, small: None, tabbed: false }],
        signals: vec![SignalSpan { first: 2, last: 3, signal: Signal::ThcLock }],
        ..PlasmaCut::default()
    });
    t
}

/// The torch, compensation, lock and move records, in order.
fn story(t: &Toolpath) -> Vec<String> {
    dump(t, &Dump { op_name: "Plasma1", ..Dump::default() })
        .into_iter()
        .filter_map(|r| match r {
            Record::Torch(_) => Some("torch".to_owned()),
            Record::Comp { side: Some(_), .. } => Some("G42".to_owned()),
            Record::Comp { side: None, .. } => Some("G40".to_owned()),
            Record::Signal(g) => Some(if g.start { "lock" } else { "release" }.to_owned()),
            Record::Move(m) if m.kind == MoveKind::Feed => Some(format!("F{}", m.feed.unwrap_or(0.0))),
            Record::Warn { text } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn an_anchored_lock_stands_round_the_programmed_move_it_covers() {
    let t = locked(vec![1, 3, 4]);
    assert!(t.comps[0].is_sane(&t.moves));
    assert_eq!(story(&t), ["torch", "G42", "F1000", "lock", "F500", "release", "G40", "F1000", "torch"]);
}

#[test]
fn a_lock_inside_an_unanchored_span_is_refused() {
    let s = story(&locked(Vec::new()));
    assert!(s.iter().any(|l| l.contains("not anchored to its cut - refused")), "{s:?}");
}

#[test]
fn anchors_out_of_order_or_off_the_span_are_not_sane() {
    for bad in [vec![3, 1, 4], vec![1, 3], vec![0, 3, 4], vec![1, 3, 5]] {
        assert!(!locked(bad.clone()).comps[0].is_sane(&locked(bad.clone()).moves), "{bad:?}");
    }
}
