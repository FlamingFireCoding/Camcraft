//! Issue #9373: the metal of a stock from a model that no grid column shows.
//!
//! A column has the stock at its centre. A rib that stands between two centres is
//! in no column, so the box over the carried body ended under it, by the full
//! height of the rib. A low rapid went through the rib and the job posted.
//!
//! The body keeps an exact record: the closed mesh and each cut. So each facet of
//! the uncut stock that stands out of the box is asked there, in each cell where the
//! facet does not cover the centre (where it does, the column has it, cut or not).
//! What still stands there is in the box; what a cut took away is not. The question
//! is asked at the place of the facet: a wide boss of the same height that a cut
//! took away says nothing about the rib beside it.
//!
//! A turn that is no quarter turn drops the record. Then the body before that turn
//! is asked, in each cell, because the columns after the turn have other centres. The
//! cuts after it count as not made: all metal that they took off, a wide boss too,
//! still counts as stock in a later setup. A body with no record (a mesh that is not
//! closed) keeps the facet. Both are the safe side.
//!
//! Provenance: our own design notes (a cell-centre sample is no proof of air,
//! #6260); the clip of a polygon by a half plane is Sutherland and Hodgman (1974);
//! no vendor material consulted.

use std::cell::RefCell;
use std::hash::Hasher;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::super::super::copies::Seen;
use super::super::super::plate::Plate;
use super::super::{Bounds, Chain, Segment, carried_body};
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarryTurn, Dexel};

/// Two heights are one within this (mm).
const SAME: f64 = 1e-6;
/// How far a corner is asked inside its piece of a facet (part of the way to the
/// middle): on the edge itself a line can miss the stock.
const INSIDE: f64 = 0.02;

/// The bodies that keep the record of the cuts, and the turns from there to the
/// setup that asks.
struct Record {
    common: Arc<Body>,
    /// What each copy of a pattern folder has of the stock, and its plate.
    copies: Vec<(Arc<Body>, Option<Plate>)>,
    to_here: Vec<CarryTurn>,
}

impl Record {
    fn of(world: &World, chain: &Chain, seen: &[Seen], min_r: f64) -> Result<Self, String> {
        let tilt = chain.segments.iter().position(|s| matches!(s.turn, Some(CarryTurn::Tilted(_))));
        let body = |c: &Chain| match tilt {
            None => carried_body(world, c, min_r, false),
            Some(n) => {
                let segments = c.segments.iter().take(n).map(|s| Segment { setup: s.setup.clone(), turn: s.turn, ops: s.ops.clone() }).collect();
                carried_body(world, &Chain { segments }, min_r, true)
            }
        };
        let to_here: Vec<CarryTurn> = tilt.map_or_else(Vec::new, |n| chain.segments.iter().skip(n).filter_map(|s| s.turn).collect());
        // A plate has its edges in the setup that asks: before a tilt no edge is read.
        let copies = seen.iter().map(|(c, p)| Ok((body(c)?, p.clone().filter(|_| tilt.is_none())))).collect::<Result<_, String>>()?;
        Ok(Self { common: body(chain)?, copies, to_here })
    }

    fn here(&self, p: Point3) -> Point3 {
        self.to_here.iter().fold(p, |p, t| t.apply(p))
    }

    /// The stock is cut at `p` of a facet, and no metal that is left on that line is `out`.
    fn cut_at(&self, p: Point3, out: impl Fn(Point3) -> bool) -> bool {
        self.standing(p).is_none_or(|(under, over)| over < p.z - SAME && ![under, over].iter().any(|z| out(self.here(Point3::new(p.x, p.y, *z)))))
    }

    /// The lowest and the highest metal on the line at (`p.x`, `p.y`); `p` itself
    /// where the line cannot be read, and `None` for air.
    fn standing(&self, p: Point3) -> Option<(f64, f64)> {
        let read = |body: &Body| {
            if !body.has_continuous_history() {
                return Some((p.z, p.z));
            }
            let Ok(spans) = body.continuous_spans_at(p.x, p.y) else { return Some((p.z, p.z)) };
            let mut thick = spans.into_iter().filter(|(lo, hi)| hi - lo > SAME);
            let first = thick.next()?;
            Some((first.0, thick.next_back().unwrap_or(first).1))
        };
        let (lo, hi) = read(&self.common)?;
        if self.copies.is_empty() {
            return Some((lo, hi));
        }
        let on = |plate: &Option<Plate>| {
            // Its part of the first plate, and the blocks beside it (#9270).
            plate.as_ref().is_none_or(|q| q.parts().iter().any(|&[x0, x1, y0, y1]| p.x > x0 - SAME && p.x < x1 + SAME && p.y > y0 - SAME && p.y < y1 + SAME))
        };
        let tops = self.copies.iter().filter(|(_, plate)| on(plate)).filter_map(|(body, _)| read(body)).map(|s| s.1);
        let hi = hi.min(tops.fold(f64::NEG_INFINITY, f64::max));
        (hi.is_finite()).then_some((lo.min(hi), hi))
    }
}

thread_local! {
    /// The last answers, by all that they read: Generate and the post gate ask for one box again and again.
    static KEPT: RefCell<Vec<(u64, Bounds)>> = const { RefCell::new(Vec::new()) };
}
/// How many answers are kept.
const MOST: usize = 8;

/// All that [`reach`] reads; `None` for a stock that has no key.
fn key(world: &World, chain: &Chain, seen: &[Seen], min_r: f64, bounds: [Bounds; 2]) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    // The whole chain, with the cuts of the consumer's setup: more than is read.
    for (c, plate) in seen.iter().map(|(c, p)| (c, p.as_ref())).chain([(chain, None)]) {
        h.write_u64(super::super::super::carried_cache::key(world, c, min_r, true)?);
        h.write_u8(u8::from(plate.is_some()));
        plate.into_iter().flat_map(Plate::numbers).for_each(|v| h.write_u64(v.to_bits()));
    }
    bounds.iter().flat_map(|b| [b.0, b.1]).flat_map(|p| [p.x, p.y, p.z]).for_each(|v| h.write_u64(v.to_bits()));
    Some(h.finish())
}

/// `body`, out to each piece of `facets` that still stands and that no column shows.
/// `facets`: the uncut stock from a model, in the setup that asks; `block` holds them.
pub(super) fn reach(world: &World, chain: &Chain, seen: &[Seen], min_r: f64, facets: &[[Point3; 3]], body: Bounds, block: Bounds) -> Bounds {
    let out = |(lo, hi): Bounds, p: Point3| p.x < lo.x - SAME || p.y < lo.y - SAME || p.x > hi.x + SAME || p.y > hi.y + SAME || p.z > hi.z + SAME;
    if !facets.iter().flatten().any(|p| out(body, *p)) {
        return body;
    }
    let key = key(world, chain, seen, min_r, [body, block]);
    if let Some(kept) = key.and_then(|k| KEPT.with_borrow(|all| all.iter().find(|(at, _)| *at == k).map(|(_, b)| *b))) {
        return kept;
    }
    let Ok(record) = Record::of(world, chain, seen, min_r) else { return block };
    let back = |p: Point3| record.to_here.iter().rev().fold(p, |p, t| unapply(t, p));
    let grown = |(lo, hi): Bounds, p: Point3| {
        let lo = Point3::new(lo.x.min(p.x.max(block.0.x)), lo.y.min(p.y.max(block.0.y)), lo.z);
        (lo, Point3::new(hi.x.max(p.x.min(block.1.x)), hi.y.max(p.y.min(block.1.y)), hi.z.max(p.z.min(block.1.z))))
    };
    let mut now = body;
    for facet in facets {
        if !facet.iter().any(|p| out(now, *p)) {
            continue;
        }
        for piece in pieces(facet.map(back), &record.common.dex, !record.to_here.is_empty()) {
            // A long read can be cancelled, also in one large facet. It gives the uncut block
            // then, and that is not kept.
            if camcraft_motion::cancel::check_inner().is_err() {
                return block;
            }
            let middle = middle(&piece);
            // The corners only where the middle stands: most pieces of a top that was
            // cut away are air, and a fine mesh has very many of them.
            if !piece.iter().any(|p| out(now, record.here(*p))) || record.cut_at(middle, |p| out(now, p)) {
                continue;
            }
            for corner in &piece {
                if !out(now, record.here(*corner)) {
                    continue;
                }
                let p = mix(*corner, middle, INSIDE);
                let Some((under, over)) = record.standing(p) else { continue };
                now = [over, under].iter().fold(now, |now, z| grown(now, record.here(Point3::new(p.x, p.y, *z))));
                // The facet itself is not cut there: its corner stands too.
                if (over - p.z).abs() < SAME || (under - p.z).abs() < SAME {
                    now = grown(now, record.here(*corner));
                }
            }
        }
    }
    if let Some(k) = key {
        KEPT.with_borrow_mut(|all| {
            all.truncate(MOST - 1);
            all.insert(0, (k, now));
        });
    }
    now
}

/// The point that `turn` takes to `p`.
fn unapply(turn: &CarryTurn, p: Point3) -> Point3 {
    let o = turn.apply(Point3::new(0.0, 0.0, 0.0));
    let axis = |e: Point3| {
        let a = turn.apply(e);
        (a.x - o.x) * (p.x - o.x) + (a.y - o.y) * (p.y - o.y) + (a.z - o.z) * (p.z - o.z)
    };
    Point3::new(axis(Point3::new(1.0, 0.0, 0.0)), axis(Point3::new(0.0, 1.0, 0.0)), axis(Point3::new(0.0, 0.0, 1.0)))
}

fn mix(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

fn middle(piece: &[Point3]) -> Point3 {
    let n = piece.len().max(1) as f64;
    let (x, y, z) = piece.iter().fold((0.0, 0.0, 0.0), |s, p| (s.0 + p.x, s.1 + p.y, s.2 + p.z));
    Point3::new(x / n, y / n, z / n)
}

/// The parts of `facet` in the cells whose centre it does not cover, or in `each` cell. A facet that
/// stands on its edge has none: each of its edges is an edge of a facet that does not.
fn pieces(facet: [Point3; 3], dex: &Dexel, each: bool) -> Vec<Vec<Point3>> {
    let [a, b, c] = facet;
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let long = [(a, b), (b, c), (c, a)].iter().map(|(p, q)| (q.x - p.x).hypot(q.y - p.y)).fold(0.0, f64::max);
    if !area.is_finite() || area.abs() <= SAME * long {
        return Vec::new();
    }
    let covers = |x: f64, y: f64| {
        [(a, b), (b, c), (c, a)].iter().all(|(p, q)| {
            let (dx, dy) = (q.x - p.x, q.y - p.y);
            ((dx * (y - p.y) - dy * (x - p.x)) * area.signum()) > SAME * dx.hypot(dy)
        })
    };
    // The cells from `from` to `to` along an axis with its first cell at `o`.
    let cells = |from: f64, to: f64, o: f64, n: usize| {
        let at = |v: f64| ((v - o) / dex.cell).floor().clamp(0.0, n.saturating_sub(1) as f64) as usize;
        at(from)..=at(to)
    };
    let span = |ps: &[Point3], of: fn(&Point3) -> f64| ps.iter().map(of).fold((f64::INFINITY, f64::NEG_INFINITY), |s, v| (s.0.min(v), s.1.max(v)));
    let mut out = Vec::new();
    let (y0, y1) = span(&facet, |p| p.y);
    for iy in cells(y0, y1, dex.y0, dex.ny) {
        let low = dex.y0 + iy as f64 * dex.cell;
        let row = clip(&clip(&facet, |p| p.y - low), |p| low + dex.cell - p.y);
        if row.is_empty() {
            continue;
        }
        let (x0, x1) = span(&row, |p| p.x);
        for ix in cells(x0, x1, dex.x0, dex.nx) {
            let q = dex.center(ix, iy);
            if !each && covers(q.x, q.y) {
                continue;
            }
            let left = dex.x0 + ix as f64 * dex.cell;
            let piece = clip(&clip(&row, |p| p.x - left), |p| left + dex.cell - p.x);
            if extent(&piece) > SAME * dex.cell {
                out.push(piece);
            }
        }
    }
    out
}

/// The area of a convex polygon in XY.
fn extent(poly: &[Point3]) -> f64 {
    let Some(o) = poly.first() else { return 0.0 };
    poly.windows(2).map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y)).sum::<f64>().abs() / 2.0
}

/// The part of a convex polygon where `inside` is not negative.
fn clip(poly: &[Point3], inside: impl Fn(&Point3) -> f64) -> Vec<Point3> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (a, b) = (inside(p), inside(q));
        if a >= 0.0 {
            out.push(*p);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            out.push(mix(*p, *q, a / (a - b)));
        }
    }
    out
}

#[cfg(test)]
#[path = "unseen_tests.rs"]
mod tests;
