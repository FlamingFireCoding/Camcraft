//! The replay's stroke input (#5013, round-4 blocker 1): the GUI's
//! replay timeline reads the machine through
//! `Traverse::from_machine(&posting::machine_value)` - the mirror,
//! whose `travel` is an array `[lo, hi]` and whose `signConvention`
//! sits on each rotary. The strokes the replay's letter walk gets must
//! be the strokes the post's walk gets (`Machine::rotary_travel()`),
//! so the replay draws the branch the NC commands on a stroke-limited
//! machine: a stated +Z rapid, then a feed at A80 B170 on an A
//! -90..90 machine, replays and posts the SAME canonical pair - never
//! the nearer out-of-stroke A100 B-10.
//!
//! Provenance: RS-274 modal rotary words; the branch law is
//! `cl::pose`'s own. Gate map: covers `sim::Traverse::from_machine`
//! on the app's mirror, `cl::pose::letters` and `post::dump`.
//!
//! (A new top-level test file: the pin reads only app's re-exports,
//! and `posting.rs`'s world fixtures carry nothing it needs.)

use camcraft_app::cl::{Move, MoveKind, Toolpath, angles_to_axis, letters};
use camcraft_app::geometry::Point3;
use camcraft_app::post::{self, Dump};
use camcraft_app::posting;
use camcraft_app::sim::Traverse;

#[test]
fn the_replay_strokes_read_the_mirror_the_post_walks() {
    let mch = serde_json::json!({
        "general": { "model": "MIRROR STROKE HEAD" },
        "kinematics": { "default": { "parts": [
            { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": -90.0, "max": 90.0 } },
            { "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": -180.0, "max": 180.0 } }
        ] } }
    });
    let m = camcraft_app::machine::parse_mch(&mch.to_string()).expect("the machine parses");
    let mirror = posting::machine_value_for(&("mirror.mch".into(), Some(m.clone())));
    let tr = Traverse::from_machine(&mirror);
    assert_eq!(
        tr.rotary_travel.a,
        Some((-90.0, 90.0)),
        "the mirror's array travel reads: {:?}",
        tr.rotary_travel
    );
    assert_eq!(tr.rotary_travel.b, Some((-180.0, 180.0)));
    // The reviewer's path: a stated +Z rapid, then a feed at A80 B170.
    let pt = |z: f64| Point3 { x: 0.0, y: 0.0, z };
    let up = [0.0, 0.0, 1.0];
    let lean = angles_to_axis([80.0, 170.0, 0.0]).expect("a direction");
    let rapid = Move::new(MoveKind::Rapid, pt(50.0), pt(20.0), None).with_axis(up);
    let feed = Move::new(MoveKind::Feed, pt(20.0), pt(20.0), Some(600.0)).with_axis(lean);
    let moves = vec![rapid, feed];
    // The replay's walk, on the strokes from the mirror.
    let replay: Vec<[f64; 3]> = letters(&moves, &tr.rotary_travel)
        .iter()
        .map(|s| s.to)
        .collect();
    // The record's letters, from the post's own walk input.
    let d = Dump {
        op_name: "F1",
        tool_number: 1,
        tool_name: "BN-0600",
        tool_diameter: 6.0,
        rpm: 8000.0,
        clearance_z: 20.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        origin: [0.0; 3],
        stock: [-20.0, 20.0, -20.0, 20.0],
        stock_top_z: 0.0,
        rotary_travel: m.rotary_travel(),
        ..Default::default()
    };
    let records = post::dump(&Toolpath::new(moves), &d);
    let posted: Vec<[f64; 3]> = records
        .iter()
        .filter_map(|r| match r {
            post::cnc::Record::Move(mv) => mv.abc.map(|a| [a[0], a[1], a[2]]),
            _ => None,
        })
        .collect();
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert!(
        posted[0].iter().all(|v| v.abs() < 1e-9),
        "the #3300 opening zeros: {posted:?}"
    );
    assert!(
        posted[1]
            .iter()
            .zip([80.0, 170.0, 0.0])
            .all(|(a, b)| (a - b).abs() < 1e-6),
        "the canonical pair, never the out-of-stroke A100: {posted:?}"
    );
    assert_eq!(replay, posted, "the replay draws the posted letters");
}

/// #4500, the Done means on the shipped fixture: the replay of a pose
/// with A and B both turning shows (in `Seg::rot`) and TIMES the joint
/// angles the post's `chainAngles` solves - the same
/// `machine::tilt_chain::joint_angles` the travel check judges - not
/// the stream letters themselves. The machine file is the real
/// `assets/machines/tilthead.mch` head (A carries B), through the same
/// mirror `sim_script` feeds `Traverse::from_machine`.
///
/// Provenance: RS-274 modal rotary words; the joint law is
/// `cl::tilt_chain`'s, the post's own rule.
#[test]
fn the_tilthead_replay_turns_the_joint_angles_the_post_judges() {
    use camcraft_app::sim;
    let head = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch"),
    )
    .expect("read tilthead");
    let m = camcraft_app::machine::parse_mch(&head).expect("the tilthead parses");
    let tr = Traverse::from_machine(&posting::machine_value_for(&("tilthead.mch".into(), Some(m.clone()))));
    assert!(tr.chain.has_pair(), "the tilthead states the A/B pair");
    // The pose letters [10, 20]: the joint angles the check judges for
    // the same pose on this machine - not the letters.
    let judged = camcraft_app::machine::tilt_chain::joint_angles(&m, [10.0, 20.0, 0.0]).expect("the pose solves");
    assert!(
        (judged[0] - 10.0).abs() > 0.1 && (judged[1] - 20.0).abs() > 0.1,
        "on this head chain the joints differ from the letters: {judged:?}"
    );
    // A feed at that pose: linear 10 mm at 6000 (0.1 s), the rotary
    // leg paces the block on the joint change.
    let feed = Move::new(MoveKind::Feed, Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: 0.0, z: 0.0 }, Some(6000.0))
        .with_axis(angles_to_axis([10.0, 20.0, 0.0]).expect("a direction"));
    let tp = Toolpath::new(vec![feed]);
    let sc = sim::script([("F1", &tp)], &tr);
    let seg = &sc.segs[0];
    assert_eq!(seg.abc.1, [10.0, 20.0, 0.0], "the seg keeps the pose letters for the axis law");
    assert_eq!(seg.rot, Some(([0.0; 3], judged)), "the band shows the joint words: {:?}", seg.rot);
    // The leg time divides the JOINT change at the cut rate 2000
    // deg/min - never the letters' 20 deg = 0.6 s.
    let want = 60.0 * (judged[0] - 0.0).abs().max((judged[1] - 0.0).abs()) / 2000.0;
    assert!(
        (seg.rl - want).abs() < 1e-9 && (seg.secs - want).abs() < 1e-9,
        "the leg divides the joint change: rl {} secs {} want {want}",
        seg.rl,
        seg.secs
    );
    assert!(
        (seg.rl - 0.6).abs() > 1e-3,
        "the letter law would have said 0.6 s: {}",
        seg.rl
    );
    // The frame at the block's end carries the joint words the
    // transport readout shows.
    assert_eq!(sc.at(sc.total).rot, Some(judged));
}
