//! Pins of `new_arcs` (#8738): in a job of the app the generator gives the lines, and
//! the arcs go into the complete path. Provenance: our own test geometry.

use super::super::super::contour::ContourParams;
use super::super::tests::{block, cut, params, rings, round, spec, span};
use super::super::{refit, xy};
use super::*;
use crate::cl::MoveKind;
use crate::geometry::Point3;

/// A cut of 60 lines on each of two levels, and the same with its new arcs.
fn two() -> (Toolpath, Toolpath) {
    let mut path = cut(&round(0.0, 128)[20..=80], 5.0);
    path.moves.extend(cut(&round(0.0, 128)[20..=80], 0.0).moves);
    let arcs = refitted(&path);
    assert!(arcs.moves.iter().filter(|m| m.arc.is_some()).count() >= 2 && arcs.moves.len() < 16);
    (path, arcs)
}

fn refitted(path: &Toolpath) -> Toolpath {
    let p: ContourParams = params(0.01);
    let mut known = rings(0.0, &p);
    known.read(5.0, &round(0.0, 128), &p);
    refit(path.clone(), &known, &p, &spec(vec![block([90.0, 0.0, -5.0], [95.0, 5.0, 20.0])]))
}

#[test]
fn a_job_gets_its_new_arcs_at_the_end() {
    let (path, arcs) = two();
    let ((first, last), new) = watched(|| (refitted(&path), given(path.clone())));
    assert_eq!((&first, &last, new), (&path, &arcs, true));
    // What the app puts round the cuts stays, and the spans move with it.
    let link = Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 15.0), Point3::new(9.0, 0.0, 15.0), None);
    let round = |t: &Toolpath, at: usize| {
        let mut t = t.clone();
        t.moves.insert(0, link);
        t.moves.push(link);
        t.comps = vec![span(at, at)];
        t.notes = vec!["a note".into()];
        t
    };
    let (last, _) = watched(|| (refitted(&path), given(round(&path, 125))).1);
    assert_eq!(last, round(&arcs, arcs.moves.len() + 1));
}

#[test]
fn an_arc_may_take_the_first_and_the_last_line_of_its_cut() {
    let (path, arcs) = two();
    let arc = arcs.moves.iter().copied().find(|m| m.arc.is_some()).expect("an arc");
    let whole = |at| Swap { at, end: at + 60, arc };
    let (made, new) = watched(|| (keep(&path, &[whole(1), whole(63)]), given(path.clone())).1);
    assert!(new && made.moves == [path.moves[0], arc, path.moves[61], path.moves[62], arc, path.moves[123]]);
}

#[test]
fn a_cut_with_other_lines_gets_no_arc() {
    let (path, arcs) = two();
    let get = |t: &Toolpath| watched(|| (refitted(&path), given(t.clone())).1);
    // The last line of the first cut is gone: only the second one gets its arcs.
    let mut less = path.clone();
    less.moves.remove(60);
    let (got, new) = get(&less);
    let end = arcs.moves.iter().rposition(|m| m.kind == MoveKind::Plunge).expect("a second cut");
    assert!(new && got.moves[..61] == less.moves[..61] && got.moves[61..] == arcs.moves[end..]);
    let mut other = path.clone();
    other.moves.iter_mut().for_each(|m| m.feed = m.feed.map(|f| f + 1.0));
    assert_eq!(get(&other), (other.clone(), false));
    assert_eq!(watched(|| given(path.clone())), (path.clone(), false), "no arc was made");
    assert_eq!(given(path.clone()), path, "and outside of a job none is kept");
}

#[test]
fn a_job_without_new_arcs_has_the_lines() {
    let (path, arcs) = two();
    let none = without(|| (refitted(&path), given(path.clone())));
    assert_eq!(none, (path.clone(), path.clone()));
    let inner = without(|| watched(|| { refitted(&path); given(path.clone()) }));
    assert_eq!(inner, (path.clone(), false));
    // A job in a job, and one that panics, leave the outer one as it was.
    let (made, new) = watched(|| {
        refitted(&path);
        assert_eq!(without(|| refitted(&path)), path);
        assert!(std::panic::catch_unwind(|| without(|| panic!("in the job"))).is_err());
        assert!(!watched(|| ()).1);
        given(path.clone())
    });
    assert!(new && made == arcs);
    assert_eq!(refitted(&path), arcs, "and after it the arcs come at once");
    assert_eq!(xy(arcs.moves[0].to), round(0.0, 128)[20]);
}
