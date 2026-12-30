//! The bed rule and the box rule of #9983 read a soft jaw at the same place, and one fault is told
//! one time (#10164).
//! Provenance: our own fixtures over plain vise practice.

use super::imported_vise::other_body;
use super::*;

/// The middle of vise A. Its plus jaw face is at Y42.
const A: f64 = 400.0;

/// The vise with the stock, vise A, and vise B at `b`; then a soft jaw 20 thick over the two, from
/// Y27 as it is drawn and `deep` in the bed of A. On the machine it stands against the jaw of A,
/// from Y22.
fn at_two(b: Location, deep: f64) -> (Job, String, String) {
    let mut j = two_vises(CENTRED, at(1000.0, 0.0, 0.0));
    let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(84.0);
    let mut names = Vec::new();
    for place in [at(A, 0.0, 0.0), b] {
        let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(place)).expect("a vise");
        names.push(cmd.name().to_owned());
        j.h.execute(&j.world, cmd);
    }
    let what = Accessory::SoftJaw { width: 170.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
    let jaw = j.insert(&what, at(A + 21.5, 27.0, -deep));
    (j, jaw, names.remove(1))
}

/// The bed of vise B is 5 mm higher. It ends at Y25: the soft jaw is clear of it as it is drawn,
/// and it is in it where it stands. Then the bed starts at Y44, and it is the other way round.
#[test]
fn a_soft_jaw_is_asked_where_it_stands() {
    for (y, held) in [(25.0 - 130.0, true), (44.0 + 130.0, false)] {
        let (mut j, jaw, b) = at_two(at(A + 125.0, y, 5.0), 0.0);
        let text = words("the soft jaw", &jaw, 5.0);
        j.answers(&b, AWAY, held.then_some(text.as_str()), &format!("vise B at Y{y}"));
    }
}

/// The soft jaw is drawn in the jaws of the two vises and in their beds, and no place is clear. The
/// box rule is asked where the old sizes of a block hold the setup: then it has named the soft
/// jaw, and the bed rule does not name it at a place of its own. Else the bed rule says it.
#[test]
fn a_soft_jaw_with_no_place_is_named_one_time() {
    for by_the_box in [true, false] {
        let (mut j, jaw, _) = at_two(at(A + 130.0, 74.0, 0.0), 5.0);
        if by_the_box {
            let name = j.block([20.0, 20.0, 20.0], at(A - 53.0, 23.0, 0.0));
            j.import_over(&name, box_of([-10.0, 277.0, 0.0], [10.0, 297.0, 20.0]));
        }
        let holds = j.holds();
        let named: usize = holds.iter().map(|f| f.what.matches(&format!("the soft jaw '{jaw}' stands")).count()).sum();
        let in_a_bed = holds.iter().filter(|f| f.what.contains(&words("the soft jaw", &jaw, 5.0))).count();
        // Without the block, each of the two beds has the soft jaw in it, at one place.
        assert_eq!((named, in_a_bed), if by_the_box { (1, 0) } else { (2, 2) }, "{by_the_box}: {holds:?}");
        assert!(j.post_at(AWAY).is_err());
    }
}

/// The old sizes hold a block in the old bed of an imported vise, and a plain fixture stands in the
/// real steel of that vise. The box rule names the two from the side of the vise. The bed rule does
/// not name them again from the side of the fixture.
#[test]
fn a_fixture_in_an_imported_vise_is_named_one_time() {
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    let block = j.block([20.0, 10.0, 7.0], at(75.5, 17.0, -5.0));
    j.import_over(&block, box_of([-10.0, 277.0, 0.0], [10.0, 287.0, 7.0]));
    let name = j.file("Stop", box_of([65.5, -22.0, -5.0], [85.5, -12.0, 2.0]));
    let vise = j.vise.clone();
    j.import_over(&vise, other_body(130.0, 0.0));
    let holds = j.holds();
    let named: usize = holds.iter().map(|f| f.what.matches(&format!("fixture '{name}'")).count()).sum();
    assert!(holds.len() == 1 && named == 1, "{holds:?}");
}

/// Two imported blocks that only their old sizes hold, with their real shapes in each other: it is
/// said of the one, and not of the other one again. Clear of each other the job posts.
#[test]
fn two_pieces_in_each_other_are_named_one_time() {
    for (to, held) in [(286.0, true), (287.0, false)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        for (y, lo, hi) in [(17.0, 260.0, 270.0), (-17.0, to + 17.0, to + 27.0)] {
            let name = j.block([20.0, 10.0, 7.0], at(75.5, y, -5.0));
            j.import_over(&name, box_of([-10.0, lo, 0.0], [10.0, hi, 7.0]));
        }
        let vise = j.vise.clone();
        j.answers(&vise, AWAY, held.then_some(" stands 1.000 mm in the block '"), &format!("the second one from Y{to}"));
        let named: usize = j.holds().iter().map(|f| f.what.matches(" mm in the block ").count()).sum();
        assert_eq!(named, usize::from(held), "{:?}", j.holds());
    }
}

/// The soft jaw is drawn in the plus jaws of two vises, with the faces at Y42 and Y37. Against the
/// first one it is Y22 to Y42, and in the higher bed of a third vise. Against the second one it is
/// Y17 to Y37: clear of all where that bed starts at Y39, and that place lets it go. Where the bed
/// starts at Y30, no place is clear.
#[test]
fn one_clear_place_lets_a_soft_jaw_go() {
    for (start, held) in [(39.0, false), (30.0, true)] {
        let mut j = two_vises(CENTRED, at(1000.0, 0.0, 0.0));
        let mut last = String::new();
        for (opening, place) in [(84.0, at(A, 0.0, 0.0)), (74.0, at(A + 125.0, 0.0, 0.0)), (84.0, at(A + 250.0, start + 130.0, 5.0))] {
            let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(opening);
            let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(place)).expect("a vise");
            last = cmd.name().to_owned();
            j.h.execute(&j.world, cmd);
        }
        let what = Accessory::SoftJaw { width: 170.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
        let jaw = j.insert(&what, at(A + 125.0, 27.0, 0.0));
        let text = words("the soft jaw", &jaw, 5.0);
        j.answers(&last, AWAY, held.then_some(text.as_str()), &format!("the third bed from Y{start}"));
    }
}
