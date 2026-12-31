//! The bounds of [`super`]: a square that a cut clears has no point where the cut
//! leaves the stock over the cutter of the rapid.
//! Provenance: our own numbers on the profiles of our own cutters.

use super::*;
use crate::verify::{Cutter, ToolGeom};

const R: f64 = 3.0;
/// The rapid along X at Y0, and the radius it is read at: one tolerance under its own.
const D: f64 = R - 0.01;

fn cutters() -> [(&'static str, Lift); 4] {
    let g = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 20.0, shank_radius: R, shank_len: 20.0, holder_radius: R, holder_len: 20.0 };
    let flat = Cutter::flat(&g);
    [
        ("flat", Lift::of(flat)),
        ("bull", Lift::of(Cutter { corner_r: 1.0, ..flat })),
        ("ball", Lift::of(Cutter { corner_r: R, ..flat })),
        ("point", Lift::of(Cutter { tip_angle: 118.0, ..flat })),
    ]
}

fn at(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The square of half side `half` about `p` under the rapid `a -> b` with its tip at `low`.
fn over(cutter: &Lift, (a, b): (Point2, Point2), p: Point2, half: f64, low: f64) -> Over {
    let hd = half * std::f64::consts::SQRT_2;
    let min_rho = (dist2_seg(p, a, b).sqrt() - hd).max(0.0);
    Over { p, hd, low, min_tip: low + cutter.lift_at(min_rho), slack: 0.01 }
}

/// Whether the read drops the square.
fn dropped(read: &CutRead, (a, b): (Point2, Point2), sq: &Over) -> bool {
    let chords: Vec<usize> = (0..read.cuts.len()).collect();
    let r = R + 0.01;
    let max_rho = (dist2_seg(sq.p, a, b).sqrt() + sq.hd).min(D) + (r - D);
    let piece = super::super::rapids_capsule::piece_near(a, b, sq.p, sq.hd);
    read.cover(&chords, sq, &Beside { piece, margin: r - D, max_rho }, false).is_some()
}

#[test]
fn a_dropped_square_has_no_point_where_the_cut_stands_over_the_rapid() {
    let rapid = (at(-4.0, 0.0), at(4.0, 0.0));
    let mut seen = [0_usize; 2];
    for (name, cutter) in &cutters() {
        // Beside the rapid by `off`, turned by `turn`, and one that goes down 1 mm on its way.
        for (off, turn, fall) in [(0.0, 0.0, 0.0), (0.004, 0.0, 0.0), (0.015, 0.0, 0.0), (2.0, 0.0, 0.0), (-2.6, 0.3, 0.0), (0.0, 0.0, 1.0), (1.2, -0.4, 1.0)] {
            let cut = Cut::sloped(at(-9.0, off - 9.0 * turn), at(9.0, off + 9.0 * turn), fall, 0.0, 0);
            for (wider, lift) in [(0.0, 0.0), (0.01, 0.0), (0.0, 0.3), (0.01, 0.3), (0.0, 1.1), (0.01, 1.1)] {
                let read = CutRead { cuts: &[cut], cutter, radius: R, wider };
                for half in [1.5, 0.4, 0.1, 0.02, 0.0025] {
                    for (ix, iy) in (-8..=8).flat_map(|x| (-8..=8).map(move |y| (x, y))) {
                        let p = at(f64::from(ix) * 0.9, f64::from(iy) * 0.373);
                        let is = dropped(&read, rapid, &over(cutter, rapid, p, half, lift));
                        seen[usize::from(is)] += 1;
                        if !is {
                            continue;
                        }
                        for (jx, jy) in (-4..=4).flat_map(|x| (-4..=4).map(move |y| (x, y))) {
                            let q = at(p.x + f64::from(jx) * 0.25 * half, p.y + f64::from(jy) * 0.25 * half);
                            let rho = dist2_seg(q, rapid.0, rapid.1).sqrt();
                            if rho > D {
                                continue; // not under the rapid
                            }
                            let far = dist2_seg(q, cut.a, cut.b).sqrt();
                            let left = cut.z_at(q) + cutter.lift_at((far - wider).min(R));
                            let tool = lift + cutter.lift_at(rho);
                            assert!(far <= R + 0.01 + 1e-9, "{name} {off} {turn} {fall}: the cut does not reach {q:?}");
                            assert!(left <= tool + 2.0 * LEVEL, "{name} {off} {turn} {fall} wider {wider} at {lift}: {left} over {tool} at {q:?}, half {half}");
                        }
                    }
                }
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 1000), "both answers are met: {seen:?}");
}

/// The two bounds alone never prove a rapid beside its own cut near the rim of a ball.
#[test]
fn a_rapid_back_over_its_own_cut_is_proved_in_large_squares() {
    let rapid = (at(-4.0, 0.0), at(4.0, 0.0));
    for (name, cutter) in &cutters() {
        for (wider, off) in [(0.0, 0.0), (0.01, 0.0), (0.01, 0.009)] {
            let cut = Cut::flat(at(-9.0, off), at(9.0, off), 0.0, 0);
            let read = CutRead { cuts: &[cut], cutter, radius: R, wider };
            for y in [0.0, 1.5, 2.9, -2.9] {
                assert!(dropped(&read, rapid, &over(cutter, rapid, at(0.0, y), 0.5, 0.0)), "{name}: wider {wider}, off {off}, Y{y}");
                let under = dropped(&read, rapid, &over(cutter, rapid, at(0.0, y), 0.5, -0.02));
                assert!(!under, "{name}: a rapid 0.02 mm under its cut is not proved, Y{y}");
            }
        }
    }
}

/// #9769 reads each cut half a cell smaller: a column stands as high as the highest
/// point that the cut leaves within that half cell.
#[test]
fn a_column_with_a_round_reads_the_farthest_point_of_it() {
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 20.0, shank_radius: R, shank_len: 20.0, holder_radius: R, holder_len: 20.0 };
    let region = crate::geo2d::Region::new(Vec::new()).expect("an empty region");
    let cx = crate::verify::VerifyContext { region: &region, tool: &tool, stock_top_z: 9.0, ..crate::verify::VerifyContext::default() };
    let path = crate::cl::Toolpath::default();
    let rest = Rest::new(&path, &cx, 0.01, &[]);
    let cut = [Cut::flat(at(-9.0, 0.0), at(9.0, 0.0), 1.0, 0)];
    let round = 0.25;
    let column = |cutter: &Lift, y: f64| {
        let read = CutRead { cuts: &cut, cutter, radius: R, wider: 0.0 };
        read.column(&rest, cut.iter(), (at(0.0, y), round), 9.0, (R - round) * (R - round), 0)
    };
    for (name, cutter) in &cutters() {
        for y in [0.0, 1.0, -2.5] {
            let want = 1.0 + cutter.lift_at(f64::abs(y) + round);
            assert!((column(cutter, y) - want).abs() < 1e-9, "{name} at Y{y}: {} is not {want}", column(cutter, y));
        }
        assert_eq!(column(cutter, 2.8), 9.0, "{name}: the cut does not hold the round");
    }
}

/// The slope search is left out where [`Cut::over`] says that the cut is over a height. So the cut
/// is not lower than that there, also not where another place of the slope is the lowest.
#[test]
fn a_cut_that_is_over_a_height_for_certain_is_over_it() {
    let mut seen = [0_usize; 2];
    for (name, cutter) in &cutters() {
        for (za, zb) in [(0.0, 0.0), (3.0, 0.0), (0.0, 7.5)] {
            for sure in [true, false] {
                let cut = Cut { sure, ..Cut::sloped(at(-4.0, 1.0), at(5.0, -2.0), za, zb, 0) };
                for (ix, iy) in (-40..=40).flat_map(|x| (-30..=30).map(move |y| (x, y))) {
                    let q = at(f64::from(ix) * 0.193, f64::from(iy) * 0.171);
                    let Some(left) = cut.left_at(q, R, cutter, f64::INFINITY) else { continue };
                    let rho = dist2_seg(q, cut.a, cut.b).sqrt().min(R);
                    for under in [-0.5, 0.0, 0.7, 2.0, 5.0, left - 1e-3, left, left + 1e-3] {
                        let over = cut.over(q, R, rho, cutter, under);
                        seen[usize::from(over)] += 1;
                        assert!(!over || left > under, "{name} {za} {zb}: {left} at {q:?} is not over {under}");
                    }
                }
            }
        }
    }
    assert!(seen[0] > 1000 && seen[1] > 1000, "both answers occur: {seen:?}");
}
