//! The tests of [`super`]: pieces of a contact and what each one is.
//! Provenance: our own figures.

use super::{CELL, length, pieces, sum};
use crate::held_stock::Range;

/// Is the contact a line, that gives no length?
fn draws_back(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> bool {
    length(piece, film, (false, false), deep).is_none()
}

/// Is it one on the edge of a stock?
fn is_round(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> bool {
    length(piece, film, (true, true), deep).is_none()
}

/// The material is `solid`, over the whole width.
fn read(solid: &[Range], range: Range) -> Vec<Range> {
    pieces(range, (0.0, 1.0), 1.0, |u, _| solid.iter().any(|r| r.0 <= u && u <= r.1))
}

#[test]
fn no_part_of_a_contact_counts_twice_at_any_place_and_any_gap() {
    for gap in [0.001, 0.004, 0.009, 0.011, 0.02, 0.1] {
        for k in 0..97 {
            let x = -3.0 + 0.0137 * f64::from(k);
            let solid = [(x, x + 0.3), (x + 0.3 + gap, x + 0.5 + gap), (x + 0.5 + 2.0 * gap, x + 0.7 + 2.0 * gap)];
            let found = read(&solid, (-5.0, 5.0));
            assert!(found.windows(2).all(|w| w[0].1 <= w[1].0), "{gap} {x}: {found:?}");
            // A step can go over air that is under one step wide, and over no more.
            let air = if gap < CELL { 2.0 * gap } else { 0.0 };
            let left = sum(&found);
            assert!(left > 0.7 - 1e-6 && left < 0.7 + air + 1e-6, "{gap} {x}: {left} {found:?}");
        }
    }
}

#[test]
fn an_empty_range_or_one_with_no_number_has_no_contact() {
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    for bad in [(1.0, 0.0), (0.0, 0.0), (nan, 1.0), (0.0, nan), (nan, nan), (inf, -inf), (-inf, inf), (0.0, inf)] {
        assert!(pieces(bad, (0.0, 1.0), 1.0, |_, _| true).is_empty(), "{bad:?}");
        assert!(pieces((0.0, 0.5), bad, 1.0, |_, _| true).is_empty(), "{bad:?}");
    }
    // Shorter than the film that each end keeps free: read, in its own ends.
    let hair = pieces((0.0, 1e-4), (0.0, 1.0), 1.0, |_, _| true);
    assert!((sum(&hair) - 1e-4).abs() < 1e-9, "{hair:?}");
}

/// The contact that the surface `back` (how far behind the steel it is at `u`) has in a
/// film of 0.02 mm, where the face is read `off` mm too far in.
fn line(back: impl Fn(f64) -> f64, off: f64) -> bool {
    let deep = |u: f64, d: f64| back(u) <= d + off;
    let on: Vec<f64> = (-3000..3000).map(|k| 0.001 * f64::from(k)).filter(|u| deep(*u, 0.01)).collect();
    draws_back((on[0], on[on.len() - 1]), 0.02, &deep)
}

fn round(d: f64) -> impl Fn(f64) -> f64 {
    move |u| if 2.0 * u.abs() > d { f64::INFINITY } else { 0.5 * d - (0.25 * d * d - u * u).sqrt() }
}

#[test]
fn a_round_and_a_corner_draw_back_wherever_the_face_is_read() {
    for off in [-0.008, 0.0, 0.006, 0.012] {
        for d in [1.2, 3.0, 6.0, 18.0, 19.05, 22.0, 40.0] {
            assert!(line(round(d), off), "{d} {off}");
        }
        for deg in [2.0_f64, 5.0, 30.0, 45.0, 60.0, 88.0] {
            let lean = deg.to_radians().tan();
            assert!(line(|u| if u < 0.0 { -u * lean } else { u / lean }, off), "{deg} {off}");
        }
    }
}

/// How far behind its outermost point a round of `d` with `n` facets is, turned by
/// `turn` of a facet. 0: a flat is at the steel.
fn model(d: f64, n: u32, turn: f64) -> impl Fn(f64) -> f64 {
    let step = std::f64::consts::TAU / f64::from(n);
    let ring: Vec<(f64, f64)> = (0..n).map(|k| (step * (f64::from(k) + 0.5 + turn)).sin_cos()).map(|(x, y)| (0.5 * d * x, -0.5 * d * y)).collect();
    let low = ring.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    move |u| {
        let sides = (0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()]));
        let at = sides.filter(|(a, b)| (a.0 - u) * (b.0 - u) <= 0.0 && a.0 != b.0).map(|(a, b)| a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0));
        at.fold(f64::INFINITY, f64::min) - low
    }
}

#[test]
fn a_round_model_draws_back_at_any_size_any_number_of_facets_and_any_turn() {
    let (mut read, mut wrong) = (0, Vec::new());
    for d in [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.7, 17.0, 20.0, 25.0, 40.0, 60.0] {
        for n in [12, 16, 20, 24, 30, 36, 48, 64, 72, 90, 128, 180, 360] {
            for turn in [0.0, 0.003, 0.02, 0.1, 0.23, 0.37, 0.5] {
                let back = model(d, n, turn);
                // Its lowest corner is beside the middle when it is turned.
                let low = -0.5 * d * (std::f64::consts::TAU * (0.5 - turn) / f64::from(n)).sin();
                let on = (-1500..1500).map(|k| low + 0.002 * f64::from(k)).filter(|u| back(*u) <= 0.02);
                let ends = on.fold((f64::INFINITY, -f64::INFINITY), |e: Range, u| (e.0.min(u), e.1.max(u)));
                // Over 1.0 mm is no small contact: nobody asks.
                if ends.1 - ends.0 > 1.0 {
                    continue;
                }
                read += 1;
                let deep = |u: f64, d: f64| back(u) <= d;
                if !draws_back(ends, 0.02, &deep) || !is_round(ends, 0.02, &deep) {
                    wrong.push((d, n, turn));
                }
            }
        }
    }
    assert!(read > 300 && wrong.is_empty(), "{} of {read}: {wrong:?}", wrong.len());
}

#[test]
fn the_edge_of_a_block_is_no_round_side() {
    for deg in [2.0_f64, 5.0, 20.0, 45.0, 70.0, 88.0] {
        let lean = deg.to_radians().tan();
        let back = |u: f64| if u < 0.0 { -u * lean } else { u / lean };
        assert!(!is_round((-0.02 / lean, 0.02 * lean), 0.02, &|u, d| back(u) <= d), "{deg}");
    }
}

#[test]
fn a_flat_or_a_thin_leg_does_not_draw_back() {
    for off in [-0.008, 0.0, 0.006, 0.012] {
        for half in [0.0127, 0.15, 0.48] {
            // Alone, with a wide body 0.03 and 0.3 mm behind it, and with bevelled corners.
            for body in [f64::INFINITY, 0.03, 0.06, 0.3] {
                assert!(!line(|u| if u.abs() <= half { 0.0 } else { body }, off), "{half} {body} {off}");
            }
            if half > 0.1 {
                assert!(!line(|u| (u.abs() - half).max(0.0), off), "{half} bevelled {off}");
            }
        }
        // The flat and the lean of its bevels: a round of 11 facets and fewer has such.
        for (wide, lean, go) in [(0.8325, 37.75_f64, 0.757), (0.7912, 43.6, 0.549), (0.8632, 47.23, 0.665), (0.8912, 52.0, 0.684)] {
            let back = |u: f64| if u.abs() > 0.5 * wide + go { f64::INFINITY } else { (u.abs() - 0.5 * wide).max(0.0) * lean.to_radians().tan() };
            assert!(!line(back, off), "{wide} with bevels at {lean} {off}");
        }
        for d in [0.3, 0.6, 0.9] {
            assert!(!line(round(d), off), "{d} {off}");
            let corner = d * std::f64::consts::FRAC_1_SQRT_2;
            assert!(!line(|u| if u.abs() > corner { f64::INFINITY } else { u.abs() }, off), "square {d} {off}");
        }
    }
}
