//! #8908: can the setup probe go down from a raised clearance to its touch? It is
//! raised only when no block that stands is over the touch, or in the way of the shank,
//! the holder and the spindle. Where one is, the clearance stays, and the post refuses the first
//! rapid as it does with no raise.
//!
//! **A block stands, uncut.** One thing alone takes material away: the stock that the
//! user declared for the setup of the probe, or for the setup that this stock comes
//! from, over its own outline ([`declared`]). No cut, no simulated stock, no other stock
//! between and no copy that nobody edited does. That refuses a raise now and then, and
//! the post is then the one of `main`.
//!
//! The blocks are the ones of the law: the stock that the setup takes, what stands round
//! an own stock ([`super::standing_top`]) and the copies of the pattern folders
//! ([`super::blocks_beside`]). A block of a setup with no operation counts too (#9357):
//! the post gives only a note for it. What cannot be read is not clear.
//!
//! **A spindle that the machine does not state** has no size here, and is never read as
//! clear: it can reach each block, so no block that stands may be higher than the place
//! where it begins ([`unstated_from`]).
//!
//! Provenance: our own design over our own stock laws.

use camcraft_motion::cancel;
use flecs_ecs::prelude::World;

use super::GenError;
use super::standing_top::{blocks, corners_of};
use crate::commands::setup_probe::room::TOUCHES;
use crate::fixture_housing::{HousingGap, gap_of, housing_of};
use crate::geometry::{Aabb, Point3, Triangle, transform_point};
use crate::machine::Machine;
use crate::setup_stock::{self, StockSource};
use crate::tools::Tool;

/// The rings and the rays on which a round of the probe is read. A ray is 0.012 of the
/// round from the next one at its side, and the last ring is 0.01 past it: no corner of
/// a block between two rays is in the round by more than a hair.
const RINGS: u32 = 40;
const RAYS: u32 = 256;
const PAST: f64 = 1.01;

/// The way of the probe: straight down from `start` over `touch`, and at most to `low`.
pub(super) struct Way {
    pub touch: Point3,
    pub low: f64,
    pub start: f64,
}

/// Is the way clear? Read as the law is: with no pattern folder first, and then with the copies, where they add a block.
///
/// # Errors
/// [`GenError::Cancelled`]: a read that a cancel cut short is no answer.
pub(super) fn is_clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> Result<bool, GenError> {
    let read = || clear(world, op_name, setup, tool, way).map(|found| found.unwrap_or(false));
    let alone = crate::rest::same_as_alone(world, op_name, setup) && crate::rest::blocks_past_the_first(world, op_name, setup) == Ok(Vec::new());
    let free = crate::rest::as_alone(read)? && (alone || read()?);
    cancel::check_inner()?;
    Ok(free)
}

/// `None`: a block cannot be read.
fn clear(world: &World, op_name: &str, setup: Option<&str>, tool: &Tool, way: &Way) -> Result<Option<bool>, GenError> {
    let Some(into) = crate::setup::effective(world, setup) else { return Ok(None) };
    let found = blocks(world, op_name, &into);
    if found.iter().filter(|b| !b.read).flat_map(|b| b.corners).any(|p| p.z > way.start - crate::verify::POSTED_ROUNDING) {
        return Ok(Some(false));
    }
    let machine = crate::machine::of_setup(world, setup).1;
    let rounds = Rounds::of(tool, housing_of(machine.as_ref()), way.touch);
    let limit = unstated_from(machine.as_ref(), tool, way).unwrap_or(f64::INFINITY);
    let takes = setup_stock::uses_carried_stock(world, setup);
    // An own stock stands at the touch. The touch is on its top, or in it where a cut left less.
    if !takes {
        let Some(own) = facets(world, &into, &into) else { return Ok(None) };
        let (tops, _) = rounds.tops(&own)?;
        if own.iter().flat_map(|f| [f.a, f.b, f.c]).any(|p| p.z > limit) || !rounds.passes(tool, way, |i| tops[i]) {
            return Ok(Some(false));
        }
    }
    let order = crate::setup::names(world);
    let last = declared(world, &into);
    let outline = last.as_deref().and_then(|at| facets(world, at, &into)).map(|mesh| rounds.tops(&mesh)).transpose()?;
    let taken = |rank: usize| outline.as_ref().filter(|_| rank < crate::setup::rank(&order, last.as_deref())).map(|(tops, _)| tops);
    let mut standing: Vec<_> = found.iter().map(|b| (b.corners, taken(b.rank))).collect();
    if takes && found.iter().all(|b| b.clipped) {
        let Some(stock) = setup_stock::effective_stock_aabb(world, setup) else { return Ok(None) };
        standing.push((corners_of(&stock), None));
    }
    let Ok(carried) = super::carried_stock::judged(world, op_name, setup, tool.diameter * 0.5) else { return Ok(None) };
    let Ok(copies) = super::blocks_beside::by_place(world, op_name, setup, carried.stock.as_ref()) else { return Ok(None) };
    standing.extend(copies.iter().filter_map(|points| box_round(points)).map(|corners| (corners, None)));
    for (corners, taken) in &standing {
        cancel::check_inner()?;
        let top = |i: usize| top_of(corners, rounds.places[i].0, rounds.places[i].1).filter(|_| taken.is_none_or(|tops| tops[i].is_none()));
        if corners.iter().any(|p| p.z > limit) || rounds.reach(corners) && !rounds.passes(tool, way, top) {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

/// The height, at the end of the search, from which the spindle is not stated: the nose
/// with no stated body, and the top of the nose where the machine states only that.
/// `None`: the whole body is stated, or there is no milling spindle.
fn unstated_from(machine: Option<&Machine>, tool: &Tool, way: &Way) -> Option<f64> {
    let nose = part_ends(tool, way)[ROUNDS - 1];
    gap_of(machine).map(|gap| match gap {
        HousingGap::Body => nose,
        HousingGap::Head => nose + housing_of(machine).map_or(0.0, |(_, length)| length),
    })
}

/// The lower end of the ball, the shank, the holder and the spindle at the end of the search.
fn part_ends(tool: &Tool, way: &Way) -> [f64; ROUNDS] {
    let g = tool.geom();
    let shank = way.low + g.flute_len;
    let holder = shank + g.shank_len;
    [way.touch.z + TOUCHES, shank, holder, holder + g.holder_len]
}

/// The setup whose own stock the user declared last, from `into` back over the setups
/// that take their stock and the copies that nobody edited. In its hold no block of a
/// setup before it stands over its outline.
fn declared(world: &World, into: &str) -> Option<String> {
    let own = |at: &str| setup_stock::effective(world, at) != Some(StockSource::FromPrevious) && setup_stock::has_declared_stock(world, Some(at));
    std::iter::successors(Some(into.to_owned()), |at| setup_stock::previous(world, at)).find(|at| own(at))
}

/// The own stock of `at` as it stands in `into`; `None` when it is not upright there, so that its outline proves nothing.
fn facets(world: &World, at: &str, into: &str) -> Option<Vec<Triangle>> {
    let t = crate::setup_relative::transform_between(world, at, into).ok()?;
    let moved = |p: Point3| transform_point(p, t.pos, t.rot);
    if moved(Point3::new(0.0, 0.0, 1.0)).z - moved(Point3::new(0.0, 0.0, 0.0)).z < 1.0 - 1e-9 {
        return None;
    }
    let mesh = crate::model::world_facets(world, &crate::setup::stock_entity(world, Some(at))?)?;
    Some(mesh.iter().map(|f| Triangle::new(moved(f.a), moved(f.b), moved(f.c))).collect())
}

/// The box round these points; `None` for no point.
fn box_round(points: &[Point3]) -> Option<[Point3; 8]> {
    let around = |pick: fn(f64, f64) -> f64| points.iter().copied().reduce(|a, b| Point3::new(pick(a.x, b.x), pick(a.y, b.y), pick(a.z, b.z)));
    Some(corners_of(&Aabb { min: around(f64::min)?, max: around(f64::max)? }))
}

/// The places under the ball, the shank, the holder and the spindle, round by round, all in one list.
struct Rounds {
    at: Point3,
    radius: [f64; ROUNDS],
    places: Vec<(f64, f64)>,
}

impl Rounds {
    /// `spindle`: its radius and length, where the machine states them. With none there is
    /// no round of it, and [`unstated_from`] is its limit.
    fn of(tool: &Tool, spindle: Option<(f64, f64)>, at: Point3) -> Self {
        let g = tool.geom();
        let radius = [g.radius, g.shank_radius, g.holder_radius, spindle.map_or(0.0, |(r, _)| r)];
        Self { at, radius, places: radius.iter().flat_map(|r| in_round(*r)).map(|(x, y)| (at.x + x, at.y + y)).collect() }
    }

    /// The highest top of `mesh` at each place, `None` beside it, and how many tests that
    /// took. The mesh is read one time, and a facet is tested only at the places in the
    /// cells that its box meets.
    ///
    /// # Errors
    /// [`GenError::Cancelled`].
    fn tops(&self, mesh: &[Triangle]) -> Result<(Vec<Option<f64>>, usize), GenError> {
        const CELLS: usize = 64;
        let (mut tops, mut tests, each) = (vec![None; self.places.len()], 0, self.places.len() / ROUNDS);
        for (k, wide) in self.radius.iter().map(|r| r * PAST).enumerate().filter(|(_, wide)| *wide > 0.0) {
            // A cell of the square round the round; what is past it is in the last one.
            let cell = |v: f64, mid: f64| (((v - mid + wide) / (2.0 * wide) * CELLS as f64) as usize).min(CELLS - 1);
            let mut cells = vec![Vec::new(); CELLS * CELLS];
            for (i, (x, y)) in self.places.iter().enumerate().skip(k * each).take(each) {
                cells[cell(*y, self.at.y) * CELLS + cell(*x, self.at.x)].push(i);
            }
            for (n, t) in mesh.iter().enumerate() {
                cancel::check_every(n, 1023)?;
                let (x, y) = (ends([t.a.x, t.b.x, t.c.x]), ends([t.a.y, t.b.y, t.c.y]));
                if !self.meets(x, y, wide) {
                    continue;
                }
                for row in cell(y.0, self.at.y)..=cell(y.1, self.at.y) {
                    for &i in cells[row * CELLS + cell(x.0, self.at.x)..=row * CELLS + cell(x.1, self.at.x)].iter().flatten() {
                        tests += 1;
                        let here = top_of_facet(*t, self.places[i].0, self.places[i].1);
                        tops[i] = tops[i].into_iter().chain(here).reduce(f64::max);
                    }
                }
            }
        }
        Ok((tops, tests))
    }

    /// Whether these spans in X and Y meet the square round a round of `wide`.
    fn meets(&self, x: (f64, f64), y: (f64, f64), wide: f64) -> bool {
        x.0 <= self.at.x + wide && x.1 >= self.at.x - wide && y.0 <= self.at.y + wide && y.1 >= self.at.y - wide
    }

    /// Whether the box round these corners meets the largest round.
    fn reach(&self, corners: &[Point3; 8]) -> bool {
        self.meets(ends(corners.map(|p| p.x)), ends(corners.map(|p| p.y)), self.radius.into_iter().fold(0.0, f64::max) * PAST)
    }

    /// The probe over one body, whose top at place `i` is `top(i)`. Nothing under the ball
    /// is over the touch: on a slanted face the ball meets its high side first.
    fn passes(&self, tool: &Tool, way: &Way, top: impl Fn(usize) -> Option<f64>) -> bool {
        let (ends, each) = (part_ends(tool, way), self.places.len() / ROUNDS);
        let highest = |k: usize| (k * each..(k + 1) * each).filter_map(&top).fold(f64::NEG_INFINITY, f64::max);
        (0..ROUNDS).all(|k| (k > 0 && self.radius[k] <= 0.0) || highest(k) <= ends[k])
    }
}

/// The ball, the shank, the holder and the spindle.
const ROUNDS: usize = 4;

/// The two ends of some numbers, out by more than the rounding of a facet's edge.
fn ends<const N: usize>(of: [f64; N]) -> (f64, f64) {
    const EDGE: f64 = 1e-6;
    (of.into_iter().fold(f64::INFINITY, f64::min) - EDGE, of.into_iter().fold(f64::NEG_INFINITY, f64::max) + EDGE)
}

/// The places in a round of radius `r` where a block is read, from its middle.
fn in_round(r: f64) -> impl Iterator<Item = (f64, f64)> {
    let ring = move |i: u32| {
        let r = if i == RINGS { r * PAST } else { r * f64::from(i) / f64::from(RINGS) };
        (0..RAYS).map(move |k| (std::f64::consts::TAU * f64::from(k) / f64::from(RAYS)).sin_cos()).map(move |(s, c)| (r * c, r * s))
    };
    std::iter::once((0.0, 0.0)).chain((1..=RINGS).flat_map(ring))
}

/// The top of a facet at `(x, y)`, from over each stock. `None` beside it, and for one that stands upright.
fn top_of_facet(facet: Triangle, x: f64, y: f64) -> Option<f64> {
    const OVER: f64 = 1e6;
    crate::pick::ray_triangle(facet, Point3::new(x, y, OVER), Point3::new(0.0, 0.0, -1.0)).map(|down| OVER - down)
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
