//! Gate map: covers app::operation::probe_way_down. Provenance: our own numbers.

use super::*;

const TOUCH: f64 = 20.0;
/// A spindle nose of 150, as on a large mill.
const SPINDLE: Option<(f64, f64)> = Some((75.0, 250.0));

/// The probe of the catalog, a ball of 4 on a stem of 30 and a shank of 20, in a holder of 40.
fn probe() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| Tool { holder_d: 40.0, holder_len: 30.0, ..t }).expect("the probe")
}

fn boxed((min, max): (Point3, Point3)) -> [Point3; 8] {
    corners_of(&Aabb { min, max })
}

fn clear_of(block: (Point3, Point3)) -> bool {
    let (solid, touch) = (boxed(block), Point3::new(0.0, 0.0, TOUCH));
    let (way, rounds) = (Way { touch, low: TOUCH - 2.0, start: 200.0 }, Rounds::of(&probe(), SPINDLE, touch));
    let free = rounds.passes(&probe(), &way, |i| top_of(&solid, rounds.places[i].0, rounds.places[i].1));
    assert!(free || rounds.reach(&solid), "a block in the way is in the reach");
    free
}

/// A wall whose near side is at `x`, up to `top`.
fn wall(x: f64, top: f64) -> (Point3, Point3) {
    (Point3::new(x, -50.0, 0.0), Point3::new(x + 50.0, 50.0, top))
}

#[test]
fn a_block_over_the_touch_is_in_the_way_and_the_touched_one_is_not() {
    let over = |top| (Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, top));
    assert!(clear_of(over(TOUCH)) && clear_of(over(TOUCH - 5.0)) && clear_of(over(TOUCH + 0.001)));
    assert!(!clear_of(over(TOUCH + 0.01)) && !clear_of(over(75.0)));
}

/// Each part of the probe reaches as far as its radius, from its own height up.
#[test]
fn a_wall_is_in_the_way_of_the_part_of_the_probe_that_reaches_it() {
    let g = probe().geom();
    let low = TOUCH - 2.0;
    let (shank, holder) = (low + g.flute_len, low + g.flute_len + g.shank_len);
    assert!(g.radius < g.shank_radius && g.shank_radius < g.holder_radius, "{g:?}");
    for (r, up) in [(g.radius, TOUCH), (g.shank_radius, shank), (g.holder_radius, holder), (75.0, holder + g.holder_len)] {
        assert!(!clear_of(wall(r - 0.2, up + 0.5)), "in the reach of {r}, over {up}");
        assert!(clear_of(wall(r * 1.01 + 0.01, up + 0.5)), "past the reach of {r}, over {up}");
        assert!(clear_of(wall(r - 0.2, up - 0.5)), "in the reach of {r}, under {up}");
    }
}

/// A narrow post all in the round of the spindle is seen: the places are 2 apart there.
#[test]
fn a_narrow_bar_in_the_reach_of_the_spindle_is_in_the_way() {
    for k in 0..40 {
        let x = 30.0 + f64::from(k);
        assert!(!clear_of((Point3::new(x, -3.0, 0.0), Point3::new(x + 2.5, 3.0, 150.0))), "at {x}");
    }
}

/// A tilted block has the height of its slanted top at each point, and none beside it.
#[test]
fn a_tilted_block_has_the_height_of_its_face() {
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let block = boxed((Point3::new(-10.0, -10.0, -10.0), Point3::new(10.0, 10.0, 10.0))).map(|p| Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c));
    let face = |y: f64| 10.0 / c + y * s / c;
    for y in [-10.0, 0.0, 3.0] {
        assert!((top_of(&block, 0.0, y).expect("over it") - face(y)).abs() < 1e-9, "{y}");
    }
    assert!(top_of(&block, 10.1, 0.0).is_none() && top_of(&block, 0.0, 14.0).is_none());
}

/// A stock of `4 * n * n` facets from -13 to 33 in X and Y, high and low by turns, with a second face under it.
fn waves(n: u32) -> Vec<Triangle> {
    let at = |i: u32, j: u32, down: f64| Point3::new(-13.0 + 46.0 * f64::from(i) / f64::from(n), -13.0 + 46.0 * f64::from(j) / f64::from(n), f64::from((i * 7 + j * 3) % 5) - down);
    let square = |i: u32, j: u32, d: f64| [Triangle::new(at(i, j, d), at(i + 1, j, d), at(i, j + 1, d)), Triangle::new(at(i + 1, j, d), at(i + 1, j + 1, d), at(i, j + 1, d))];
    (0..n).flat_map(|i| (0..n).flat_map(move |j| square(i, j, 0.0).into_iter().chain(square(i, j, 9.0)))).collect()
}

/// The own stock is read one time, and only by the facets near each place. The top is
/// the one that a read of every facet gives. The count of the tests has no clock in it:
/// at first each place tested each facet, 25 s for a stock of 196,608.
#[test]
fn a_fine_stock_is_read_near_each_place_only_and_gives_the_same_top() {
    let rounds = Rounds::of(&probe(), SPINDLE, Point3::new(1.0, 2.0, TOUCH));
    let each = rounds.places.len() / ROUNDS;
    for n in [1, 9] {
        let mesh = waves(n);
        let (tops, _) = rounds.tops(&mesh).expect("not cancelled");
        for ((x, y), top) in rounds.places.iter().zip(&tops) {
            assert_eq!(*top, mesh.iter().filter_map(|t| top_of_facet(*t, *x, *y)).reduce(f64::max), "{n}: {x} {y}");
        }
        assert!(tops[..each].iter().all(Option::is_some) && tops[2 * each..3 * each].iter().any(Option::is_none), "the holder is past the stock");
    }
    let mesh = waves(128);
    let (_, tests) = rounds.tops(&mesh).expect("not cancelled");
    let all = mesh.len() * rounds.places.len();
    assert!(tests > 0 && tests * 200 < all, "{tests} of {all}");
}

/// A read that a cancel cut short is a cancel, and never "clear".
#[test]
fn a_cancelled_read_is_no_answer() {
    let _flag = cancel::Scope::install(std::sync::Arc::new(true.into()));
    assert_eq!(Rounds::of(&probe(), SPINDLE, Point3::new(0.0, 0.0, TOUCH)).tops(&waves(2)), Err(GenError::Cancelled));
}

/// Setup2 takes the stock of Setup1, with the part turned by `turn`.
fn taken(turn: [f64; 3]) -> World {
    use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
    let (w, mut h) = (crate::world::new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("part", crate::geometry::cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 3.0))));
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 24.0, dy: 12.0, dz: 20.0 }, Default::default()).expect("its stock"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    // Setup2 had an own block, and does not use it any more.
    if setup_stock::effective(&w, "Setup2") != Some(StockSource::Own) {
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("its own"));
    }
    h.execute(&w, SetStock::new(&w, crate::stock::StockShape::Box { dx: 8.0, dy: 8.0, dz: 20.0 }, Default::default()).expect("an own block"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("takes it"));
    if turn != [0.0; 3] {
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", turn).expect("turned"));
    }
    w
}

/// The outline of the stock that the user declared for Setup1 counts in Setup2 as long
/// as the stock is upright there. Tilted, or turned over, it proves nothing: what it
/// took away is not over it any more.
#[test]
fn only_an_upright_stock_proves_an_outline() {
    for (turn, proves) in [([0.0; 3], true), ([0.0, 0.0, 90.0], true), ([10.0, 0.0, 0.0], false), ([180.0, 0.0, 0.0], false)] {
        let w = taken(turn);
        assert!(setup_stock::has_declared_stock(&w, Some("Setup2")) && setup_stock::uses_carried_stock(&w, Some("Setup2")));
        assert_eq!(declared(&w, "Setup2").as_deref(), Some("Setup1"), "{turn:?}");
        let mesh = facets(&w, "Setup1", "Setup2");
        assert_eq!(mesh.is_some(), proves, "{turn:?}");
        // As it stands there: the long side goes with the turn.
        let half = mesh.map(|m| m.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).fold(0.0, |w, x| f64::max(w, x.abs())));
        assert!(half.is_none_or(|w| (w - if turn[2] == 0.0 { 12.0 } else { 6.0 }).abs() < 1e-3), "{turn:?}: {half:?}");
    }
}
