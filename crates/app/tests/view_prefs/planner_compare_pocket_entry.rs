//! #7794: the pass start side, the helix pitch and its limit, and the entry
//! order of the V2 2D Pocket, through the job (the pins of #3752 and #3750 on
//! #7794). Provenance: our own tests, specced from the issue and its pins.
//!
//! Gate map (#7794): covers app::operation (generate/v2/pocket).

use super::*;

/// An edit of the defaults of the job.
type Edit = fn(&mut OpParams);

fn set_side(side: PassStart) -> impl FnOnce(&mut OpParams) {
    move |p| {
        if let OpParams::Pocket { pass_start, strategy, .. } = p {
            (*pass_start, *strategy) = (side, PocketStrategy::Waterline);
        }
    }
}

/// The pitch (drop per turn, mm) of each helix of `path`: each run of
/// descending arcs under the clearance plane.
pub(super) fn pitches(path: &Toolpath) -> Vec<f64> {
    let tau = std::f64::consts::TAU;
    let sweep = |m: &Move| {
        let Some(arc) = &m.arc else { return 0.0 };
        let c = arc.center;
        let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
        let s = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { (a0 - a1).rem_euclid(tau) };
        if s < 1e-9 { tau } else { s }
    };
    let (mut out, mut drop, mut turn) = (Vec::new(), 0.0, 0.0);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            (drop, turn) = (drop + m.from.z - m.to.z, turn + sweep(m));
        } else if turn > 0.0 {
            out.push(drop / turn * tau);
            (drop, turn) = (0.0, 0.0);
        }
    }
    if turn > 0.0 {
        out.push(drop / turn * tau);
    }
    out
}

/// Pin 1 of #3752 on #7794: the start side changes only the order. The V2
/// rings grow from the helix out, the order of Inside: Inside plans the path
/// of Auto, move for move, so the same rings, and neither gouges nor leaves
/// stock. Outside is refused by name (its first ring is a slot of the full
/// tool width at the wall); the old planner plans each side. Pin 2: no
/// ramp along a pass - each descent in the stock is a helix arc around the
/// entry or a straight plunge.
#[test]
fn v2_pocket_plans_the_inside_start_side_as_auto_and_refuses_outside_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Auto));
    let auto = v2(&world, &mut h).expect("auto plans");
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Inside));
    let inside = v2(&world, &mut h).expect("inside plans");
    assert_eq!(inside, auto, "Inside plans the rings of Auto");
    check_cut(&inside, &[5.5, FLOOR]);
    assert!(planned(&world), "the stamp waits for the V2 path of Inside");
    v1(&world, &mut h);
    for m in inside.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && m.to.z < TOP) {
        let xy = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let helix = m.arc.as_ref().is_some_and(|a| ((m.from.x - a.center.x).hypot(m.from.y - a.center.y) - 1.5).abs() < 1e-6);
        assert!(helix || xy < 1e-9, "a ramp along a pass: {m:?}");
    }
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Outside));
    let e = v2(&world, &mut h).expect_err("outside");
    assert!(e.contains("V2 pocket") && e.contains("pass start side Outside"), "{e}");
    assert!(!planned(&world), "no V2 path of Outside can exist");
    v1(&world, &mut h);
}

/// The helix pitch: V2 descends each level's helix by the field that the page
/// shows for it - the entry's pitch or angle; after the first level of a
/// Helix transition the transition's pitch - fitted in whole turns to its
/// drop from the top plus the air (3 and 5.5 mm here). A field at 0 keeps the
/// ramp angle of the links, and the row of a transition that is not a Helix
/// is hidden. Each V2 path neither gouges nor leaves stock.
#[test]
fn v2_pocket_helix_descends_by_the_typed_pitch_of_each_level() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    // The ramp angle of the links, 3 degrees on a radius of 1.5.
    let ramp = std::f64::consts::TAU * 1.5 * 3.0_f64.to_radians().tan();
    let cases: [(&str, Edit, [f64; 2]); 6] = [
        // 0.6: 3/5 and 5.5/10.
        ("pitch 0.6", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_pitch = 0.6 }, [0.6, 0.55]),
        // 4 degrees, 0.6591 a turn: 3/5 and 5.5/9.
        ("angle 4", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_angle = 4.0 }, [0.6, 5.5 / 9.0]),
        (
            "transition 0.8",
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    (links.approach.helix_pitch, links.transition, links.helix_pitch) = (0.6, Some(Entry3D::Helix), 0.8);
                }
            },
            [0.6, 5.5 / 7.0],
        ),
        (
            "transition 0",
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    (links.approach.helix_pitch, links.transition, links.helix_pitch) = (0.6, Some(Entry3D::Helix), 0.0);
                }
            },
            [0.6, ramp],
        ),
        ("entry 0", |p| if let OpParams::Pocket { links, .. } = p { (links.transition, links.helix_pitch) = (Some(Entry3D::Helix), 0.8) }, [ramp, 5.5 / 7.0]),
        // No Helix transition: the stored 5 mm is not on the page.
        ("hidden 5", |p| if let OpParams::Pocket { links, .. } = p { (links.approach.helix_pitch, links.helix_pitch) = (0.6, 5.0) }, [0.6, 0.55]),
    ];
    for (what, edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let path = v2(&world, &mut h).expect(what);
        check_cut(&path, &[5.5, FLOOR]);
        assert!(planned(&world), "{what}: the stamp waits for the V2 path");
        let high = path.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
        assert!(high <= 20.0 + 1e-9, "{what}: a move at Z{high}, over the clearance plane Z20");
        let new = pitches(&path);
        assert_eq!(new.len(), 2, "{what}: one helix for each level: {new:?}");
        for (g, w) in new.iter().zip(want) {
            assert!((g - w).abs() < 1e-4, "{what}: v2 pitch {g}, want {w}: {new:?}");
        }
    }
}

/// A typed helix over 15 degrees, or over what the maker of the tool allows,
/// is refused in the name of the kind with the most the field may hold: 2 pi
/// 1.5 tan 15 is 2.525 mm a turn, tan 5 is 0.824. Before, 89 degrees went
/// down in one turn of the whole level. A job with no pitch reads no limit.
#[test]
fn v2_refuses_a_helix_over_the_limit_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    type Set = fn(&mut camcraft_app::links::Links);
    let cases: [(Option<f64>, Set, Option<&str>); 7] = [
        (None, |l| l.approach.helix_angle = 89.0, Some("Set Helix angle to 15 degrees or less")),
        (None, |l| l.approach.helix_pitch = 500.0, Some("Set Helix pitch to 2.525 mm or less")),
        (None, |l| (l.transition, l.helix_pitch) = (Some(Entry3D::Helix), 3.0), Some("Set Descent helix pitch to 2.525 mm or less")),
        (Some(5.0), |l| l.approach.helix_pitch = 1.0, Some("the maker of this tool allows 5.000 degrees. Set Helix pitch to 0.824 mm or less")),
        (Some(5.0), |l| (l.transition, l.helix_pitch) = (Some(Entry3D::Helix), 1.0), Some("Set Descent helix pitch to 0.824 mm or less")),
        (Some(5.0), |l| l.approach.helix_pitch = 0.824, None),
        (Some(1.0), |_| {}, None),
    ];
    for (kind, lead) in [(OpType::Pocket, "V2 pocket"), (OpType::Offset2D, "V2 2D Offset")] {
        for (most, set, want) in cases {
            let (world, mut h) = job_with(most, 0.0, TOP, |p| {
                *p = operation::retype_params(p, kind.ordinal());
                // The retype resets the radius that the numbers are for.
                if let OpParams::Pocket { links, helix_radius, .. } | OpParams::Offset2D { links, helix_radius, .. } = p {
                    *helix_radius = 1.5;
                    set(links);
                }
            });
            match (v2(&world, &mut h), want) {
                (Ok(_), None) => {}
                (Err(e), Some(want)) => assert!(e.contains(lead) && e.contains(want), "{lead}, {want}: {e}"),
                (got, want) => panic!("{lead}, {most:?}: want the refusal {want:?}, got a path: {}", got.is_ok()),
            }
        }
    }
}

/// Pin 3 (the entry order of #3750): the V2 stock is solid (no cleared
/// column, no air path into a closed pocket), so the helix of the user
/// enters each level; a pre-drilled entry, a plunge, a ramp and an arc are
/// each refused by name, never flown as a plunge into solid. The old planner
/// plans each.
#[test]
fn v2_pocket_enters_by_the_entry_order_or_refuses_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let path = v2(&world, &mut h).expect("the helix plans");
    // The first move under the top of each level's stock is the helix.
    for top in [TOP, 5.5] {
        let first = path.moves.iter().find(|m| m.to.z < top - 1e-9);
        assert!(first.is_some_and(|m| m.kind != MoveKind::Rapid && m.arc.is_some()), "the first descent under Z{top} is the helix: {first:?}");
    }
    let cases: [(Edit, &str); 4] = [
        (|p| if let OpParams::Pocket { links, .. } = p { links.approach.predrilled = true }, "pre-drilled entry"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Plunge }, "enters by a helix only"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Ramp }, "enters by a helix only"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Arc }, "enters by a helix only"),
    ];
    for (edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let e = v2(&world, &mut h).expect_err(want);
        assert!(e.contains("V2 pocket") && e.contains(want), "{want}: {e}");
        assert!(!planned(&world), "{want}: no V2 path can exist");
        v1(&world, &mut h);
    }
}

/// With an island V2 cuts circles along the centre line (#7791), which start
/// at the widest place and open from a helix of the ramp angle: Inside (from
/// the walls of the island out) and each helix pitch are refused by name, in
/// the name of the kind, and Auto with no pitch plans. The old planner plans
/// each of them.
#[test]
fn v2_with_an_island_refuses_inside_and_each_pitch_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    type Set = fn(&mut PassStart, &mut camcraft_app::links::Links);
    let pitch = "a helix pitch or a helix angle for";
    let cases: [(Set, Option<&str>); 5] = [
        (|_, _| {}, None),
        (|side, _| *side = PassStart::Inside, Some("the pass start side Inside with an island")),
        (|_, l| l.approach.helix_pitch = 0.6, Some(pitch)),
        (|_, l| l.approach.helix_angle = 4.0, Some(pitch)),
        (|_, l| (l.transition, l.helix_pitch) = (Some(Entry3D::Helix), 0.8), Some(pitch)),
    ];
    for (kind, lead) in [(OpType::Pocket, "V2 pocket"), (OpType::Offset2D, "V2 2D Offset")] {
        for (set, want) in cases {
            let (world, mut h) = job(4.0, TOP, |p| {
                *p = operation::retype_params(p, kind.ordinal());
                if let OpParams::Pocket { pass_start, links, .. } | OpParams::Offset2D { pass_start, links, .. } = p {
                    set(pass_start, links);
                }
            });
            match (v2(&world, &mut h), want) {
                (Ok(_), None) => {}
                (Err(e), Some(want)) => assert!(e.contains(lead) && e.contains(want), "{lead}, {want}: {e}"),
                (got, want) => panic!("{lead}: want the refusal {want:?}, got a path: {}", got.is_ok()),
            }
            v1(&world, &mut h);
        }
    }
}
