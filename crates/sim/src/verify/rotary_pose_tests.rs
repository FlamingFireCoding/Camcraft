//! Pins of the turns the rotary law reads (#7667): the words that the
//! post writes for the machine. A ring step onto ±Y jumps the letter B
//! from 0 to 180. A machine with one A rotary, or a pair with A outer,
//! turns A alone there, so nothing beside the ring is met. A pair with B
//! outer turns B in that block, and the flute and the shank it swings
//! into the wall stay reported, as a chain that is not known does. Our
//! own fixtures: a round shaft with a round flange; no vendor material.

use super::*;
use crate::cl::tilt_chain::Chain;
use crate::cl::{axis_to_angles, Move};

/// A 6 mm ball with `flute` mm of flute under a 6 mm shank.
fn tool(flute: f64) -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: flute, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None }
}

/// The side of a round bar of radius `r` along world X from `x0` to
/// `x1`, as a 360-gon (sag 0.5 micron at radius 13).
fn round(r: f64, x0: f64, x1: f64) -> Vec<Triangle> {
    let q = |i: usize, x: f64| {
        let t = std::f64::consts::TAU * i as f64 / 360.0;
        Point3::new(x, r * t.cos(), r * t.sin())
    };
    (0..360)
        .flat_map(|i| {
            let k = (i + 1) % 360;
            [Triangle::new(q(i, x0), q(k, x0), q(k, x1)), Triangle::new(q(i, x0), q(k, x1), q(i, x1))]
        })
        .collect()
}

/// A shaft of radius 4 from X -4 to 10 with a flange of radius 13 for X
/// above 6: its wall at X 6 stands beside the tool.
fn flanged() -> Vec<Triangle> {
    let mut f = round(4.0, -4.0, 10.0);
    f.extend(round(13.0, 6.0, 10.0));
    f
}

/// An A-about-X and B-about-Y head pair, the outer one named, both with
/// `travel` degrees either way.
fn pair(outer: &str, travel: f64) -> Chain {
    let rotary = |name: &str, dir: [f64; 3]| {
        let mut r = serde_json::json!({ "name": name, "direction": dir, "travel": [-travel, travel], "turnsPart": false });
        if name != outer {
            r["parent"] = outer.into();
        }
        r
    };
    Chain::from_rotaries(&serde_json::json!([rotary("A", [1.0, 0.0, 0.0]), rotary("B", [0.0, 1.0, 0.0])]))
}

fn a_outer() -> RotaryTurns {
    RotaryTurns::AOuter(Box::new(pair("A", 200.0)))
}

/// The radial axis `deg` degrees round from +Y toward +Z.
fn radial(deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [0.0, c, s]
}

fn path_of(x: f64, axes: &[[f64; 3]]) -> Toolpath {
    let at = |a: &[f64; 3]| Point3::new(x, 4.03 * a[1], 4.03 * a[2]);
    let mut moves = Vec::new();
    let mut from = at(&axes[0]);
    for a in axes {
        moves.push(Move { rotary: None, kind: MoveKind::Feed, from, to: at(a), feed: Some(300.0), arc: None, axis: Some(*a) });
        from = at(a);
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

/// The ring through `axes` on the shaft, the ball 0.03 mm off it at the
/// ends of each step (its chord keeps clear) and its side `gap` mm short
/// of the flange's wall, at a 0.01 mm budget.
fn ring(turns: &RotaryTurns, flute: f64, gap: f64, axes: &[[f64; 3]]) -> Vec<Warning> {
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.01, flute_allow: 0.01 };
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    rotary_hits_on(turns, &path_of(3.0 - gap, axes), &x_axis, None, &flanged(), &tool(flute), &law)
}

/// One step of 11.25 degrees that ends on +Y in float dust: the
/// letters read B 0, then B 180.
fn onto_y() -> [[f64; 3]; 2] {
    let axes = [radial(11.25), [0.0, 1.0, -std::f64::consts::TAU.sin().abs()]];
    assert_eq!(axes.map(|a| axis_to_angles(a)[1]), [0.0, 180.0], "the fixture holds the jump");
    axes
}

#[test]
fn a_flute_beside_a_wall_is_read_by_the_words_the_machine_turns() {
    // 0.1 mm short of the wall all the way round while A alone turns.
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let w = ring(&turns, 10.0, 0.1, &onto_y());
        assert!(w.is_empty(), "{turns:?} turns A alone: {w:?}");
    }
    // B outer (or not known): the control swings B through 180 degrees
    // and leans the flute 5.6 degrees, 0.78 mm into the wall.
    assert_eq!(ring(&RotaryTurns::Letters, 10.0, 0.1, &onto_y()), vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_shank_beside_a_wall_is_read_by_the_words_the_machine_turns() {
    // 5 mm of flute: the shank stands beside the wall. This check is
    // older than the flute read, and keeps its finding on B outer.
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let w = ring(&turns, 5.0, 0.1, &onto_y());
        assert!(w.is_empty(), "{turns:?} turns A alone: {w:?}");
    }
    let w = ring(&RotaryTurns::Letters, 5.0, 0.1, &onto_y());
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 1, part: true, .. }]), "{w:?}");
}

#[test]
fn a_flute_really_in_the_wall_is_a_gouge_on_every_chain() {
    for turns in [RotaryTurns::LoneA, a_outer(), RotaryTurns::Letters] {
        let w = ring(&turns, 10.0, -0.3, &onto_y());
        assert!(w.contains(&Warning::Gouge { at: 1 }), "{turns:?}: {w:?}");
    }
}

#[test]
fn a_step_that_crosses_y_in_its_middle_is_read_the_same_way() {
    // Neither end on Y: B 0 before it, 180 after it.
    let axes = [radial(5.0), radial(-6.25)];
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let w = ring(&turns, 10.0, 0.1, &axes);
        assert!(w.is_empty(), "{turns:?}: {w:?}");
    }
    assert_eq!(ring(&RotaryTurns::Letters, 10.0, 0.1, &axes), vec![Warning::Gouge { at: 1 }]);
}

/// The [A, B] words after each step.
fn words(turns: &RotaryTurns, axes: &[[f64; 3]]) -> Vec<Option<[f64; 2]>> {
    let p = path_of(0.0, axes);
    let mut t = Track::new(turns, p.moves.first());
    p.moves.iter().map(|m| { t.step(m); t.words() }).collect()
}

#[test]
fn a_lone_a_counts_on_through_a_whole_turn_the_short_way() {
    // Twice round in 45 degree steps: A counts on, never back at 180.
    let axes: Vec<_> = (0..=16).map(|k| radial(90.0 - 45.0 * f64::from(k))).collect();
    let got = words(&RotaryTurns::LoneA, &axes);
    for (k, w) in got.iter().enumerate() {
        let a = w.expect("reached")[0];
        assert!((a.abs() - 45.0 * k as f64).abs() < 1e-3, "step {k}: A {a}");
    }
}

#[test]
fn a_half_turn_of_a_lone_a_is_read_by_its_letters() {
    // From +Y to -Y in one step: one post writes A-90 then A90 and turns
    // over the top, another rounds to A-270 and turns underneath. The
    // letters stand (here B 0 on both sides: A 0 half way), and the count
    // goes on from the end.
    let axes = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], radial(180.0 + 45.0)];
    let p = path_of(0.0, &axes);
    let mut t = Track::new(&RotaryTurns::LoneA, p.moves.first());
    t.step(&p.moves[0]);
    let half = t.step(&p.moves[1]);
    assert!(half.turns() && (half.widest() - 180.0).abs() < 1e-6);
    let mut by_letters = Track::new(&RotaryTurns::Letters, p.moves.first());
    by_letters.step(&p.moves[0]);
    let main = by_letters.step(&p.moves[1]);
    for s in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(half.axis(s), main.axis(s), "at {s}");
    }
    assert!(half.axis(0.5)[2] > 0.99, "over the top: {:?}", half.axis(0.5));
    let next = t.step(&p.moves[2]);
    assert!((next.widest() - 45.0).abs() < 1e-3, "{next:?}");
    // Just short of the half turn the way is known again.
    let near = words(&RotaryTurns::LoneA, &[radial(90.0), radial(-89.0)]);
    assert!((near[1].expect("reached")[0].abs() - 179.0).abs() < 1e-3, "{near:?}");
}

#[test]
fn a_c_axis_move_leaves_no_known_words() {
    // The post writes C alone there: that move and the next one are read
    // by their letters, then the words are known again.
    for turns in [RotaryTurns::LoneA, a_outer()] {
        let mut p = path_of(0.0, &[radial(80.0), radial(70.0), radial(60.0), radial(50.0)]);
        p.moves[1].rotary = Some(30.0);
        let mut t = Track::new(&turns, p.moves.first());
        let known: Vec<_> = p.moves.iter().map(|m| { t.step(m); t.words().is_some() }).collect();
        assert_eq!(known, [true, false, true, true], "{turns:?}");
    }
    // The jump of B in the C-axis move itself stays a finding.
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.01, flute_allow: 0.01 };
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let mut p = path_of(2.9, &onto_y());
    p.moves[1].rotary = Some(0.0);
    let w = rotary_hits_on(&RotaryTurns::LoneA, &p, &x_axis, None, &flanged(), &tool(10.0), &law);
    assert_eq!(w, vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_move_the_post_refuses_is_read_by_its_letters() {
    // A lean along X is out of a lone A's reach.
    let lean = [0.5, 0.0, 0.75f64.sqrt()];
    assert_eq!(words(&RotaryTurns::LoneA, &[radial(80.0), lean])[1], None);
    // A pair whose A travel ends before the pose, and a cut that has no
    // continuous branch across A 180 (both refused by the post).
    let short = RotaryTurns::AOuter(Box::new(pair("A", 60.0)));
    assert_eq!(words(&short, &[radial(80.0), radial(11.25)])[1], None);
    let across = [radial(-85.0), radial(-95.0)];
    let got = words(&a_outer(), &across);
    assert!(got[0].is_some() && got[1].is_none(), "{got:?}");
    // Then the jump of B is a finding again.
    assert_eq!(ring(&RotaryTurns::AOuter(Box::new(pair("A", 60.0))), 10.0, 0.1, &onto_y()), vec![Warning::Gouge { at: 1 }]);
}
