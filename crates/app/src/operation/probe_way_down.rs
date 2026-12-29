//! #8908: can the setup probe go down from a raised clearance to its touch? It is
//! raised only when no block that the law of the first rapid reads stands over the
//! touch, or in the way of the shank and the holder. Where one does, the clearance
//! stays, and the post refuses the first rapid as it does with no raise.
//!
//! The blocks are the ones of the law: the own stock of the setup, or the one that it
//! takes ([`super::carried_stock`]), what stands round an own stock ([`super::standing_top`])
//! and the copies of the pattern folders ([`super::blocks_beside`]), each with its
//! outline. A block of a setup with no operation counts too (#9357): the post gives
//! only a note for it, so a raise must not end in it. What cannot be read is not clear.
//!
//! Provenance: our own design over our own stock laws.

use flecs_ecs::prelude::World;

use super::standing_top::{Block, blocks, corners_of};
use crate::commands::setup_probe::room::TOUCHES;
use crate::geo2d::Point2;
use crate::geometry::{Aabb, Point3, Triangle, transform_point};
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::{Columns, Dexel, TiltRead};
use crate::tools::Tool;

/// The rings and the rays on which a round of the probe is read. A ray is 0.012 of the
/// round from the next one at its side, and the last ring is 0.01 past it: no corner of
/// a block between two rays is in the round by more than a hair.
const RINGS: u32 = 16;
const RAYS: u32 = 256;

/// The way of the probe: straight down from `start` over `touch`, and at most to `low`.
pub(super) struct Way {
    pub touch: Point3,
    pub low: f64,
    pub start: f64,
}

/// A block that stands. It is not over an outline of `cut`, where a later own stock
/// took it away.
struct Solid<'a> {
    corners: [Point3; 8],
    cut: &'a [Vec<Triangle>],
}

impl Solid<'_> {
    fn height(&self, x: f64, y: f64) -> Option<f64> {
        let top = top_of(&self.corners, x, y)?;
        let over = |mesh: &Vec<Triangle>| top_of_mesh(mesh, x, y).is_some();
        (!self.cut.iter().any(over)).then_some(top)
    }
}

/// Is the way clear? Read as the law is: with no pattern folder first, and then with the copies, where they add a block.
pub(super) fn is_clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> bool {
    let read = || clear(world, op_name, setup, tool, way).unwrap_or(false);
    let alone = crate::rest::same_as_alone(world, op_name, setup) && crate::rest::blocks_past_the_first(world, op_name, setup) == Ok(Vec::new());
    crate::rest::as_alone(read) && (alone || read())
}

/// `None`: a block cannot be read.
fn clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> Option<bool> {
    let into = crate::setup::effective(world, setup)?;
    let found = blocks(world, op_name, &into);
    if found.iter().filter(|b| !b.read).flat_map(|b| b.corners).any(|p| p.z > way.start - crate::verify::POSTED_ROUNDING) {
        return Some(false);
    }
    let (grid, first) = simulated(world, op_name, setup);
    let cuts: Vec<_> = found.iter().map(|b| outlines_after(world, b, &into)).collect();
    let mut solids: Vec<Solid> = found.iter().zip(&cuts).filter(|(b, _)| b.clipped && b.rank < first).map(|(b, cut)| Solid { corners: b.corners, cut }).collect();
    let carried = super::carried_stock::judged(world, op_name, setup, tool.diameter * 0.5).ok()?;
    if setup_stock::uses_carried_stock(world, setup) {
        // The law reads its uncut block too, also where a cut or a clip made it lower: the touch is then under that block.
        let mut taken: Vec<_> = found.iter().filter(|b| !b.clipped).map(|b| b.corners).collect();
        if taken.is_empty() {
            taken.push(corners_of(&setup_stock::effective_stock_aabb(world, setup)?));
        }
        solids.extend(taken.into_iter().map(|corners| Solid { corners, cut: &[] }));
    }
    // An own stock stands at the touch, so no second block does. The touch is on its top, or in it where the simulation has less.
    let own = if setup_stock::uses_carried_stock(world, setup) { Vec::new() } else { outline_of(world, &into, &into).into_iter().collect() };
    for points in super::blocks_beside::each(world, op_name, setup, carried.stock.as_ref()).ok()? {
        let around = |pick: fn(f64, f64) -> f64| points.iter().copied().reduce(|a, b| Point3::new(pick(a.x, b.x), pick(a.y, b.y), pick(a.z, b.z)));
        solids.push(Solid { corners: corners_of(&Aabb { min: around(f64::min)?, max: around(f64::max)? }), cut: &own });
    }
    let at = way.touch;
    let free = solids.iter().all(|s| passes(tool, way, &|r| in_round(r).filter_map(|(x, y)| s.height(at.x + x, at.y + y)).fold(NONE, span)));
    let on_own = |x, y| own.iter().filter_map(|mesh| top_of_mesh(mesh, x, y)).reduce(f64::max);
    let free = free && passes(tool, way, &|r| in_round(r).filter_map(|(x, y)| on_own(at.x + x, at.y + y)).fold(NONE, span));
    Some(free && grid.is_none_or(|g| passes(tool, way, &|r| of_columns(&g, at, r))))
}

/// The lowest and the highest top of a body under a round; no top at all.
type Span = (f64, f64);
const NONE: Span = (f64::INFINITY, f64::NEG_INFINITY);

fn span((lo, hi): Span, z: f64) -> Span {
    (lo.min(z), hi.max(z))
}

/// The places in a round of radius `r` where a block is read, from its middle.
fn in_round(r: f64) -> impl Iterator<Item = (f64, f64)> {
    let ring = move |i: u32| {
        let r = if i == RINGS { r * 1.01 } else { r * f64::from(i) / f64::from(RINGS) };
        (0..RAYS).map(move |k| (std::f64::consts::TAU * f64::from(k) / f64::from(RAYS)).sin_cos()).map(move |(s, c)| (r * c, r * s))
    };
    std::iter::once((0.0, 0.0)).chain((1..=RINGS).flat_map(ring))
}

/// The simulated stock under a round at `at`: the column of its middle, and each one whose middle is in it.
fn of_columns(grid: &Dexel, at: Point3, r: f64) -> Span {
    let cols = Columns::of_grid(grid);
    let near = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy))).filter(|(ix, iy)| {
        let c = cols.center(*ix, *iy);
        (c.x - at.x).hypot(c.y - at.y) <= r
    });
    let tops = near.chain(cols.col(Point2::new(at.x, at.y))).map(|(ix, iy)| cols.top_at(ix, iy));
    tops.filter(|z| z.is_finite()).fold(NONE, span)
}

/// The probe over one body, whose tops under a round are `under`. The ball touches a
/// face on purpose, also a slanted one: a body is over the touch when all of it under
/// the ball is, or when a wall in it is higher than the middle of the ball.
fn passes(tool: &Tool, way: &Way, under: &dyn Fn(f64) -> Span) -> bool {
    let (g, touch) = (tool.geom(), way.touch.z);
    let (lowest, highest) = under(g.radius);
    if highest.is_finite() && (lowest > touch + TOUCHES || highest > touch + g.radius) {
        return false;
    }
    let shank = (g.shank_radius, g.flute_len);
    let holder = (g.holder_radius, g.flute_len + g.shank_len);
    [shank, holder].into_iter().filter(|(r, _)| *r > 0.0).all(|(r, up)| under(r).1 <= way.low + up)
}

/// The simulated stock that stands, and the rank before which a clipped block is not in it, as [`super::standing_top::corners`] reads them.
fn simulated(world: &World, op_name: &str, setup: Option<&str>) -> (Option<Dexel>, usize) {
    if crate::rest::clipped_digest(world, op_name, setup).is_none() {
        return (None, usize::MAX);
    }
    match crate::rest::standing_stock(world, op_name, setup, f64::INFINITY, TiltRead::Covering) {
        Ok(Some(grid)) => (Some(grid), super::standing_top::first_walked(world, op_name, setup)),
        _ => (None, usize::MAX),
    }
}

/// The own stocks of the setups after `block`, up to `into`, as they stand there. Each took the material over its outline away. One
/// that is not upright in `into` proves no outline.
fn outlines_after(world: &World, block: &Block, into: &str) -> Vec<Vec<Triangle>> {
    let names = crate::setup::names(world);
    let last = crate::setup::rank(&names, Some(into));
    let own = |at: &&String| setup_stock::previous(world, at).is_some_and(|before| setup_stock::between(world, &before, at) == StockSource::Own);
    names.iter().take(last.saturating_add(1)).skip(block.rank.saturating_add(1)).filter(own).filter_map(|at| outline_of(world, at, into)).collect()
}

/// The own stock of `at` as it stands in `into`; `None` when it is not upright there.
fn outline_of(world: &World, at: &str, into: &str) -> Option<Vec<Triangle>> {
    let t = crate::setup_relative::transform_between(world, at, into).ok()?;
    let turned = |p: Point3| transform_point(p, t.pos, t.rot);
    if turned(Point3::new(0.0, 0.0, 1.0)).z - turned(Point3::new(0.0, 0.0, 0.0)).z < 1.0 - 1e-9 {
        return None;
    }
    let facets = crate::model::world_facets(world, &crate::setup::stock_entity(world, Some(at))?)?;
    Some(facets.iter().map(|f| Triangle::new(turned(f.a), turned(f.b), turned(f.c))).collect())
}

/// The top of a stock's own surface at `(x, y)`. `None` beside it.
fn top_of_mesh(mesh: &[Triangle], x: f64, y: f64) -> Option<f64> {
    crate::pick::soup_hit(mesh, [x, y, 1e6], [0.0, 0.0, -1.0]).map(|(_, at)| at[2])
}

/// The top at `(x, y)` of the block with these corners, in the order of [`corners_of`], turned or not. `None` beside it.
fn top_of(c: &[Point3; 8], x: f64, y: f64) -> Option<f64> {
    const SIDES: [[usize; 4]; 6] = [[0, 1, 2, 7], [4, 5, 6, 3], [0, 1, 4, 7], [2, 3, 6, 5], [0, 2, 4, 7], [1, 3, 5, 6]];
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for [a, b, d, inside] in SIDES.map(|s| s.map(|i| c[i])) {
        let (u, v, w) = (b - a, d - a, inside - a);
        let mut n = Point3::new(u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x);
        let long = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        if long <= 0.0 {
            return None;
        }
        let out = if n.x * w.x + n.y * w.y + n.z * w.z > 0.0 { -long } else { long };
        n = Point3::new(n.x / out, n.y / out, n.z / out);
        let past = n.x * (x - a.x) + n.y * (y - a.y);
        if n.z.abs() < 1e-9 {
            if past > 1e-9 {
                return None;
            }
        } else if n.z > 0.0 {
            high = high.min(a.z - past / n.z);
        } else {
            low = low.max(a.z - past / n.z);
        }
    }
    (high >= low && high.is_finite()).then_some(high)
}

#[cfg(test)]
#[path = "probe_way_down_tests.rs"]
mod tests;
