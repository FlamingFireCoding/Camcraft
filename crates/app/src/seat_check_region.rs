//! The contact as a region (#9505): how much of the height of the stock stands in
//! the jaws, and how thin a contact on a top is across its own sides, as a tube
//! rim at a corner or a bar at an angle, whose shadows on the two axes are wide.
//! Each is then judged as any length ([`scan::length`]).
//! Provenance: our own design over `held_stock`.

use super::{Contact, ENOUGH, Grip, joined, scan};
use crate::held_stock::{Foot, Plan, Range, TOL};
use crate::vise_grip::around;

use super::Scene;

/// Places over the width of a jaw that the height is read at, at most.
const ACROSS: usize = 256;

/// How much of the height `z` of the stock stands at the faces `on` of two jaws over
/// the width `wide`: the worst jaw.
pub(super) fn of_height(s: &Scene, plan: &Plan, z: Range, wide: Range, on: Range) -> Grip {
    // A jaw with no stock has no word of its own: the width says what is not known.
    let jaw = |face, into| height_at(s, plan, (z, wide), (face, into)).unwrap_or(Grip::Held);
    Grip::worst([jaw(on.0, 1.0), jaw(on.1, -1.0)].into_iter())
}

/// The same at one jaw, its face at `face` across and the stock `into` (1 or -1) from it;
/// `None` where no stock stands there.
pub(super) fn height_at(s: &Scene, plan: &Plan, (z, wide): (Range, Range), (face, into): (f64, f64)) -> Option<Grip> {
    let film = s.held.tol;
    let far = face + into * film;
    let foot: Foot = (wide, (face.min(far), face.max(far)));
    let us: Vec<f64> = match s.held.near(plan, [foot.0, foot.1, z]) {
        Some(near) => near.lengths(0, None).iter().map(|r| 0.5 * (r.0 + r.1)).collect(),
        None => (0..ACROSS).map(|k| wide.0 + (wide.1 - wide.0) * (k as f64 + 0.5) / ACROSS as f64).collect(),
    };
    let spans = |u: f64, v: f64| {
        let (x, y) = plan.world(u, v);
        s.held.spans_at(x, y).unwrap_or_default()
    };
    let mut pieces: Vec<Range> = Vec::new();
    let mut stand: Vec<f64> = Vec::new();
    for &u in &us {
        let mut any = false;
        for v in [face + into * 0.5 * film, face + into * (film - 1e-6)] {
            for p in spans(u, v).iter().map(|p| (p.0.max(z.0), p.1.min(z.1))).filter(|p| p.1 - p.0 > 0.0) {
                pieces.push(p);
                any = true;
            }
        }
        if any {
            stand.push(u);
            pieces = joined(pieces);
            if scan::sum(&pieces) > ENOUGH {
                return Some(Grip::Held);
            }
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let step = stand.len().div_ceil(64).max(1);
    let deep = |h: f64, d: f64| h >= z.0 && h <= z.1 && stand.iter().step_by(step).any(|&u| spans(u, face + into * d).iter().any(|p| p.0 <= h && h <= p.1));
    // The line of a round side that lies along the jaw is no small grip.
    let left = scan::sum(&pieces);
    if left > ENOUGH || pieces.iter().any(|&p| scan::draws_back(p, film, &deep)) { Some(Grip::Held) } else { Some(Grip::Small(left)) }
}

/// The step of the places that a region is looked over at, mm.
const GRID: f64 = 0.2;
/// At most so many places; a larger contact is not looked over.
const PLACES: f64 = 250_000.0;
/// A round of this radius, mm, in the contact: it is wide.
const WIDE: f64 = 0.499;
/// The step of a fine look for that round, mm, and so many steps to each side.
const FINE: (f64, i32) = (0.025, 12);
/// At most so many thick places are looked round.
const THICK: usize = 32;

/// A contact on a top whose shadows are wide: a warning when no round of 1.0 mm
/// fits in it, with its thickness across its sides.
pub(super) fn of_region(c: &Contact, ranges: [Range; 2]) -> Grip {
    if !ranges.into_iter().all(scan::has_length) {
        return Grip::Held;
    }
    let large = |[a, o]: [Range; 2]| (a.1 - a.0) * (o.1 - o.0) > PLACES * GRID * GRID;
    // A larger foot, as that of a wide plate: the box of the contact is looked over.
    let boxed = if large(ranges) { c.top.and_then(|z| c.s.held.contact_box(c.plan, (ranges[0], ranges[1]), z)) } else { Some(ranges) };
    let Some([along, over]) = boxed.filter(|&b| !large(b) && b.into_iter().all(scan::has_length)) else { return Grip::Held };
    let inside = |u: f64, v: f64| u >= along.0 && u <= along.1 && v >= over.0 && v <= over.1 && c.stands(u, v);
    let disc = |u: f64, v: f64| {
        [(WIDE, 16_u32), (0.5 * WIDE, 8)].into_iter().all(|(r, n)| {
            (0..n).all(|k| {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
                inside(u + r * cos, v + r * sin)
            })
        })
    };
    let places = |r: Range| (0..).map(move |k| r.0 + GRID * (f64::from(k) + 0.5)).take_while(move |p| *p < r.1);
    let mut solid = Vec::new();
    for u in places(along) {
        for v in places(over) {
            if !c.stands(u, v) {
                continue;
            }
            if disc(u, v) {
                return Grip::Held;
            }
            solid.push((u, v));
        }
    }
    // The chord through a place in a direction: how far the stock goes to each side.
    let reach = |(u, v): Range, (du, dv): Range| {
        let stands = |t: f64| inside(u + t * du, v + t * dv);
        let (mut yes, mut no) = (0.0, None);
        while yes < 1.2 {
            if !stands(yes + 0.05) {
                no = Some(yes + 0.05);
                break;
            }
            yes += 0.05;
        }
        let Some(mut no) = no else { return yes };
        for _ in 0..25 {
            let mid = 0.5 * (yes + no);
            if stands(mid) { yes = mid } else { no = mid }
        }
        yes
    };
    let across = |p: Range| {
        (0..16)
            .map(|k| {
                let (sin, cos) = (std::f64::consts::PI * f64::from(k) / 16.0).sin_cos();
                (reach(p, (cos, sin)) + reach(p, (-cos, -sin)), (cos, sin))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    // The middle one of all: a corner of two walls is thicker than the walls.
    let step = solid.len().div_ceil(2000).max(1);
    let mut all: Vec<(Range, (f64, Range))> = solid.iter().step_by(step).filter_map(|&p| Some((p, across(p)?))).collect();
    all.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    // A place with more than the limit to all sides: the round can have fallen between the
    // places. A fine look round the thickest ones finds it. Where two thin walls meet,
    // a place is that thick and no round fits.
    let (fine, steps) = FINE;
    let round_near = |(u, v): Range| {
        (-steps..=steps).any(|i| (-steps..=steps).any(|k| disc(u + fine * f64::from(i), v + fine * f64::from(k))))
    };
    if all.iter().rev().take_while(|t| t.1.0 > ENOUGH).take(THICK).any(|t| round_near(t.0)) {
        return Grip::Held;
    }
    let Some(&(at, (thick, dir))) = all.get(all.len() / 2).filter(|t| t.1.0 <= ENOUGH) else { return Grip::Held };
    // Read that way as a length of its own: the line of a round side is none.
    let (from, to) = (c.plan.world(at.0, at.1), c.plan.world(at.0 + dir.0, at.1 + dir.1));
    let Some(plan) = Plan::through(from, to) else { return Grip::Held };
    let turned = Contact { plan: &plan, foot: (around(0.0, 2.4), around(0.0, 0.02)), ..*c };
    match turned.grip(&turned.pieces(0, ENOUGH), |u, d| {
        let (x, y) = plan.world(u, 0.0);
        c.s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(|p| p.0 <= turned.z.0 + TOL + d && turned.z.0 + TOL + d <= p.1))
    }) {
        Grip::Held => Grip::Held,
        _ => Grip::Small(thick),
    }
}
