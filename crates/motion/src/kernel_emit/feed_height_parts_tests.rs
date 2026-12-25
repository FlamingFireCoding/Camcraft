//! Laws of the parts of a column (#8782, `ColumnFloors`): one part above the
//! height the tool comes in at blocks the column, also next to a part that is
//! not read; else one part that is not read makes the column not proved.

use super::feed_height_edge_tests::{CLEAR, GAP, downs, entry_plan, pp, run, run_parts};
use super::*;
use crate::cl::Move;
use camcraft_pathkernel::entry::EntryKind;

/// An unread part, both ways to say it.
const UNREAD: [Option<f64>; 2] = [None, Some(f64::NAN)];
const EMPTY: Option<f64> = Some(f64::NEG_INFINITY);

fn floors(p: [Option<f64>; 4]) -> ColumnFloors {
    ColumnFloors { stock: p[0], fixture: p[1], shank: p[2], holder: p[3] }
}
/// `rest` for each part, but `z` for part `i`.
fn with(i: usize, z: Option<f64>, rest: Option<f64>) -> [Option<f64>; 4] {
    let mut p = [rest; 4];
    p[i] = z;
    p
}
/// An air entry with its approach at Z 6.5, and its exit at `exit_z`.
fn plan(x: f64, exit_z: f64) -> (Plan, f64) {
    let level = -10.0;
    (entry_plan(vec![pp(x, 30.0, 6.5 - level)], vec![pp(x, 30.0, 0.0)], EntryKind::Air, level, exit_z), level)
}
fn go(p: [Option<f64>; 4]) -> Result<Vec<Move>, &'static str> {
    run_parts(&[plan(25.0, CLEAR)], 6.0, &move |_, _| floors(p), GAP).map(|e| e.path.moves).map_err(|e| e.reason())
}

/// Pin (#8823 third pre-read, point 2): a column with one part of the tool
/// not proved is not proved, whichever part it is, when no part that is read
/// is above the tool: the moves are those without the proof. With each part
/// read there is one rapid down, and each part can set it.
#[test]
fn a_column_with_one_part_not_proved_is_not_proved() {
    let before = run(&[plan(25.0, CLEAR)], 6.0, None);
    for i in 0..4 {
        for unread in UNREAD {
            for rest in [f64::NEG_INFINITY, 0.0, 9.0, CLEAR] {
                assert_eq!(go(with(i, unread, Some(rest))).as_ref(), Ok(&before), "part {i} {unread:?}, the others {rest}");
            }
        }
        for rest in [EMPTY, Some(0.0)] {
            let d = downs(&go(with(i, Some(9.0), rest)).unwrap());
            assert_eq!(d.iter().map(|q| q.to.z).collect::<Vec<_>>(), [9.0 + GAP], "part {i} sets the floor, the others {rest:?}");
            assert_eq!(go(with(i, Some(f64::INFINITY), rest)), Err(COLUMN_BLOCKED), "part {i} has no free height");
        }
    }
}

/// Pin (#8823 fourth pre-read, point 1): one read part above the tool blocks
/// the column, whatever the unread parts are (they can only make the floor
/// higher): a clamp at Z 30 at clearance 25 with a holder that is not read is
/// refused by name, never the lateral rapid into the clamp.
#[test]
fn a_blocked_part_next_to_an_unread_one_is_refused_by_name() {
    assert_eq!(go([Some(0.0), Some(30.0), Some(0.0), None]), Err(COLUMN_BLOCKED));
    for i in 0..4 {
        for unread in UNREAD {
            for high in [CLEAR + 1e-3, 30.0, f64::MAX, f64::INFINITY] {
                assert_eq!(go(with(i, Some(high), unread)), Err(COLUMN_BLOCKED), "only part {i} read, {high}");
                assert_eq!(go(with(i, unread, Some(high))), Err(COLUMN_BLOCKED), "part {i} not read, the others {high}");
            }
        }
    }
}

/// Pin: "above the tool" is above the height the tool comes in at, not above
/// the clearance height: after an exit at Z 30, a part at Z 28 next to an
/// unread one gives the moves without the proof, and one at Z 31 is refused.
#[test]
fn a_part_next_to_an_unread_one_is_read_against_the_exit_height() {
    let plans = [plan(25.0, 30.0), plan(75.0, CLEAR)];
    let two = |z: f64| {
        let f = move |q: crate::geo2d::Point2, _: f64| if q.x < 50.0 { floors([None; 4]) } else { floors(with(1, Some(z), None)) };
        run_parts(&plans, 6.0, &f, GAP).map(|e| e.path.moves).map_err(|e| e.reason())
    };
    assert_eq!(two(28.0), Ok(run(&plans, 6.0, None)));
    assert_eq!(two(31.0), Err(COLUMN_BLOCKED));
}

/// Pin: nothing under any part (`-inf`) is no proof, and the descent is fed
/// from the clearance height; a finite floor far below (the table, say) is
/// one, and the rapid goes down to the first point.
#[test]
fn an_empty_column_is_fed_and_a_far_floor_gives_the_rapid() {
    assert_eq!(floors([EMPTY; 4]).floor(), EMPTY);
    assert_eq!(go([EMPTY; 4]), Ok(run(&[plan(25.0, CLEAR)], 6.0, None)));
    let d = downs(&go(with(1, Some(-100.0), EMPTY)).unwrap());
    assert_eq!(d.len(), 1);
    assert!((d[0].to.z - 6.5).abs() < 1e-9, "down to the first point, not Z {}", d[0].to.z);
}
