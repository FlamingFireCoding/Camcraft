//! The plasma path rules under control compensation (#5054): the
//! programmed contour is split and slowed at the part's own corners,
//! the THC lock spans sit on the kerf moves those programmed moves are
//! anchored to, the engage and cancel blocks stay whole, and a boundary
//! the control's offset cannot reach is refused by name.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::plasma::{plasma_profile, PlasmaParams, SMALL_HOLE_FEED};
use crate::sheet::rules::PathRules;
use crate::cl::{CompSpan, ContourRole, Move, Signal, SignalSpan, Toolpath};
use crate::sheet::rules::{ActionPoint, CornerRule, EndRule, LeadInRule};

const FEED: f64 = 2500.0;

fn ring(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new(
        (0..96)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 96.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect(),
    )
    .unwrap()
}

fn params(rules: PathRules) -> PlasmaParams {
    PlasmaParams {
        kerf: 1.5,
        control_comp: true,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 10.0,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(FEED),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules,
        tabs: None,
        leads: Default::default(),
        finish: Default::default(),
    }
}

/// A 100 x 60 plate with a Ø40 hole (compensated too).
fn plate(rules: PathRules) -> Result<Toolpath, GenError> {
    let loops = vec![ring(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]), circle(30.0, 30.0, 20.0)];
    let part = Region::new(loops.clone()).unwrap();
    plasma_profile(&loops, &[], &part, &params(rules))
}

/// An L-shaped part: five outside corners and one inside corner at (40, 30).
fn ell(rules: PathRules) -> Result<Toolpath, GenError> {
    let loops = vec![ring(&[(0.0, 0.0), (80.0, 0.0), (80.0, 30.0), (40.0, 30.0), (40.0, 60.0), (0.0, 60.0)])];
    let part = Region::new(loops.clone()).unwrap();
    plasma_profile(&loops, &[], &part, &params(rules))
}

fn corner(before: f64, after: f64) -> PathRules {
    PathRules { corner: Some(CornerRule { angle: 100.0, feed: 0.5, before, after, thc_lock: true }), ..Default::default() }
}

fn outline(path: &Toolpath) -> &CompSpan {
    let t = path.plasma.as_ref().unwrap().torches.iter().find(|t| t.role == ContourRole::Outer).unwrap();
    path.comps.iter().find(|c| c.first == t.on && c.last == t.off).expect("the outline's G41/G42 span")
}

fn len(m: &Move) -> f64 {
    let mut at = Point2::new(m.from.x, m.from.y);
    let mut l = 0.0;
    for (_, q) in m.chords(0.0005) {
        l += (q.x - at.x).hypot(q.y - at.y);
        at = q;
    }
    l
}

/// The programmed length cut at `feed`.
fn prog_at(c: &CompSpan, feed: f64) -> f64 {
    c.programmed.iter().filter(|m| m.feed.is_some_and(|f| (f - feed).abs() < 1e-9)).map(len).sum()
}

/// The programmed moves a signal span stands round: those anchored
/// inside it.
fn inside<'a>(c: &'a CompSpan, g: &SignalSpan) -> Vec<&'a Move> {
    c.programmed.iter().zip(&c.anchors).filter(|(_, a)| g.first <= **a && **a <= g.last).map(|(m, _)| m).collect()
}

fn locks(path: &Toolpath, c: &CompSpan) -> Vec<SignalSpan> {
    let rec = path.plasma.as_ref().unwrap();
    rec.signals.iter().filter(|g| g.signal == Signal::ThcLock && g.first >= c.first && g.last <= c.last).cloned().collect()
}

#[test]
fn a_corner_rule_under_g41_g42_slows_and_locks_the_programmed_corners() {
    let path = plate(corner(2.0, 2.0)).expect("the corner rule is cut under G41/G42");
    let c = outline(&path);
    assert!(c.is_sane(&path.moves) && c.anchors.len() == c.programmed.len(), "{c:?}");
    // 2 mm before and after each of the 4 corners, along the part contour.
    assert!((prog_at(c, FEED * 0.5) - 16.0).abs() < 1e-6, "{}", prog_at(c, FEED * 0.5));
    let ls = locks(&path, c);
    assert_eq!(ls.len(), 4, "{ls:?}");
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];
    for g in &ls {
        let ms = inside(c, g);
        assert!(!ms.is_empty(), "a lock with no programmed move: {g:?}");
        assert!(ms.iter().all(|m| m.feed == Some(FEED * 0.5)), "the lock holds over the slowed moves only: {ms:?}");
        assert!((ms.iter().map(|m| len(m)).sum::<f64>() - 4.0).abs() < 1e-6, "{ms:?}");
        assert!(
            ms.iter().any(|m| corners.iter().any(|&(x, y)| (m.to.x - x).abs() < 1e-9 && (m.to.y - y).abs() < 1e-9)),
            "the lock stands round a corner of the part: {ms:?}"
        );
        // The kerf moves under the lock are slowed too (the CL's own record).
        assert!(path.moves[g.first..=g.last].iter().all(|m| m.feed == Some(FEED * 0.5)));
    }
    // Every slowed programmed move is under a lock.
    let locked: usize = ls.iter().map(|g| inside(c, g).len()).sum();
    assert_eq!(locked, c.programmed.iter().filter(|m| m.feed == Some(FEED * 0.5)).count());
    assert!(path.notes.iter().any(|n| n.contains("4 corner(s) found")), "{:?}", path.notes);
}

#[test]
fn with_no_rule_the_compensated_span_keeps_the_old_law() {
    let path = plate(PathRules::default()).unwrap();
    assert!(path.comps.iter().all(|c| c.anchors.is_empty()));
    assert!(path.plasma.unwrap().signals.is_empty());
}

#[test]
fn the_lead_in_rule_slows_and_locks_the_whole_engage_block() {
    let rules = PathRules { lead_in: Some(LeadInRule { feed: 0.4, thc_lock: true }), ..Default::default() };
    let path = plate(rules).unwrap();
    let c = outline(&path);
    assert_eq!(c.programmed[0].feed, Some(FEED * 0.4));
    assert!(c.programmed[1..].iter().all(|m| m.feed == Some(FEED)));
    assert_eq!(locks(&path, c), vec![SignalSpan { first: c.first, last: c.anchors[0], signal: Signal::ThcLock }]);
    assert!(c.programmed[0].arc.is_none() && c.programmed.last().unwrap().arc.is_none());
}

#[test]
fn a_stretch_into_the_engage_block_covers_it_whole_and_says_so() {
    // A cut end 2 mm longer than the 320 mm part contour reaches back
    // 2 mm into the 4 mm lead-in.
    let rules = PathRules { cut_end: Some(EndRule { distance: 322.0, feed: 0.5, thc_lock: true }), ..Default::default() };
    let path = plate(rules).unwrap();
    let c = outline(&path);
    assert!(c.programmed.iter().all(|m| m.feed == Some(FEED * 0.5)), "the whole cut, the engage included");
    assert_eq!(locks(&path, c), vec![SignalSpan { first: c.first, last: c.last, signal: Signal::ThcLock }]);
    // The engage is still one straight block from the pierce.
    assert_eq!(c.programmed[0].from, path.moves[c.first].from);
    assert!(path.notes.iter().any(|n| n.contains("reaches into the G41/G42 engage block, so it covers the whole lead-in")), "{:?}", path.notes);
}

#[test]
fn the_cut_end_rule_runs_along_the_part_contour_into_the_cancel_block() {
    let rules = PathRules { cut_end: Some(EndRule { distance: 10.0, feed: 0.5, thc_lock: true }), ..Default::default() };
    let path = plate(rules).unwrap();
    let c = outline(&path);
    let cancel = c.programmed.last().unwrap();
    assert!((prog_at(c, FEED * 0.5) - 10.0 - len(cancel)).abs() < 1e-6, "{}", prog_at(c, FEED * 0.5));
    assert_eq!(locks(&path, c).len(), 1);
    assert_eq!(locks(&path, c)[0].last, c.last);
}

#[test]
fn an_action_point_under_g41_g42_runs_its_length_along_the_part_contour() {
    let mark = ActionPoint { at: Point2::new(30.0, 0.0), length: 8.0, feed: 1.0, thc_lock: false, signal: Some("MARK".into()) };
    let path = plate(PathRules { actions: vec![mark], ..Default::default() }).unwrap();
    let c = outline(&path);
    let rec = path.plasma.as_ref().unwrap();
    let g = rec.signals.iter().find(|g| g.signal == Signal::Named("MARK".into())).expect("the MARK span");
    let ms = inside(c, g);
    assert!((ms.iter().map(|m| len(m)).sum::<f64>() - 8.0).abs() < 1e-6, "{ms:?}");
    assert!(ms.iter().all(|m| m.from.y.abs() < 1e-9 && m.to.y.abs() < 1e-9), "on the bottom edge: {ms:?}");
}

#[test]
fn an_inside_corner_is_ruled_where_the_offset_reaches_and_refused_where_it_does_not() {
    // 2 mm each side of all six corners: every boundary stands clear of
    // the inside corner's 0.75 mm, where the two offset edges meet.
    let path = ell(corner(2.0, 2.0)).expect("cut");
    let c = outline(&path);
    assert!((prog_at(c, FEED * 0.5) - 24.0).abs() < 1e-6, "{}", prog_at(c, FEED * 0.5));
    assert_eq!(locks(&path, c).len(), 6);
    // 0.2 mm from the inside corner, the control's offset of the part
    // contour has already turned the corner: no kerf point to stand on.
    let why = ell(corner(0.2, 0.2)).unwrap_err().to_string();
    assert!(why.contains("contour C0: under control compensation (G41/G42) a path rule stretch starts or ends at"), "{why}");
    assert!(why.contains("an inside corner closer than the kerf radius"), "{why}");
}

#[test]
fn a_rule_boundary_at_an_inside_corner_stands_where_the_offset_edges_meet() {
    // No distance after the corner: the stretch ends on the inside
    // corner itself, which the control cuts at the meeting point.
    let path = ell(corner(2.0, 0.0)).expect("cut");
    let c = outline(&path);
    assert!((prog_at(c, FEED * 0.5) - 12.0).abs() < 1e-6, "{}", prog_at(c, FEED * 0.5));
    assert_eq!(locks(&path, c).len(), 6);
}
