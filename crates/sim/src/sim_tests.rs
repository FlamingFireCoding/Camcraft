    use super::*;
    use crate::cl::{Cycle, CycleKind};
    use crate::geo2d::Point2;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn near(a: Point3, b: Point3, tol: f64) -> bool {
        (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol && (a.z - b.z).abs() < tol
    }

    #[test]
    fn rapid_secs_take_the_slowest_axis() {
        let tr = Traverse {
            xy: 6000.0,
            z: 4000.0,
            ..Default::default()
        };
        // 60 mm XY arrives at 0.6 s; the 10 mm Z leg at 0.15 s - the
        // move is over at 0.6.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(60.0, 0.0, -10.0))) - 0.6).abs() < 1e-9);
        // A pure-Z move is paced by Z alone.
        assert!((tr.rapid_secs(delta(p(0.0, 0.0, 0.0), p(0.0, 0.0, 40.0))) - 0.6).abs() < 1e-9);
        assert_eq!(tr.rapid_secs(delta(p(5.0, 5.0, 5.0), p(5.0, 5.0, 5.0))), 0.0);
    }

    #[test]
    fn feed_time_is_distance_over_feed() {
        let tr = Traverse::default();
        let m = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), Some(500.0));
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 3.6).abs() < 1e-9); // 30 mm at 500 mm/min
        // A feed move that lost its feed word falls back to G0 pace.
        let lost = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(60.0, 0.0, 0.0), None);
        let (pl, rl) = move_legs(&lost, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
    }

    #[test]
    fn script_runs_a_path_end_to_end() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(10.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(10.0, 0.0, 10.0),
            p(10.0, 0.0, 0.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(20.0, 0.0, 0.0),
            Some(600.0),
        ));
        let sc = script([("C1", &t)], &tr);
        assert_eq!(sc.ops.len(), 1);
        assert_eq!(sc.segs.len(), 3);
        assert!(near(sc.at(0.0).pos, p(0.0, 0.0, 10.0), 1e-12));
        assert_eq!(sc.at(0.0).op, Some(0));
        assert!(!sc.at(0.0).done);
        // Mid-plunge is halfway down, and says its feed.
        let plunge = sc.segs[1].secs; // 60 s·mm/100 mm = 6.0
        assert!((plunge - 6.0).abs() < 1e-9);
        let f = sc.at(sc.cum[0] + plunge / 2.0);
        assert!((f.pos.z - 5.0).abs() < 1e-9);
        assert!(matches!(f.readout, Readout::Feed(v) if (v - 100.0).abs() < 1e-9));
        // The whole thing, then past the end.
        let e = sc.at(sc.total + 1.0);
        assert!(near(e.pos, p(20.0, 0.0, 0.0), 1e-9));
        assert!(e.done);
        assert_eq!(e.readout, Readout::Idle);
    }

    #[test]
    fn windows_never_overlap_and_boundaries_are_continuous() {
        // The cum[i] contract at(): at a boundary t == cum[i], the
        // next segment's from wins - and chaining makes that equal
        // the previous segment's to.
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 5.0), p(30.0, 0.0, 5.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(30.0, 0.0, 5.0),
            p(30.0, 40.0, 5.0),
            Some(1000.0),
        ));
        let sc = script([("A", &t)], &tr);
        let b = sc.at(sc.cum[0] - 1e-12);
        let c = sc.at(sc.cum[0]);
        assert!(near(b.pos, c.pos, 1e-6), "the boundary stands in one place");
        assert!(matches!(c.readout, Readout::Feed(_)), "after the boundary it cuts");
    }

    #[test]
    fn connector_rapids_join_operations() {
        let tr = Traverse::default();
        let mut a = Toolpath::default();
        a.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let mut b = Toolpath::default();
        b.moves.push(Move::new(
            MoveKind::Feed,
            p(50.0, 0.0, 0.0),
            p(60.0, 0.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("A", &a), ("B", &b)], &tr);
        assert_eq!(sc.segs.len(), 3); // move, connector, move
        assert_eq!(sc.segs[1].op, 1); // connector arrives for B
        assert_eq!(sc.segs[1].feed, None);
        assert!((sc.segs[1].secs - 0.4).abs() < 1e-9); // 40 mm XY at 6000
        assert_eq!(sc.at(0.0).op, Some(0));
        assert_eq!(sc.at(sc.total - 1e-9).op, Some(1));
    }

    #[test]
    fn dwell_sits_after_the_move_that_reaches_bottom() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 10.0), None));
        t.moves.push(Move::new(
            MoveKind::Plunge,
            p(0.0, 0.0, 10.0),
            p(0.0, 0.0, -5.0),
            Some(100.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(0.0, 0.0, -5.0),
            p(0.0, 0.0, 10.0),
            None,
        ));
        t.cycles.push(Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 10.0,
            bottom_z: -5.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 1.0,
            first_move: 0,
        });
        let sc = script([("D1", &t)], &tr);
        assert!((sc.segs[1].dwell - 1.0).abs() < 1e-12);
        // The dwell window belongs to the plunge's end: at its middle
        // the tool stands at the bottom and the readout says DWELL.
        let mid = sc.cum[1] - sc.segs[1].dwell / 2.0;
        let f = sc.at(mid);
        assert!(near(f.pos, p(0.0, 0.0, -5.0), 1e-12));
        assert!(matches!(f.readout, Readout::Dwell(v) if (v - 1.0).abs() < 1e-12));
        // And it shifted the retract's whole window later.
        assert!(sc.cum[2] > sc.cum[1]);
    }

    #[test]
    fn arc_positions_are_exact_on_the_circle() {
        let tr = Traverse::default();
        let mut t = Toolpath::default();
        // Quarter ccw arc, r = 10 about the origin, from +X to +Y.
        let m = Move::new(
            MoveKind::Feed,
            p(10.0, 0.0, 0.0),
            p(0.0, 10.0, 0.0),
            Some(100.0 * 10.0 * PI / 2.0), // arc length × 100: secs = 0.6
        )
        .with_arc(Point2::new(0.0, 0.0), true);
        let (pl, rl) = move_legs(&m, &tr, [0.0; 3]);
        assert!((pl.max(rl) - 0.6).abs() < 1e-9);
        t.moves.push(m);
        let sc = script([("A", &t)], &tr);
        let a = sc.at(0.0);
        let m2 = sc.at(0.3);
        let b = sc.at(0.6);
        assert!(near(a.pos, p(10.0, 0.0, 0.0), 1e-9));
        assert!(
            near(m2.pos, p(10.0 / 2f64.sqrt(), 10.0 / 2f64.sqrt(), 0.0), 1e-9),
            "the halfway point is 45 degrees, not a chord midpoint"
        );
        assert!(near(b.pos, p(0.0, 10.0, 0.0), 1e-9));
        // The circle: every sample keeps its radius.
        for k in 0..=10 {
            let r = sc.at(0.6 * k as f64 / 10.0);
            let rr = (r.pos.x * r.pos.x + r.pos.y * r.pos.y).sqrt();
            assert!((rr - 10.0).abs() < 1e-9);
        }
    }

    #[test]
    fn thread_dip_playback_interpolates_radius_at_interior_points() {
        for ccw in [false, true] {
            let from = p(5.6, 0.0, 20.0);
            let to = p(-5.9, 0.0, 19.0);
            let arc = Some(ArcMove::xy(Point2::new(0.0, 0.0), ccw));
            for f in [0.25, 0.5, 0.75] {
                let q = point_along(from, to, arc, f);
                let radius = 5.6 + 0.3 * f;
                let angle = if ccw { PI * f } else { -PI * f };
                assert!(near(q, p(radius * angle.cos(), radius * angle.sin(), 20.0 - f), 1e-10),
                    "playback must agree with the posted linear radius ramp at {f}: {q:?}");
            }
            assert!(near(point_along(from, to, arc, 0.5),
                p(0.0, if ccw { 5.75 } else { -5.75 }, 19.5), 1e-10));
        }
    }

    #[test]
    fn empty_and_pathological_input_stay_calm() {
        let tr = Traverse::default();
        let s = script([], &tr);
        assert_eq!(s.total, 0.0);
        assert_eq!(s.at(1.0).readout, Readout::Idle);
        assert!(s.at(1.0).done);
        let empty = Toolpath::default();
        assert!(script([("E", &empty)], &tr).segs.is_empty());
        // Non-finite moves stand in as no motion: the position never
        // goes NaN, no time passes, nothing panics.
        let mut bad = Toolpath::default();
        bad.moves.push(Move::new(
            MoveKind::Rapid,
            p(1.0, 2.0, 3.0),
            p(f64::NAN, 0.0, 0.0),
            None,
        ));
        bad.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 2.0, 3.0),
            Some(100.0),
        ));
        let sc = script([("X", &bad)], &tr);
        assert_eq!(sc.segs.len(), 2); // alignment kept: one seg per move
        assert_eq!(sc.segs[0].secs, 0.0);
        assert_eq!(sc.total, 0.0);
        let f = sc.at(1e9);
        assert!(near(f.pos, p(1.0, 2.0, 3.0), 1e-12));
        assert!(f.done);
        // A path starting nowhere finite is left out entirely, loudly.
        let mut rot = Toolpath::default();
        rot.moves.push(Move::new(
            MoveKind::Feed,
            p(f64::NAN, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            Some(100.0),
        ));
        let sc = script([("R", &rot)], &tr);
        assert!(sc.is_empty());
        assert_eq!(sc.at(0.0).readout, Readout::Idle);
    }

    #[test]
    fn traverse_reads_the_machine_file() {
        let m: Value =
            serde_json::from_str(include_str!("../../../assets/machines/3axis-vmc.mch")).unwrap();
        let tr = Traverse::from_machine(&m);
        assert_eq!(
            tr,
            Traverse {
                xy: 6000.0,
                z: 4000.0,
                rot: [RotRate::default(); 3],
                ..Default::default()
            }
        );
        assert_eq!(Traverse::from_machine(&Value::Null), Traverse::default());
    }

    #[test]
    fn from_machine_reads_the_mirror_keys() {
        // #5013: the app feeds `from_machine` the machine's own mirror
        // (`posting::machine_value`), whose `travel` is an array
        // `[lo, hi]` and whose `signConvention` sits on each rotary -
        // the shapes the mirror emits (`machine_rotary.rs`), not the
        // raw file's object and pointer forms.
        let m = serde_json::json!({
            "signConvention": "table_rh",
            "kinematics": { "static": { "axes": [], "rotaries": [
                { "letter": "A", "travel": [-90.0, 90.0], "signConvention": "tool_rh" },
                { "letter": "B", "travel": [-30.0, 120.0] }
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(
            tr.rotary_travel,
            crate::cl::RotaryTravel {
                a: Some((-90.0, 90.0)),
                b: Some((-120.0, 30.0)),
            },
            "the array travel reads; the rotary's own word wins, the machine's flips B"
        );
        // The legacy camel word and the object travel still read.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                { "letter": "A", "travel": { "min": -45.0, "max": 60.0 } }
            ] } },
            "signConvention": "TableRh"
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(tr.rotary_travel, crate::cl::RotaryTravel { a: Some((-60.0, 45.0)), b: None });
    }

    // ---- M5.1 stage G: the kinematic timeline ----------------------------

    #[test]
    fn a_tilthead_file_turns_the_rotary_slots() {
        // The parts-tree machine: A and B state 5000 deg/min rapid,
        // 2000 normal, through the mirror's rotary speeds block -
        // parsed here in the same static grammar the mirror emits.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "U", "type": "rotary"},
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert_eq!(tr.rot[0].rapid, Some(5000.0));
        assert_eq!(tr.rot[0].normal, Some(2000.0));
        assert_eq!(tr.rot[1].rapid, Some(5000.0), "B turns too");
        assert_eq!(tr.rot[2], RotRate::default(), "no C on this head");
    }

    #[test]
    fn a_stated_rapid_turns_the_letters_it_commands() {
        // #5013, the unified law: a stated-axis rapid commands letters
        // in the NC exactly as a stated cut does (the post's #3300
        // opening zeros, a stated lean's words), so the replay turns
        // to them, paced by its rapid rotary leg. A rapid stating NO
        // axis commands nothing and holds (`a_no_axis_rapid_holds`,
        // below).
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(30.0, 0.0, 10.0), None)
                .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start");
        assert_eq!(sc.segs[0].abc.1, [0.0, 90.0, 0.0], "the block commands B90, as the record writes it");
        // 90 deg at the rapid rate 5000 deg/min is 1.08 s, past the
        // 0.3 s of the linear leg - the turn paces the block.
        assert!((sc.segs[0].secs - 1.08).abs() < 1e-9, "the rapid paced its turn");
        assert!(sc.segs[0].rl > 0.0);
        let q = sc.at(0.15);
        assert!(q.axis[0] > 0.0, "the head is mid-turn during the rapid");
    }

    #[test]
    fn a_no_axis_rapid_holds() {
        // The modal law: a rapid that states no axis writes no words,
        // so the head holds its letters through the air and the seg
        // takes only its linear time.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()));
        t.moves.push(Move::new(MoveKind::Rapid, p(1.0, 0.0, 0.0), p(30.0, 0.0, 0.0), None));
        let sc = script([("A", &t)], &tr);
        assert_eq!(sc.segs[1].abc.0, sc.segs[1].abc.1, "the hold");
        assert_eq!(sc.segs[1].abc.1, sc.segs[0].abc.1, "the rapid carried the tilt");
        assert!(sc.segs[1].rl == 0.0, "no rotary leg");
    }

    #[test]
    fn the_head_turns_on_the_move_that_commands_it() {
        // The post's own motion model (fanuc_post's RTCP test): the
        // letters ride the block of the move that changes them, so a
        // coordinated G1 that ends posed 90 deg of B spends its turn
        // leg at the NORMAL rate - 90 deg at 2000 deg/min is 2.7 s,
        // pacing the whole move if the linear legs are quicker.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(30.0, 0.0, 0.0),
                Some(6000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 90.0, 0.0]).unwrap()),
        );
        let sc = script([("A", &t)], &tr);
        assert!((sc.segs[0].secs - 2.7).abs() < 1e-9, "the head paced the line");
        // Each family runs its own clock: the XY legs need 0.3 s of
        // the 2.7 s the head takes, so halfway through their leg the
        // table is at x = 15, and from 0.3 s on the position HOLDS at
        // the endpoint while B keeps turning - arrival, then a wait
        // for the slowest axis, exactly as the real axes do.
        let q = sc.at(0.15);
        assert!((q.pos.x - 15.0).abs() < 1e-9, "the linear legs pace themselves");
        assert!(
            (q.axis[0] - (90.0f64 * (0.15 / 2.7)).to_radians().sin()).abs() < 1e-12,
            "the head barely started"
        );
        let f = sc.at(0.5);
        assert!((f.pos.x - 30.0).abs() < 1e-9, "the fast legs hold");
        let g = sc.at(2.7 * 0.5);
        assert!((g.axis[0] - (45.0f64).to_radians().sin()).abs() < 1e-9, "B at 45 mid-turn");
        assert!((g.axis[2] - (45.0f64).to_radians().cos()).abs() < 1e-9);
        let e = sc.at(2.7);
        assert!(
            e.axis[0] > 1.0 - 1e-12 && e.axis[1].abs() < 1e-12 && e.axis[2].abs() < 1e-12,
            "the endpoint pose is the commanded one: {:?}",
            e.axis
        );
    }

    #[test]
    fn prismatic_programs_never_learn_the_head_moved() {
        // Stage G's purity law, the same shape every earlier stage
        // kept: no letters, no turn legs, no frame tilt - the axis
        // reads EXACTLY home through a whole 2.5-D program, and the
        // timelines are what they always were.
        let tr = Traverse {
            rot: [
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(5000.0),
                },
                RotRate::default(),
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 2.0), None));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(0.0, 0.0, 2.0),
            p(20.0, 0.0, 2.0),
            Some(1000.0),
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(20.0, 0.0, 2.0),
            p(20.0, 10.0, 2.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        for k in 0..=20 {
            let f = sc.at(sc.total * k as f64 / 20.0);
            assert_eq!(f.axis, [0.0, 0.0, 1.0], "a prismatic frame tilted at t={k}");
        }
        // The totals are the M1.6 arithmetic, untouched by the
        // rotary rates the same machine states: 8 mm Z rapid at 4000,
        // 20 mm and 10 mm feeds at 1000.
        let want = 60.0 * 8.0 / 4000.0 + 60.0 * 20.0 / 1000.0 + 60.0 * 10.0 / 1000.0;
        assert!((sc.total - want).abs() < 1e-9);
    }

    #[test]
    fn an_unposed_cut_holds_the_letters() {
        // The modal law, unified (#5013): a cut that states no axis
        // writes no words, so the machine KEEPS the held letters and
        // cuts at the pose it stands at - the same hold the post
        // record and the laws read; no turn is invented for it.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(3000.0),
                    rapid: None,
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(10.0, 0.0, 0.0),
                Some(1000.0),
            )
            .with_axis(crate::cl::angles_to_axis([0.0, 60.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(10.0, 0.0, 0.0),
            p(10.0, 5.0, 0.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(10.0, 5.0, 0.0),
            p(20.0, 5.0, 0.0),
            Some(1000.0),
        ));
        let sc = script([("P", &t)], &tr);
        // The letters ride an axis round-trip (60 deg -> vector ->
        // letters), so they speak with float accents: tolerance in,
        // exactness out of the comparison.
        let close = |a: [f64; 3], b: [f64; 3]| {
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
        };
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start of program");
        assert!(close(sc.segs[0].abc.1, [0.0, 60.0, 0.0]));
        // The rapid carries the tilt (post modal: no new word).
        assert!(close(sc.segs[1].abc.0, [0.0, 60.0, 0.0]) && sc.segs[1].abc.0 == sc.segs[1].abc.1);
        // The unposed cut HOLDS: the letters stay the tilt, and the
        // block takes only its linear time (10 mm at 1000 = 0.6 s).
        assert!(close(sc.segs[2].abc.0, [0.0, 60.0, 0.0]));
        assert!(close(sc.segs[2].abc.1, [0.0, 60.0, 0.0]), "the hold");
        assert!((sc.segs[2].secs - 0.6).abs() < 1e-9, "no turn leg was invented");
    }

    #[test]
    fn posed_replay_takes_the_near_branch_through_the_poles() {
        // #5013. Two posed moves either side of a pole: the tool turns
        // end over end, and the canonical B of the second move is the
        // mirror of the first. The controller keeps B modal and sweeps
        // A; a fresh canonical reading would sweep B the other way and
        // drive the replayed tool through the Z column.
        let tr = Traverse {
            rot: [
                RotRate {
                    normal: Some(1000.0),
                    rapid: None,
                },
                RotRate {
                    normal: Some(1000.0),
                    rapid: None,
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let axis1 = crate::cl::normalize_axis([0.001, 1.0, 0.0]);
        let axis2 = crate::cl::normalize_axis([-0.001, -1.0, 0.0]);
        let (Some(axis1), Some(axis2)) = (axis1, axis2) else {
            panic!("the test axes must state a direction");
        };
        let (canonical1, canonical2) = (
            crate::cl::axis_to_angles(axis1),
            crate::cl::axis_to_angles(axis2),
        );
        assert!(
            (canonical1[1] - canonical2[1]).abs() > 170.0,
            "the two canonical B readings must be opposite branches"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), Some(1000.0))
                .with_axis(axis1),
        );
        t.moves.push(
            Move::new(MoveKind::Feed, p(10.0, 0.0, 0.0), p(20.0, 0.0, 0.0), Some(1000.0))
                .with_axis(axis2),
        );
        let sc = script([("R", &t)], &tr);
        // The first frame is canonical, exactly as before this fix.
        assert!((sc.segs[0].abc.1[0] - canonical1[0]).abs() < 1e-12);
        assert!((sc.segs[0].abc.1[1] - canonical1[1]).abs() < 1e-12);
        // The second ends on the branch the first held: B stays modal.
        assert!(
            (sc.segs[1].abc.1[1] - sc.segs[0].abc.1[1]).abs() < 1e-9,
            "the replay changed B branch: {:?} -> {:?}",
            sc.segs[0].abc.1,
            sc.segs[1].abc.1
        );
        // Rebuild the SAME commanded axis from the non-canonical letters.
        let rebuilt = crate::cl::angles_to_axis(sc.segs[1].abc.1);
        assert!(rebuilt.is_some_and(|v| v[0] * axis2[0] + v[1] * axis2[1] + v[2] * axis2[2] > 1.0 - 1e-9));
        // Every replayed frame of the second move stays off the Z
        // column. The branch-flipped lerp would put it at Z at midway.
        let start = sc.cum[0];
        for k in 1..20 {
            let q = sc.at(start + sc.segs[1].secs * k as f64 / 20.0);
            assert!(
                q.axis[2].abs() < 0.05,
                "the replay swung through Z at sample {k}: {:?}",
                q.axis
            );
        }
    }

    #[test]
    fn first_posed_frame_keeps_the_canonical_letters() {
        // The first reconstruction has no previous branch to follow,
        // so it reads the canonical pair and nothing else (the goldens
        // and the home-at-the-start law depend on it).
        let tr = Traverse::default();
        let axis = crate::cl::normalize_axis([0.001, 1.0, 0.0]);
        let Some(axis) = axis else {
            panic!("the test axis must state a direction");
        };
        let canonical = crate::cl::axis_to_angles(axis);
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(axis),
        );
        let sc = script([("F", &t)], &tr);
        assert_eq!(sc.segs[0].abc.0, [0.0; 3], "home at the start of the program");
        for (k, (read, want)) in sc.segs[0].abc.1.iter().zip(canonical).enumerate() {
            assert!(
                (read - want).abs() < 1e-12,
                "frame {k} left the canonical reading"
            );
        }
        assert_eq!(
            sc.at(sc.total).axis,
            crate::cl::angles_to_axis(canonical).unwrap(),
            "the move still ends on the commanded pose"
        );
    }

    #[test]
    fn the_first_posed_move_keeps_canonical_when_the_other_branch_is_nearer_home() {
        // #5013 review finding 2, the guard pinned. With no branch in
        // play yet, the canonical pair is read even where the OTHER
        // branch is the nearer turn from home: canonical A80 B170 sits
        // 250 letter-degrees out, its pair A100 B-10 only 110. The
        // first reading stays canonical, so the home-at-the-start
        // goldens never move.
        let tr = Traverse::default();
        let axis = crate::cl::angles_to_axis([80.0, 170.0, 0.0]).expect("the letters state a direction");
        let canonical = crate::cl::axis_to_angles(axis);
        assert!(
            (canonical[0] - 80.0).abs() < 1e-9 && (canonical[1] - 170.0).abs() < 1e-9,
            "the test axis reads canonical A80 B170: {canonical:?}"
        );
        let pair = crate::cl::nearest_letters(canonical, Some([0.0; 3]));
        assert!(
            (pair[0] - 100.0).abs() < 1e-9 && (pair[1] - (-10.0)).abs() < 1e-9,
            "the other branch IS the nearer turn from home: {pair:?}"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), Some(600.0)).with_axis(axis),
        );
        let sc = script([("F", &t)], &tr);
        for (k, (read, want)) in sc.segs[0].abc.1.iter().zip(canonical).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the first posed move left the canonical reading at letter {k}: {read} != {want}"
            );
        }
    }

    #[test]
    fn a_stated_rapid_resolves_the_branch_the_record_commands() {
        // #5013 rework, the reviewer's path, ONE walk: an upright
        // rapid that states the Z column (the opening zeros #3300
        // commands there), a zero-travel rapid that states a lean
        // whose other branch is the nearer turn from home, then a
        // feed with the same axis. The replay's letters are the
        // record's letters, move for move: the opening zeros command
        // home, the stated rapid commands the branch nearest the
        // letters the machine holds, and the feed holds them.
        let tr = Traverse::default();
        let lean = crate::cl::angles_to_axis([80.0, 170.0, 0.0]).expect("the letters state a direction");
        let canonical = crate::cl::axis_to_angles(lean);
        assert!(
            (canonical[0] - 80.0).abs() < 1e-9 && (canonical[1] - 170.0).abs() < 1e-9,
            "the test axis reads canonical A80 B170: {canonical:?}"
        );
        let near = crate::cl::nearest_letters(canonical, Some([0.0; 3]));
        assert!(
            (near[0] - 100.0).abs() < 1e-9 && (near[1] - (-10.0)).abs() < 1e-9,
            "the other branch IS the nearer turn from home: {near:?}"
        );
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 50.0), p(0.0, 0.0, 20.0), None)
                .with_axis([0.0, 0.0, 1.0]),
        );
        t.moves.push(
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 20.0), p(0.0, 0.0, 20.0), None).with_axis(lean),
        );
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 20.0), p(10.0, 0.0, 20.0), Some(1000.0))
                .with_axis(lean),
        );
        let sc = script([("R", &t)], &tr);
        // The opening zeros: home commanded, no turn yet.
        assert_eq!(sc.segs[0].abc, ([0.0; 3], [0.0; 3]), "the upright rapid commands home: {:?}", sc.segs[0].abc);
        // The stated lean rapid commands the branch nearest the held
        // letters - the record writes the same branch on that block.
        for (k, (read, want)) in sc.segs[1].abc.1.iter().zip(near).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the stated rapid's turn ended at letter {k}: {read} != {want}"
            );
        }
        // The feed holds them: the record and the replay agree.
        for (k, (read, want)) in sc.segs[2].abc.1.iter().zip(near).enumerate() {
            assert!(
                (read - want).abs() < 1e-9,
                "the feed left the commanded branch at letter {k}: {read} != {want}"
            );
        }
        assert_eq!(sc.segs[2].abc.0, sc.segs[2].abc.1, "the feed turned nothing");
    }

    #[test]
    fn leg_windows_meet_at_the_boundary_letters() {
        // Continuity, frame by frame: the pose at the last breath of
        // one seg is the pose at the first of the next, across turns,
        // holds, and resets - the chain a real controller walks.
        let tr = Traverse {
            rot: [
                RotRate::default(),
                RotRate {
                    normal: Some(2000.0),
                    rapid: Some(2000.0),
                },
                RotRate::default(),
            ],
            ..Default::default()
        };
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), Some(500.0))
                .with_axis(crate::cl::angles_to_axis([30.0, 30.0, 0.0]).unwrap()),
        );
        t.moves.push(Move::new(
            MoveKind::Rapid,
            p(5.0, 0.0, 0.0),
            p(5.0, 0.0, 8.0),
            None,
        ));
        t.moves.push(Move::new(
            MoveKind::Feed,
            p(5.0, 0.0, 8.0),
            p(9.0, 0.0, 8.0),
            Some(500.0),
        ));
        let sc = script([("C", &t)], &tr);
        for i in 0..sc.segs.len() - 1 {
            let a = sc.at(sc.cum[i] - 1e-9);
            let b = sc.at(sc.cum[i]);
            let d = (a.axis[0] * b.axis[0]
                + a.axis[1] * b.axis[1]
                + a.axis[2] * b.axis[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!(d < 0.01, "the head jumped {d} deg across the seg boundary {i}");
        }
        // And every frame states a UNIT vector - the contract pose.rs
        // demands of any axis the stream carries.
        for k in 0..=40 {
            let f = sc.at(sc.total * k as f64 / 40.0);
            let len = f.axis[0] * f.axis[0] + f.axis[1] * f.axis[1] + f.axis[2] * f.axis[2];
            assert!((len - 1.0).abs() < 1e-12, "a non-unit axis at t={k}");
        }
    }

    /// The hand-built segs for the work-line test below: straight
    /// prismatic moves with the stated letters, rotary leg and work
    /// line (the builder writes the same shape).
    fn wseg(op: usize, secs: f64, dwell: f64, abc: ([f64; 3], [f64; 3]), rl: f64, work: Option<WorkTurn>) -> Seg {
        Seg {
            from: p(10.0 * op as f64, 0.0, 10.0),
            to: p(10.0 * (op + 1) as f64, 0.0, 10.0),
            arc: None,
            secs,
            dwell,
            feed: Some(600.0),
            op,
            abc,
            pl: secs,
            rl,
            rot: None,
            work,
        }
    }

    #[test]
    fn script_at_rides_the_work_line_and_none_outside_it() {
        use crate::machine_view::frame_turn;
        // The seeded rotary axis line: an A rotary through the WCS
        // origin - the value shell::sim_script feeds the builder.
        let a_line = WorkTurn { origin: [0.0, 0.0, 0.0], dir: [1.0, 0.0, 0.0] };
        let mut sc = Script {
            ops: vec!["turning".to_owned(), "drill".to_owned()],
            ..Script::default()
        };
        // Op 0 turns the work: a 2 s move tilting the head to -Y (the
        // A letter runs the whole rotary leg), then a 1 s dwell.
        sc.segs = vec![
            // Op 0 turns the work: a 2 s move tilting the head to -Y
            // (the A letter runs the whole rotary leg), then a 1 s
            // dwell.
            wseg(0, 2.0, 1.0, ([0.0; 3], [90.0, 0.0, 0.0]), 2.0, Some(a_line)),
            // Op 1 is prismatic: no work line anywhere in it.
            wseg(1, 1.0, 0.0, ([90.0, 0.0, 0.0], [90.0, 0.0, 0.0]), 0.0, None),
        ];
        sc.cum = vec![3.0, 4.0];
        // The stand runs past the last window: the past-window arm is
        // reachable before the final stand this way.
        sc.total = 4.5;

        // The empty script stands nowhere and carries no line - all
        // three of its entry arms say None.
        let e = Script::default();
        assert_eq!(e.at(0.0).work, None);
        assert_eq!(e.at(99.0).work, None);
        assert_eq!(e.at(f64::NAN).work, None);

        // Before the first window: the start of the rotary op, its
        // line already stated.
        assert_eq!(sc.at(-1.0).work, Some(a_line));
        assert_eq!(sc.at(0.0).work, Some(a_line));

        // Mid-move: the seeded line rides the frame, origin and dir
        // exactly as seeded, and the turn angle read off the frame's
        // axis follows the pose about it - a quarter turn split over
        // the move, growing toward the commanded 90 deg.
        let m1 = sc.at(1.0);
        assert_eq!(m1.work, Some(a_line));
        assert_eq!(m1.work.unwrap().origin, [0.0; 3]);
        assert_eq!(m1.work.unwrap().dir, [1.0, 0.0, 0.0]);
        let g1 = frame_turn(&a_line, m1.axis).unwrap();
        let m2 = sc.at(1.5);
        assert_eq!(m2.work, Some(a_line));
        let g2 = frame_turn(&a_line, m2.axis).unwrap();
        assert!((g1 + std::f64::consts::FRAC_PI_4).abs() < 1e-12, "{g1}");
        assert!((g2 + 3.0 * std::f64::consts::FRAC_PI_8).abs() < 1e-12, "{g2}");
        assert!(g1.abs() < g2.abs(), "the turn follows the pose at the playhead");

        // The dwell window: the move's line still rides the frame,
        // and the pose has arrived at its commanded tilt.
        let d = sc.at(2.5);
        assert_eq!(d.readout, Readout::Dwell(1.0));
        assert_eq!(d.work, Some(a_line));
        let gd = frame_turn(&a_line, d.axis).unwrap();
        assert!((gd + std::f64::consts::FRAC_PI_2).abs() < 1e-12, "{gd}");

        // The prismatic op's window: no work line mid-move.
        assert_eq!(sc.at(3.5).work, None);

        // The past-window arm: the last seg's own line (None here -
        // op 1 is prismatic), still not the final stand.
        let w = sc.at(4.2);
        assert!(!w.done);
        assert_eq!(w.work, None);

        // Past the end: the final stand carries the last seg's line,
        // None on this prismatic program - and a non-finite t walks
        // the same arm.
        assert!(sc.at(5.0).done);
        assert_eq!(sc.at(5.0).work, None);
        assert!(sc.at(f64::NAN).done);
        assert_eq!(sc.at(f64::NAN).work, None);
    }

    // ---- #4500: the replay turns the tilt chain's joint angles ----------

    /// The tilthead head chain as the machine mirror states it: an A
    /// rotary about X, a B about Y carried by it (`parent: "A"`, both
    /// `turnsPart: false` - the nest words `cl::tilt_chain` reads), the
    /// rates the `assets/machines/tilthead.mch` head states.
    fn aouter_mirror() -> Value {
        serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "travel": [-120.0, 120.0], "turnsPart": false,
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "travel": [-120.0, 120.0], "parent": "A", "turnsPart": false,
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
            ] } }
        })
    }

    /// A feed at the pose letters [a, b, 0]: linear 10 mm at 6000
    /// (0.1 s), so the rotary leg paces the block.
    fn posed_feed(a: f64, b: f64) -> Toolpath {
        let mut t = Toolpath::default();
        t.moves.push(
            Move::new(
                MoveKind::Feed,
                p(0.0, 0.0, 0.0),
                p(10.0, 0.0, 0.0),
                Some(6000.0),
            )
            .with_axis(crate::cl::angles_to_axis([a, b, 0.0]).unwrap()),
        );
        t
    }

    #[test]
    fn a_tilthead_chain_turns_the_joint_angles() {
        // #4500, the Done means: on the A-outer head chain the machine
        // rotates the JOINT angles the post's chainAngles solves from
        // the stream pose - not the letters themselves. The solve of
        // letters [10, 20] is principal Rx(A)·Ry(B): A =
        // atan2(sin 10°, cos 20°·cos 10°) = 10.628, B = asin(sin 20°·
        // cos 10°) = 19.683 (both at the word's 0.001 deg).
        let tr = Traverse::from_machine(&aouter_mirror());
        assert!(tr.chain.has_pair(), "the mirror states the A/B pair");
        let sc = script([("H", &posed_feed(10.0, 20.0))], &tr);
        let seg = &sc.segs[0];
        // The pose letters stay the axis law's truth: the seg commands
        // them, the frame's tool axis rebuilds from them.
        assert_eq!(seg.abc.0, [0.0; 3]);
        assert_eq!(seg.abc.1, [10.0, 20.0, 0.0]);
        // The machine's joint words: solved, not the letters.
        let joints = [10.628, 19.683, 0.0];
        assert_eq!(seg.rot, Some(([0.0; 3], joints)), "{:?}", seg.rot);
        // The rotary leg divides the JOINT change: B turns 19.683 deg
        // at the cut rate 2000 deg/min = 0.59049 s - not the letters'
        // 20 deg = 0.6 s.
        assert!((seg.rl - 0.59049).abs() < 1e-9, "rl: {}", seg.rl);
        assert!((seg.secs - 0.59049).abs() < 1e-9, "secs: {}", seg.secs);
        // And the frames carry the words: arrived at the end, mid-turn
        // interpolated on the rotary clock.
        let end = sc.at(sc.total);
        assert_eq!(end.rot, Some(joints));
        let mid = sc.at(sc.total / 2.0);
        assert_eq!(mid.rot, Some([10.628 / 2.0, 19.683 / 2.0, 0.0]));
        // The end pose is still the commanded one: the axis law reads
        // the letters the seg keeps.
        assert_eq!(end.axis, crate::cl::angles_to_axis([10.0, 20.0, 0.0]).unwrap());
    }

    #[test]
    fn the_chain_walk_holds_and_returns_home_in_joint_words() {
        // The held law in the machine's own words: an unposed cut keeps
        // the joint words it stands at, the next lean solves FROM them
        // (the check's JointTrack state), and the connector between two
        // programs draws the upright return in the joint words.
        let tr = Traverse::from_machine(&aouter_mirror());
        let mut t = posed_feed(10.0, 20.0);
        // A feed that states no axis: holds (modal words).
        t.moves.push(Move::new(MoveKind::Feed, p(10.0, 0.0, 0.0), p(20.0, 0.0, 0.0), Some(600.0)));
        // A second lean, solved from the held joints.
        t.moves.push(
            Move::new(MoveKind::Feed, p(20.0, 0.0, 0.0), p(30.0, 0.0, 0.0), Some(6000.0))
                .with_axis(crate::cl::angles_to_axis([30.0, 25.0, 0.0]).unwrap()),
        );
        let sc = script([("H", &t)], &tr);
        let hold = &sc.segs[1];
        assert_eq!(hold.rot, Some(([10.628, 19.683, 0.0], [10.628, 19.683, 0.0])), "the hold");
        assert!(hold.rl == 0.0, "no turn was invented: {}", hold.rl);
        // The second lean's solve, from the held angles: the same
        // `Chain::solve` the check runs.
        let chain = crate::cl::tilt_chain::Chain::from_rotaries(
            &serde_json::json!([
                {"name": "A", "direction": [1.0, 0.0, 0.0], "travel": [-120.0, 120.0], "turnsPart": false},
                {"name": "B", "direction": [0.0, 1.0, 0.0], "travel": [-120.0, 120.0], "parent": "A", "turnsPart": false},
            ]),
        );
        let s1 = chain.solve([10.0, 20.0, 0.0], None, true).expect("the first pose");
        let s2 = chain.solve([30.0, 25.0, 0.0], s1.held, true).expect("the second pose");
        let seg2 = &sc.segs[2];
        assert_eq!(seg2.rot, Some(([10.628, 19.683, 0.0], s2.joints)), "{:?}", seg2.rot);
        assert!(
            (seg2.rl - 60.0 * (s2.joints[0] - 10.628).abs().max((s2.joints[1] - 19.683).abs()) / 2000.0).abs() < 1e-9,
            "the leg divides the held joint change: {}",
            seg2.rl
        );
        // Two programs: the connector's upright return reads the joint
        // words, and the second program's walk starts fresh.
        let mut t2 = Toolpath::default();
        t2.moves.push(Move::new(MoveKind::Feed, p(50.0, 0.0, 0.0), p(60.0, 0.0, 0.0), Some(600.0)));
        let sc = script([("H", &t), ("H2", &t2)], &tr);
        let conn = &sc.segs[3];
        assert_eq!(conn.op, 1, "the connector arrives for the second op");
        assert_eq!(conn.rot, Some((s2.joints, [0.0; 3])), "the return turn: {:?}", conn.rot);
        assert!(conn.rl == 0.0);
    }

    #[test]
    fn a_machine_without_the_chain_keeps_the_letter_words() {
        // The no-tilt-chain regression, word for word: a mirror whose
        // rotaries state no nest (no parent, no turns-part) solves
        // nothing on a two-turn pose - the letters stand in, the leg
        // divides the letter change, and the frames carry no joint
        // words. The whole timeline is the stage-G law, bit for bit.
        let m = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
            ] } }
        });
        let tr = Traverse::from_machine(&m);
        assert!(tr.chain.has_pair(), "the pair is stated, the nest is not");
        let sc = script([("H", &posed_feed(10.0, 20.0))], &tr);
        let seg = &sc.segs[0];
        assert_eq!(seg.rot, None, "no joint words: the solve refuses the nest");
        assert!((seg.rl - 60.0 * 20.0 / 2000.0).abs() < 1e-9, "the letter leg: {}", seg.rl);
        assert_eq!(sc.at(sc.total).rot, None);
        // A machine whose only rotary is B states no A/B pair at all.
        let b_only = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
            ] } }
        });
        let tr = Traverse::from_machine(&b_only);
        assert!(!tr.chain.has_pair());
        let sc = script([("H", &posed_feed(0.0, 20.0))], &tr);
        assert_eq!(sc.segs[0].rot, None);
        assert!((sc.segs[0].rl - 0.6).abs() < 1e-9, "the letter leg: {}", sc.segs[0].rl);
    }

    #[test]
    fn a_letters_nest_and_a_one_turn_pose_keep_their_letters() {
        // The degenerate law (#4500's Done): the solve keeps the
        // letters wherever the letters ARE the joint angles - a
        // B-carrying (letters) nest, and any pose that turns at most
        // one of the pair. The timeline there is the letter law,
        // byte-identical, with the words carried as the machine's own.
        let letters_nest = serde_json::json!({
            "kinematics": { "static": { "axes": [], "rotaries": [
                {"letter": "A", "type": "rotary", "direction": [1.0, 0.0, 0.0],
                 "travel": [-120.0, 120.0], "turnsPart": false,
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
                {"letter": "B", "type": "rotary", "direction": [0.0, 1.0, 0.0],
                 "travel": [-120.0, 120.0], "parent": "A", "turnsPart": true,
                 "speeds": {"normal": 2000.0, "rapid": 5000.0}},
            ] } }
        });
        let tr = Traverse::from_machine(&letters_nest);
        assert!(tr.chain.has_pair());
        let sc = script([("H", &posed_feed(10.0, 20.0))], &tr);
        assert_eq!(sc.segs[0].rot, Some(([0.0; 3], [10.0, 20.0, 0.0])), "{:?}", sc.segs[0].rot);
        assert!((sc.segs[0].rl - 0.6).abs() < 1e-9, "the letter leg: {}", sc.segs[0].rl);
        // One turn only on the A-outer head: the letters are the
        // joints there too.
        let tr = Traverse::from_machine(&aouter_mirror());
        let sc = script([("H", &posed_feed(20.0, 0.0))], &tr);
        assert_eq!(sc.segs[0].rot, Some(([0.0; 3], [20.0, 0.0, 0.0])), "{:?}", sc.segs[0].rot);
        assert!((sc.segs[0].rl - 60.0 * 20.0 / 2000.0).abs() < 1e-9, "{}", sc.segs[0].rl);
    }
