//! Gate map: covers app::operation::probe_way_down. Provenance: our own numbers.

use super::*;

const TOUCH: f64 = 20.0;

/// The probe of the catalog, a ball of 4 on a stem of 30 and a shank of 20, in a holder of 40.
fn probe() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| Tool { holder_d: 40.0, holder_len: 30.0, ..t }).expect("the probe")
}

fn boxed((min, max): (Point3, Point3)) -> [Point3; 8] {
    corners_of(&Aabb { min, max })
}

fn clear_of(block: (Point3, Point3)) -> bool {
    let solid = Solid { corners: boxed(block), cut: &[] };
    let way = Way { touch: Point3::new(0.0, 0.0, TOUCH), low: TOUCH - 2.0, start: 200.0 };
    passes(&probe(), &way, &|r| in_round(r).filter_map(|(x, y)| solid.height(x, y)).fold(NONE, span))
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
    for (r, up) in [(g.radius, TOUCH), (g.shank_radius, shank), (g.holder_radius, holder)] {
        assert!(!clear_of(wall(r - 0.2, up + 0.5)), "in the reach of {r}, over {up}");
        assert!(clear_of(wall(r * 1.01 + 0.01, up + 0.5)), "past the reach of {r}, over {up}");
        assert!(clear_of(wall(r - 0.2, up - 0.5)), "in the reach of {r}, under {up}");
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
