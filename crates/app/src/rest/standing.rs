//! What stands of the stock in a setup with "Its own stock" in the same hold
//! (#8770). The rest reads such a setup as uncut, which is the safe side for a
//! path. A probe that states the work offset needs the real height: the part
//! was not moved, so the cuts of the setups before it are in it.
//!
//! [`cuts_behind_a_clip`] says which cuts count, for the stamp and for the
//! height, and the program sim itself cuts them: there is no second walk here.
//! - A suppressed operation is not in the program, so its cut is not there.
//! - A setup on another machine starts on its own block (#404), as the rest
//!   reads it: no cut crosses a machine change.
//!
//! Provenance: our own design; the walk is the one of the program sim.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{Entry, Segment, all_ahead, carry, passed};
use crate::geo2d::Point2;
use crate::geometry::{Point3, transform_point};
use crate::rest::ahead::digest_of;
use crate::stock_sim::route::{blocks_differ, stands_round_a_model};
use crate::stock_sim::{Columns, Dexel, plan_ops, refuse_unjudged};

/// What the stock of a setup is made of, as the program ahead left it.
struct Behind {
    /// The setups that the stock passes with the cuts of the program in them,
    /// from the block that it is made of, when a cut stands behind a clip, or
    /// when the block there is not the one of the setup that the clip enters
    /// (#8911: the setup of that block can have no operation).
    /// `None` when the rest chain reads the same stock, with its own refusals.
    segments: Option<Vec<Segment>>,
    /// The setups whose block stands round a model that a clip took as what
    /// stands (#8908). It is no part of `segments`, and it is on the machine.
    round: Vec<Option<String>>,
}

/// What [`Behind`] says of the stock that `name` finds in `setup`.
///
/// # Errors
/// A cut that a refused carry takes on its way to the clip.
fn cuts_behind_a_clip(world: &World, name: &str, setup: Option<&str>) -> Result<Behind, String> {
    let in_program = |n: &str| crate::model::find_by_name(world, n).is_some_and(|e| !crate::active_program::is_suppressed(world, &e));
    let consumer = crate::setup::effective(world, setup);
    let ahead = all_ahead(world, name, false).into_iter().filter(|a| a.cut && a.setup != consumer && in_program(&a.name)).collect();
    let mut segments = passed(world, ahead, consumer);
    // While no clip counts, the own block of `start` is what stands.
    let (mut start, mut cut, mut behind_clip, mut refused) = (0, false, false, None);
    let mut round = Vec::new();
    for i in 1..segments.len() {
        let (from, to) = (segments[i - 1].setup.as_deref(), segments[i].setup.as_deref());
        cut |= !segments[i - 1].ops.is_empty();
        let other_machine = || from.zip(to).is_some_and(|(from, to)| carry::one_machine(world, from, to).is_err());
        match carry::entry(world, from, to) {
            Ok(Entry::Clip) if !other_machine() => {
                behind_clip |= cut || blocks_differ(world, segments[start].setup.as_deref(), to);
                if !behind_clip {
                    // The same block, or a model inside it. No cut is before it.
                    if stands_round_a_model(world, segments[start].setup.as_deref(), to) {
                        round.push(segments[start].setup.clone());
                    }
                    start = i;
                }
            }
            Ok(Entry::Carry(turn)) => segments[i].turn = Some(turn),
            Ok(entry) => match taken_along(world, from, to).filter(|_| matches!(entry, Entry::Clip)) {
                // The cuts go with the part to the other machine, by a carry
                // that nothing can judge.
                Some(why) => (behind_clip, refused) = (behind_clip | cut, refused.or(Some(why))),
                None => {
                    (start, cut, behind_clip, refused) = (i, false, false, None);
                    round.clear();
                }
            },
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    match refused {
        Some(why) if behind_clip => Err(why),
        _ => Ok(Behind { segments: behind_clip.then(|| segments.split_off(start)), round }),
    }
}

/// The faces of the uncut own block of `from`, in the frame of `setup`.
fn block_faces(world: &World, from: Option<&str>, setup: Option<&str>) -> Result<Vec<[Point3; 3]>, String> {
    let to = crate::setup::effective(world, setup);
    let turn = match (from, to.as_deref()) {
        (Some(from), Some(to)) => crate::setup_relative::transform_between(world, from, to)?,
        _ => Default::default(),
    };
    let facets = crate::setup::stock_entity(world, from).and_then(|e| crate::model::world_facets(world, &e));
    Ok(facets.into_iter().flatten().map(|t| [t.a, t.b, t.c].map(|p| transform_point(p, turn.pos, turn.rot))).collect())
}

/// The highest point of `faces`; `None` when there is none.
fn top_of(faces: &[[Point3; 3]]) -> Option<f64> {
    faces.iter().flatten().map(|p| p.z).filter(|z| z.is_finite()).reduce(f64::max)
}

/// The highest of the blocks `from`, in the frame of `setup`.
fn highest_block<'a>(world: &World, from: impl Iterator<Item = &'a Option<String>>, setup: Option<&str>) -> Result<Option<f64>, String> {
    let mut highest = None;
    for s in from {
        if let Some(z) = top_of(&block_faces(world, s.as_deref(), setup)?) {
            highest = Some(highest.map_or(z, |h: f64| h.max(z)));
        }
    }
    Ok(highest)
}

/// The refusal of the carry that takes the part to the machine of `to`, when a
/// setup between the two takes what the one before it leaves.
fn taken_along(world: &World, from: Option<&str>, to: Option<&str>) -> Option<String> {
    let names = crate::setup::names(world);
    let at = |name: Option<&str>| names.iter().position(|n| Some(n.as_str()) == name);
    let way = names.get(at(from)?..=at(to)?)?;
    let change = way.windows(2).rfind(|w| carry::one_machine(world, &w[0], &w[1]).is_err())?;
    carry::entry(world, Some(&change[0]), Some(&change[1])).err()
}

#[cfg(test)]
thread_local!(static BEFORE_8911: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// `true` in a test only, which makes the stamp of a file from before #8911.
fn law_before_8911() -> bool {
    #[cfg(test)]
    let before = BEFORE_8911.get();
    #[cfg(not(test))]
    let before = false;
    before
}

/// The digest of the program ahead, when a cut ahead stands in the stock of
/// `setup` behind a clip; `None` when the rest chain reads the same stock.
/// #8908 adds nothing to it: a path from before it keeps its stamp, and the post
/// judges the way that it really goes (`commands::setup_probe::way`).
pub fn clipped_digest(world: &World, name: &str, setup: Option<&str>) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"camcraft-standing-v1");
    let segments = cuts_behind_a_clip(world, name, setup).map(|b| b.segments).unwrap_or_else(|why| {
        h.write(why.as_bytes());
        Some(Vec::new())
    })?;
    // #8911: a height made before it started on the block of the first cut.
    if segments.first().is_some_and(|s| s.ops.is_empty()) && !law_before_8911() {
        h.write(b"from-the-block-of-a-setup-with-no-cut-8911");
    }
    for s in segments {
        h.write(format!("{:?}", s.turn).as_bytes());
        h.write_u64(digest_of(&s.ops));
        h.write(s.setup.as_deref().unwrap_or("").as_bytes());
        if crate::operation::write_setup_stock(world, s.setup.as_deref(), &mut h).is_none() {
            h.write_u8(0xfe);
        }
    }
    Some(h.finish())
}

/// The stock that a setup is entered with, for its setup probe.
pub struct Standing {
    /// The stock of the program sim, where a cut or another block stands behind
    /// a clip; `None` when the rest chain reads the same stock.
    pub grid: Option<Dexel>,
    /// The setups whose blocks the grid is made of.
    blocks: Vec<Option<String>>,
    /// The highest block that stands round a model and is not in the grid
    /// (#8908). It is uncut here, which is the safe side for a clearance.
    pub round_top: Option<f64>,
}

/// The way of the probe at its clearance (#8908): down where the tool is when its
/// block starts, then straight across to its point, `radius` wide to each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub radius: f64,
}

impl Way {
    /// Whether the body of the probe goes over (x, y), or within `slack` of it.
    fn reaches(&self, x: f64, y: f64, slack: f64) -> bool {
        let (dx, dy) = (self.to[0] - self.from[0], self.to[1] - self.from[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 { (((x - self.from[0]) * dx + (y - self.from[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        (x - self.from[0] - t * dx).hypot(y - self.from[1] - t * dy) <= self.radius + slack
    }
}

/// A column that reads its uncut top to this, mm, is not cut.
const UNCUT: f64 = 2e-3;

/// The top of the uncut block `faces` over (x, y); `None` beside the block.
fn uncut_over(faces: &[[Point3; 3]], x: f64, y: f64) -> Option<f64> {
    let over = |[a, b, c]: &[Point3; 3]| {
        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        let u = ((b.y - c.y) * (x - c.x) + (c.x - b.x) * (y - c.y)) / d;
        let v = ((c.y - a.y) * (x - c.x) + (a.x - c.x) * (y - c.y)) / d;
        (d.abs() > 1e-12 && u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9).then(|| u * a.z + v * b.z + (1.0 - u - v) * c.z)
    };
    faces.iter().filter_map(over).reduce(f64::max)
}

/// The ridge of the uncut block `faces`, where the stock of `cols` still has it and
/// `on` says that it counts. A grid reads each column at its middle, so it reads a
/// ridge (an edge or a corner at the top) too low. A cut can have taken the ridge:
/// it stands only where the column beside it with the highest uncut top is not cut.
/// A level top is no ridge: the grid reads it as it is.
fn standing_ridge(faces: &[[Point3; 3]], cols: &Columns, on: &dyn Fn(f64, f64) -> bool) -> Option<f64> {
    let top = top_of(faces)?;
    if faces.iter().any(|f| f.iter().all(|p| top - p.z <= 1e-6)) {
        return None;
    }
    let mut ends: Vec<Point3> = Vec::new();
    for p in faces.iter().flatten().filter(|p| top - p.z <= 1e-6) {
        if !ends.iter().any(|e| (e.x - p.x).hypot(e.y - p.y) < 1e-6) {
            ends.push(*p);
        }
    }
    // Along an edge at the top, each cell of it.
    let mut at: Vec<(f64, f64)> = ends.iter().map(|p| (p.x, p.y)).collect();
    if let [a, b] = ends[..] {
        let n = ((a.x - b.x).hypot(a.y - b.y) / cols.cell()).ceil().min(4096.0);
        at.extend((1..n as usize).map(|i| i as f64 / n).map(|t| (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))));
    }
    let stands = |(x, y): (f64, f64)| {
        let Some((ix, iy)) = cols.col(Point2::new(x, y)) else { return false };
        let beside = (ix.saturating_sub(1)..=(ix + 1).min(cols.nx() - 1)).flat_map(|i| (iy.saturating_sub(1)..=(iy + 1).min(cols.ny() - 1)).map(move |j| (i, j)));
        let uncut = beside.filter_map(|(i, j)| uncut_over(faces, cols.center(i, j).x, cols.center(i, j).y).map(|z| (z, i, j)));
        uncut.reduce(|a, b| if b.0 > a.0 { b } else { a }).is_some_and(|(z, i, j)| cols.top_at(i, j) >= z - UNCUT)
    };
    at.into_iter().any(|p| on(p.0, p.1) && stands(p)).then_some(top)
}

impl Standing {
    /// The highest stock under `way`, or in all the setup with no way: `grid`, which
    /// is this one or the one of the stock from `origin`, with each ridge that it
    /// reads too low. With no way, also the block round a model: it is in no
    /// simulation, so it is not proved to stand, and it is no reason to hold a post.
    ///
    /// # Errors
    /// A turn between two setups that can not be read.
    pub fn highest(&self, world: &World, setup: Option<&str>, grid: Option<(&Dexel, Option<&str>)>, way: Option<&Way>) -> Result<Option<f64>, String> {
        let round = self.round_top.filter(|_| way.is_none());
        let Some((grid, origin)) = grid else { return Ok(round) };
        let cols = Columns::of_grid(grid);
        // A column stands on all of its square: half a diagonal round its middle.
        let on = |x: f64, y: f64| way.is_none_or(|w| w.reaches(x, y, cols.cell() * std::f64::consts::FRAC_1_SQRT_2));
        let all = (0..cols.ny()).flat_map(|iy| (0..cols.nx()).map(move |ix| (ix, iy)));
        let tops = all.filter(|&(ix, iy)| on(cols.center(ix, iy).x, cols.center(ix, iy).y)).map(|(ix, iy)| cols.top_at(ix, iy));
        let mut top = tops.filter(|z| z.is_finite()).reduce(f64::max);
        let origin = [origin.map(str::to_owned)];
        let blocks = if self.grid.is_some() { &self.blocks[..] } else { &origin[..] };
        for from in blocks {
            let ridge = standing_ridge(&block_faces(world, from.as_deref(), setup)?, &cols, &on);
            top = ridge.map_or(top, |r| Some(top.map_or(r, |t| t.max(r))));
        }
        Ok(round.map_or(top, |r| Some(top.map_or(r, |t| t.max(r)))))
    }
}

/// The highest of the uncut blocks that the stock of the program sim is made of,
/// with no simulation: that stock is nowhere over it. `None` when the rest chain
/// reads the same stock.
///
/// # Errors
/// A cut that a refused carry takes, or a turn that can not be read.
pub fn uncut_top(world: &World, name: &str, setup: Option<&str>) -> Result<Option<f64>, String> {
    let Some(segments) = cuts_behind_a_clip(world, name, setup)?.segments else { return Ok(None) };
    highest_block(world, segments.iter().map(|s| &s.setup), setup)
}

/// What stands in `setup` before `name`. The walk starts on the block of the
/// first segment, also when that setup cuts nothing.
///
/// # Errors
/// Each refusal of the program sim.
pub fn standing_stock(world: &World, name: &str, setup: Option<&str>) -> Result<Standing, String> {
    let Behind { segments, round } = cuts_behind_a_clip(world, name, setup)?;
    let round_top = highest_block(world, round.iter(), setup)?;
    // A segment that the stock is carried into has no block of its own on the machine.
    let blocks = segments.iter().flatten().filter(|s| s.turn.is_none()).map(|s| s.setup.clone()).collect();
    let grid = segments.map(|segments| simulated(world, segments)).transpose()?;
    Ok(Standing { grid, blocks, round_top })
}

/// The stock that the program sim enters the last of `segments` with.
fn simulated(world: &World, segments: Vec<Segment>) -> Result<Dexel, String> {
    let into = segments.last().and_then(|s| s.setup.clone()).ok_or("no setup")?;
    let ops: Vec<_> = segments.iter().flat_map(|s| &s.ops).filter_map(|a| crate::model::find_by_name(world, &a.name).map(|e| (a.name.clone(), e))).collect();
    let planned = plan_ops(world, &ops)?;
    if planned.is_empty() && !ops.is_empty() {
        return Err("the simulation cuts no operation before this setup".into());
    }
    refuse_unjudged(&planned)?;
    let first = planned.first().map(|p| crate::setup::effective(world, p.setup.as_deref()));
    let end = first.and_then(|first| segments.iter().position(|s| s.setup == first)).map_or(segments.len(), |i| i + 1);
    let lead = segments.into_iter().take(end).map(|s| s.setup).collect();
    carry::walk(world, &planned, lead, Some(&into), false)?.held.into_tops()
}

#[cfg(test)]
#[path = "standing_tests.rs"]
mod tests;
