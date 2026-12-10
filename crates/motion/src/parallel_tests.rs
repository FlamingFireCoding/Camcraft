//! #4444 part 2 pins: the parts of one generation give the same output,
//! the same refusal and the same progress count on 1 thread and on N.
//! Gate map: `camcraft-motion` lib tests (quick tier).

use super::*;
use crate::geo2d::{Loop, Point2, Region};
use std::sync::atomic::AtomicBool;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sq(x0: f64, y0: f64, s: f64) -> Loop {
    Loop::new(vec![p(x0, y0), p(x0 + s, y0), p(x0 + s, y0 + s), p(x0, y0 + s)]).expect("square")
}

/// A 60 mm plate with two square holes and an L-shaped notch area.
fn fixture() -> Region {
    let l = Loop::new(vec![p(70.0, 0.0), p(110.0, 0.0), p(110.0, 15.0), p(85.0, 15.0), p(85.0, 40.0), p(70.0, 40.0)]).expect("L");
    Region::new(vec![sq(0.0, 0.0, 60.0), sq(10.0, 10.0, 12.0), sq(35.0, 30.0, 15.0), l]).expect("region")
}

/// The pool of `n` threads the test runs in, so the result does not hang
/// on the machine's core count.
fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("pool")
}

/// The offset rings of the fixture: each one an independent part, the way
/// the Z levels and region pieces of a kernel plan are.
fn rings(threads: usize) -> Result<Vec<Region>, GenError> {
    rings_scoped(threads, None, None)
}

/// [`rings`] on a generation thread that has the cancel flag and the
/// progress sink of the caller installed (the pool's thread calls the
/// parts, as a batch job does).
fn rings_scoped(threads: usize, flag: Option<Arc<AtomicBool>>, sink: Option<Arc<crate::progress::Progress>>) -> Result<Vec<Region>, GenError> {
    let area = fixture();
    let steps: Vec<f64> = (1..=24).map(|k| -0.75 * f64::from(k)).collect();
    pool(4).install(|| {
        let _cancel = flag.map(crate::cancel::Scope::install);
        let _progress = sink.map(crate::progress::Scope::install);
        map_parts_with(threads, &steps, |d| {
            crate::cancel::check()?;
            Ok(area.offset(*d)?)
        })
    })
}

#[test]
fn one_thread_and_n_threads_give_the_same_parts_in_input_order() {
    let one = rings(1).expect("serial");
    assert_eq!(one.len(), 24);
    assert!(one.iter().any(|r| r.loops().is_empty()), "the fixture runs out of material: empty parts are in the comparison too");
    for n in [0, 2, 3, 4, 7] {
        assert_eq!(rings(n).expect("threaded"), one, "{n} threads");
    }
}

#[test]
fn the_refusal_is_the_lowest_failing_part_for_any_thread_count() {
    let items: Vec<usize> = (0..40).collect();
    for n in 1..=6 {
        let r = pool(6).install(|| {
            map_parts_with(n, &items, |&i| if i == 7 || i == 23 { Err(GenError::Invalid(format!("part {i}"))) } else { Ok(i) })
        });
        assert_eq!(r, Err(GenError::Invalid("part 7".into())), "{n} threads");
    }
}

#[test]
fn a_panic_in_one_part_is_one_clean_refusal() {
    let items: Vec<usize> = (0..12).collect();
    for n in [1, 4] {
        let r = pool(4).install(|| {
            map_parts_with(n, &items, |&i| {
                if i == 9 {
                    panic!("a test part fails");
                }
                Ok(i)
            })
        });
        assert_eq!(r, Err(GenError::Invalid(PART_PANICKED.into())), "{n} threads");
    }
    // An earlier refusal still comes first: the serial order.
    let r = pool(4).install(|| {
        map_parts_with(4, &items, |&i| match i {
            2 => Err(GenError::Empty("part 2".into())),
            9 => panic!("a test part fails"),
            _ => Ok(i),
        })
    });
    assert_eq!(r, Err(GenError::Empty("part 2".into())));
}

#[test]
fn the_callers_cancel_flag_stops_the_threaded_parts() {
    let flag = Arc::new(AtomicBool::new(true));
    for n in [1, 4] {
        assert_eq!(rings_scoped(n, Some(Arc::clone(&flag)), None), Err(GenError::Cancelled), "{n} threads");
    }
}

#[test]
fn the_callers_progress_counts_every_part_and_changes_no_output() {
    let mut seen = Vec::new();
    for n in [1, 4] {
        let sink = Arc::new(crate::progress::Progress::new());
        sink.add_total(24);
        let out = rings_scoped(n, None, Some(Arc::clone(&sink))).expect("rings");
        let r = sink.reading();
        assert_eq!((r.steps, r.total), (24, 24), "{n} threads: one step per part, on the caller's sink");
        seen.push(out);
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn at_most_the_limit_of_parts_run_at_one_time() {
    let now = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let items: Vec<usize> = (0..24).collect();
    let out = pool(6).install(|| {
        map_parts_with(2, &items, |&i| {
            let k = now.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(k, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(2));
            now.fetch_sub(1, Ordering::SeqCst);
            Ok(i)
        })
    });
    assert_eq!(out, Ok(items));
    assert!(peak.load(Ordering::SeqCst) <= 2, "peak {}", peak.load(Ordering::SeqCst));
}

#[test]
fn an_empty_list_gives_no_parts() {
    let none: [u8; 0] = [];
    assert_eq!(map_parts_with(4, &none, |&b| Ok(b)), Ok(Vec::new()));
}
