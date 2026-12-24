//! #8647 pins, continued from `contour_zig_traverse_carried` (its height
//! grid and cases): the lifted zig-zag on a slot crosses at the carried
//! top plus the plunge height, and a lower level that keeps its straight
//! chord keeps its own traverse (no rise).
//! Provenance: our own height-grid reading of the path; the inputs are
//! cases of a seeded probe of the issue's class; no vendor material.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour};

use super::contour_zig_traverse_carried::{Case, RAPID_SLACK, highest_rapid, island, per_move, read, slot, square, traverses_to};

/// A slot, D8, transition 45 deg, the retract plane 5.7 mm under the
/// carried top: the lifted zig-zag on the lead-in takes each lower level
/// (no stand-in), and its traverse from the ring's end crossed the core at
/// the retract plane, 5.72 mm into the carried stock.
#[test]
fn the_lifted_zig_zag_traverses_over_the_carried_core() {
    let c = Case {
        tool: 8.0,
        top: 15.431968187008525,
        step: 3.033415236614232,
        depth: 12.455542906890441,
        material: 22.11605856427569,
        retract: 16.395771302897447,
        clearance: 27.460274853749482,
        entry: Entry3D::Ramp,
        ramp_angle: 45.0,
        ramp_max_len: 0.0,
        plunge_height: 3.0,
        overlap: 3.0,
        lead: Lead::Perpendicular { length: 2.68766667568668 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 0.9715707285781029,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&slot(8.206277993057833, 9.221530946088599), &p).expect("the contour posts");
    assert!(!tp.notes.iter().any(|n| n.contains("fed straight down to the level above")), "no stand-in: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}

/// The rise is only where the zig-zag or the stand-in takes a level. A
/// lower level that keeps its straight chord (a square, the retract plane
/// 2.9 mm under the carried top) never rises over the retract plane: its
/// chord cuts the core it crosses.
#[test]
fn no_rise_where_the_chord_stands() {
    let chord = Case {
        tool: 6.0,
        top: 38.17232705359502,
        step: 3.8642738820161333,
        depth: 4.676815790456685,
        material: 42.388604057755835,
        retract: 39.48359077745186,
        clearance: 47.35496367997679,
        entry: Entry3D::Ramp,
        ramp_angle: 25.0,
        ramp_max_len: 0.0,
        plunge_height: 0.5,
        overlap: 0.0,
        lead: Lead::Linear { length: 3.525294902931423 },
        tabs: false,
        stock_to_leave: 0.5,
        helix_radius: 1.5386204761876194,
        pass: Link::Retract,
    };
    let p = chord.params();
    let tp = contour(&square(18.992329434070736), &p).expect("the contour posts");
    let fed_chord = tp.moves.windows(2).skip(2).any(|w| {
        w[0].kind == MoveKind::Rapid && w[1].kind == MoveKind::Feed && w[1].arc.is_none() && w[1].from.z > w[1].to.z + 0.05 && (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y) > 1.0
    });
    assert!(fed_chord, "a lower level keeps its straight chord");
    let (z, at) = highest_rapid(&tp, chord.clearance);
    assert!(z <= chord.retract + 1e-9, "a rapid reaches Z {z:.3} over the retract plane at move {at}");
}

/// The lifted zig-zag's slot ([`the_lifted_zig_zag_traverses_over_the_carried_core`])
/// at a plunge height `ph` and a retract plane `retract`: every rapid's
/// depth into the carried stock, and the Z of each traverse that ends on
/// the lead-in's start of a lower level.
fn lifted_slot(ph: f64, retract: f64) -> (Vec<(usize, f64)>, f64, usize, f64) {
    let c = Case {
        tool: 8.0,
        top: 15.431968187008525,
        step: 3.033415236614232,
        depth: 12.455542906890441,
        material: 22.11605856427569,
        retract,
        clearance: 27.460274853749482,
        entry: Entry3D::Ramp,
        ramp_angle: 45.0,
        ramp_max_len: 0.0,
        plunge_height: ph,
        overlap: 3.0,
        lead: Lead::Perpendicular { length: 2.68766667568668 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 0.9715707285781029,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&slot(8.206277993057833, 9.221530946088599), &p).expect("the contour posts");
    assert!(!tp.notes.iter().any(|n| n.contains("fed straight down to the level above")), "no stand-in: {:?}", tp.notes);
    // The lead-in's start: where the first descent comes down.
    let first = tp.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a cut");
    let start = Point2::new(first.from.x, first.from.y);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    (traverses_to(&tp, start, c.clearance), rapid, at, c.material)
}

/// The lifted zig-zag crosses at the carried top plus the plunge height,
/// exactly: not at the bare top (which a rapid only grazes).
#[test]
fn the_lifted_zig_zag_crosses_at_the_top_plus_the_plunge_height() {
    let (crossings, rapid, at, material) = lifted_slot(3.0, 16.395771302897447);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 3.0)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not the carried top plus the plunge height");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The same slot with the retract plane 0.3 mm under the carried top and
/// a 0.5 mm plunge height: the crossing plane stands only 0.8 mm over the
/// retract plane, and the zig-zag still rises to it.
#[test]
fn the_lifted_zig_zag_rises_even_just_under_the_plane() {
    let (crossings, rapid, at, material) = lifted_slot(0.5, 22.11605856427569 - 0.3);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The probe's focused case 2600: an island bore, D2, Helix entry, Ramp
/// transition at 60 deg, the retract plane 1.96 mm under the carried top.
/// Its lower levels keep the straight chord, and the chord's own traverse
/// to its start stays at the plane the tool stands at. A rise there would come down
/// over the chord's start, where the core still stands, and meet more
/// stock than the crossing does (1.96 mm, as in the parent: a follow-up).
#[test]
fn the_chord_keeps_its_traverse_on_an_island_bore() {
    let c = Case {
        tool: 2.0,
        top: 24.83369828595958,
        step: 2.5910585155805257,
        depth: 24.83369828595958 - 16.380461012289167,
        material: 27.206499464961723,
        retract: 25.24720186755024,
        clearance: 34.41724295164276,
        entry: Entry3D::Helix,
        ramp_angle: 60.0,
        ramp_max_len: 4.292735769416009,
        plunge_height: 1.0,
        overlap: 0.5,
        lead: Lead::Perpendicular { length: 5.540820892461766 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.2165491427994564,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&island(13.189507073504902, 3.88413896854345, -0.3340805457991687, 0.6698973548083504), &p).expect("the contour posts");
    let chords = tp
        .moves
        .windows(2)
        .skip(2)
        .filter(|w| {
            w[0].kind == MoveKind::Rapid
                && w[1].kind == MoveKind::Feed
                && w[1].arc.is_none()
                && w[1].from.z > w[1].to.z + 0.05
                && (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y) > 1.0
        })
        .count();
    assert!(chords >= 1, "a lower level keeps its straight chord");
    // Every traverse is level or straight up and down: the chord's start is
    // reached at the plane the tool stands at, never by a climb across.
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        assert!(!across || (m.to.z - m.from.z).abs() < 1e-9, "move {i} climbs across: {m:?}");
    }
    let deep = per_move(&tp, c.tool / 2.0, 30.0, c.material);
    let bad = tp.moves.iter().zip(&deep).filter(|(m, d)| m.kind == MoveKind::Rapid && **d > RAPID_SLACK).count();
    assert!(bad <= 1, "{bad} rapids meet the carried stock (the chord's crossing is the one known)");
}
