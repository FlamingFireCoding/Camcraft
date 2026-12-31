//! #10179: the spindle nose against the stock while the tool cuts. The laws of the path read the tool, the shank and the holder
//! against the stock, and none read the nose that stands on the top of them. A short tool in a deep channel took the nose into the
//! two walls, and the job posted.
//!
//! The read is live and never kept with the path, as the way up of a leaning tool ([`super::tilted_retract`]). It takes the nose
//! that this law takes (the machine's stated body on the top of the assembly), and the stock that stands after the cuts ahead in
//! the program that posts ([`crate::rest::posted_plan`]).
//!
//! What it does not read it names ([`not_judged`]), and only for an operation whose assembly goes under the top of its stock: a
//! tool over the stock needs no read.
//!
//! Provenance: our own reading of the shop rule that the spindle stays clear of standing stock (machine-tool handbooks); no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use super::Operation;
use super::material::GOUGE_TOL;
use super::tilted_retract::{cutter_of, finished_part, moved};
use crate::cl::Toolpath;
use crate::geometry::{Aabb, Point3, Triangle};
use crate::machine::{Kind, Machine};
use crate::model;
use crate::stock_sim::{Dexel, TiltRead, auto_cell};
use crate::verify::{Nose, NoseHit, NoseRead, OwnCut, Warning};

/// The start of the coverage line.
pub const NOT_JUDGED: &str = "spindle nose not checked against the stock while the tool cuts";

/// How often the cell is halved where the nose is near the stock.
const HALVINGS: i32 = 3;
/// The halvings after which a clear answer needs no other proof.
const CONFIRM: i32 = 2;
/// A cell this fine is not halved again, mm.
const FINE: f64 = 0.1;

/// The triangles of a box.
const BOX: usize = 12;

const NO_NUMBER: &str = "a position or a size is not a number";
const NO_CARRY: &str = "the stock from the setup before cannot be read";

/// What the law says for one operation.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found {
    Clear,
    Hold(NoseHit, bool),
    Unread(String),
}

/// The finding that holds the post of `op`.
pub(super) fn judge(world: &World, op_name: &str, op: &Operation, path: &Toolpath) -> Option<Warning> {
    match found(world, op_name, op, path) {
        // Rough triangles ask for a gap over the stock, and a tool that is only longer by the depth does not make it.
        Found::Hold(NoseHit { at, deep }, near) => {
            let gap = super::material::judged_excess(world, op.setup.as_deref(), &op.src) - GOUGE_TOL;
            Some(Warning::NoseInStock { at, short_mm: deep + gap.max(0.0), near })
        }
        Found::Clear | Found::Unread(_) => None,
    }
}

/// The coverage line: each operation of the program whose nose goes under the top of the stock with no answer, by its reason.
#[must_use]
pub fn not_judged(world: &World) -> Option<String> {
    let mut by_reason: Vec<(String, Vec<String>)> = Vec::new();
    for (name, e) in crate::posting::program_ops(world).ok()? {
        let (Some(op), Some(cache)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else { continue };
        let Found::Unread(why) = found(world, &name, &op, &cache.path) else { continue };
        match by_reason.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(name),
            None => by_reason.push((why, vec![name])),
        }
    }
    let clauses: Vec<String> = by_reason.iter().map(|(why, names)| format!("{why} ({})", names.join(", "))).collect();
    (!clauses.is_empty()).then(|| format!("{NOT_JUDGED}: {}", clauses.join("; ")))
}

fn found(world: &World, op_name: &str, op: &Operation, path: &Toolpath) -> Found {
    use crate::tools::ToolKind as T;
    let setup = op.setup.as_deref();
    let kind = crate::part_in_spindle::work_kind(world, setup);
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
    // A turning tool stands in no spindle. A lost tool is refused by its own name.
    if path.moves.is_empty() || !matches!(kind, Kind::Mill | Kind::MillTurn) || tool.is_none_or(|t| matches!(t.kind, T::Turning | T::Groove | T::Thread | T::Form)) {
        return Found::Clear;
    }
    let machine = crate::machine::of_setup(world, setup).1;
    let housing = crate::fixture_struck::housing_of(machine.as_ref());
    let cutter = match cutter_of(world, op) {
        Ok(cutter) => cutter,
        Err(_) => return Found::Unread("the tool cannot be read".into()),
    };
    let allow = GOUGE_TOL - super::material::judged_excess(world, setup, &op.src);
    let nose = Nose::on(&cutter, housing.map_or(0.0, |h| h.0), allow);
    let own = match own_stock(world, op_name, op, cutter.radius) {
        Ok(Some(own)) => own,
        Ok(None) => return Found::Clear,
        Err(why) => return Found::Unread(why),
    };
    let standing = super::standing_top::corners(world, op_name, setup);
    let Some(all) = crate::setup_align::bounds(own.iter().flat_map(|t| [t.a, t.b, t.c]).chain(standing.iter().copied())) else { return Found::Clear };
    if !path.all_finite() {
        return Found::Unread(NO_NUMBER.into());
    }
    if path.moves.iter().any(|m| m.axis.is_some_and(|a| !crate::cl::is_vertical(&a))) {
        let len = housing.map_or(0.0, |h| h.1);
        // What stands over the stated nose, or over the tool where none is stated, has no width that is known.
        let unstated = housing.is_none() || machine.as_ref().is_some_and(|m| m.spindle_nose_only);
        let near = nose.leans_into(path, len, &all) || (unstated && Nose { foot: nose.foot + len, ..nose }.any_width_leans_into(path, &all));
        return if near { Found::Unread("the tool leans or the part turns".into()) } else { Found::Clear };
    }
    if !nose.goes_under(path, all.max.z) {
        return Found::Clear;
    }
    let Some((_, len)) = housing else { return Found::Unread(no_nose(machine.as_ref())) };
    if kind == Kind::MillTurn {
        return Found::Unread("the machine is a mill-turn".into());
    }
    let own_cut = match own_cut(world, op_name, path) {
        Ok(own_cut) => own_cut,
        Err(why) => return Found::Unread(why),
    };
    let job = Job { world, op_name, setup, path, nose, own_cut, own: &own, radius: cutter.radius };
    match crate::rest::as_alone(|| job.first_place(&standing)) {
        Found::Clear => {}
        other => return other,
    }
    if !job.copies_clear() {
        return Found::Unread("a copy in a pattern folder or the block of a different folder is near".into());
    }
    // #7251: the nose is read, and the wider head over it is not stated.
    let head = Nose { foot: nose.foot + len, ..nose };
    if machine.is_some_and(|m| m.spindle_nose_only) && head.goes_under(path, all.max.z) {
        return Found::Unread("the machine states the spindle nose only, and the head above it goes under the top of the stock".into());
    }
    Found::Clear
}

fn no_nose(machine: Option<&Machine>) -> String {
    match machine {
        Some(m) if m.model.is_empty() => "the machine states no spindle body diameter and length".into(),
        Some(m) => format!("machine '{}' states no spindle body diameter and length", m.model),
        None => "no machine is mounted".into(),
    }
}

/// The uncut stock that the operation starts on; the part where the setup has no stock. `Err`: the setup takes the stock of the one
/// before it, and that stock cannot be read.
fn own_stock(world: &World, op_name: &str, op: &Operation, radius: f64) -> Result<Option<Vec<Triangle>>, String> {
    let setup = op.setup.as_deref();
    let judged = super::carried_stock::judged(world, op_name, setup, radius);
    let lost = judged.is_err();
    let carried = judged.ok().and_then(|j| j.stock).map(|s| s.0);
    let own = carried.or_else(|| crate::setup_stock::effective_stock_facets(world, setup));
    if own.is_none() && lost {
        return Err(NO_CARRY.into());
    }
    let own = own.map(|mesh| super::round_top::declared(world, setup, Some(&mesh), &op.src, &[]).map_or(mesh, |bar| bar.solid()));
    Ok(own.or_else(|| finished_part(world, op).ok()).filter(|f| !f.is_empty()))
}

/// What the tool surely takes away: the flat face of a drill stands over its point, and the face of a piloted counterbore over its
/// pilot. `None`: a tool that opens no column from the top.
fn own_cut(world: &World, op_name: &str, path: &Toolpath) -> Result<Option<OwnCut>, String> {
    let entity = model::find_by_name(world, op_name).ok_or("the operation is gone")?;
    let planned = crate::stock_sim::plan_ops(world, &[(op_name.to_owned(), entity)])?;
    let Some((face, first)) = planned.first().and_then(|p| p.moves.first().map(|m| (p, m))) else { return Ok(None) };
    let over = path.moves.first().map_or(0.0, |m| first.to.z - m.to.z).max(0.0);
    let cut = OwnCut { radius: face.radius, ball: face.ball, cone: face.cone, corner: face.corner, lift: over };
    Ok(Some(match face.cone {
        Some(cot) if face.drill => OwnCut { cone: None, corner: None, ball: false, lift: over + face.radius * cot, ..cut },
        _ => cut,
    }))
}

struct Job<'a> {
    world: &'a World,
    op_name: &'a str,
    setup: Option<&'a str>,
    path: &'a Toolpath,
    nose: Nose,
    own_cut: Option<OwnCut>,
    own: &'a [Triangle],
    radius: f64,
}

impl Job<'_> {
    /// The operation where it is, as if it were in no pattern folder.
    fn first_place(&self, standing: &[Point3]) -> Found {
        let own = self.own_block();
        if standing.is_empty() {
            return own;
        }
        // #9164: a setup in the hold of the one before it stands in the stock of that one.
        match self.read(true, |_| false, |r| self.standing(r)) {
            Ok(Some(NoseRead::Clear)) if own == Found::Clear => own,
            // The setup says that its block is uncut, and the program cut it before.
            Ok(Some(NoseRead::Clear)) => Found::Unread("an earlier setup in the same hold cut the stock".into()),
            Ok(Some(read)) => said(read),
            Ok(None) | Err(_) => match (own, self.over_box(standing)) {
                (Found::Clear, true) => Found::Clear,
                (Found::Clear, false) => Found::Unread("the stock of an earlier setup in the same hold cannot be read".into()),
                (own, _) => own,
            },
        }
    }

    /// The block of the setup: uncut, then after the cuts ahead.
    fn own_block(&self) -> Found {
        let raw = match self.uncut() {
            Ok(Some(NoseRead::Clear)) => return Found::Clear,
            Ok(Some(read)) => read,
            Ok(None) => return Found::Clear,
            Err(why) => return Found::Unread(why),
        };
        let judged = super::carried_stock::judged(self.world, self.op_name, self.setup, self.radius);
        if judged.map_or(true, |j| j.distrust_prior) {
            return Found::Unread(NO_CARRY.into());
        }
        let turned = crate::rest::crosses_setup(self.world, self.op_name, self.setup);
        match self.read(turned, |r| self.surely_clear(r), |r| self.ahead(r)) {
            Ok(None) => said(raw),
            Ok(Some(read)) => said(read),
            // Less is cut than the program cuts, and the nose is clear; or more is cut, and it is not.
            Err(why) => match (self.read(false, |_| true, |r| self.upright_ahead(r)), self.read(turned, |_| true, |r| self.ahead_with_suppressed(r))) {
                (Ok(Some(NoseRead::Clear)), _) => Found::Clear,
                (_, Ok(Some(NoseRead::Meets(hit)))) => said(NoseRead::Meets(hit)),
                _ => Found::Unread(format!("the stock after the cuts ahead cannot be read: {why}")),
            },
        }
    }

    fn ahead(&self, r: f64) -> Result<Option<Dexel>, String> {
        crate::rest::posted_plan(self.world, self.op_name, self.setup, r)?.map(|plan| plan.simulate()).transpose()
    }

    /// [`Self::ahead`] with the cuts of the suppressed operations too.
    fn ahead_with_suppressed(&self, r: f64) -> Result<Option<Dexel>, String> {
        crate::rest::prior_plan(self.world, self.op_name, self.setup, r)?.map(|plan| plan.simulate()).transpose()
    }

    fn upright_ahead(&self, r: f64) -> Result<Option<Dexel>, String> {
        crate::rest::posted_plan(self.world, self.op_name, self.setup, r)?.map(|plan| plan.simulate_upright_sure()).transpose()
    }

    /// The stock of the setups before in the same hold, less the cuts ahead in this one.
    fn standing(&self, r: f64) -> Result<Option<Dexel>, String> {
        let Some(grid) = crate::rest::standing_stock(self.world, self.op_name, self.setup, r, TiltRead::Covering)? else { return Ok(None) };
        crate::rest::SharedCuts::of(self.world, self.op_name, self.setup)?.cut(grid).map(Some)
    }

    /// Is the nose clear of the box round `points`?
    fn over_box(&self, points: &[Point3]) -> bool {
        let Some(b) = crate::setup_align::bounds(points.iter().copied()) else { return true };
        let block = crate::geometry::cube(b.min, b.max).facets;
        matches!(self.read(false, |_| true, |r| mesh_grid(&block, r).map(Some)), Ok(Some(NoseRead::Clear)))
    }

    /// Each other place of a pattern folder, over its own block and over each other one. The highest stock of all copies is read, so
    /// this can clear them and cannot hold them.
    fn copies_clear(&self) -> bool {
        let places = crate::rest::places(self.world, self.op_name);
        let Ok(blocks) = crate::rest::blocks_past_the_first(self.world, self.op_name, self.setup) else { return false };
        if blocks.is_empty() && places == [[0.0; 3]] {
            return true;
        }
        let laid = !crate::rest::same_as_alone(self.world, self.op_name, self.setup);
        if laid && self.own_block() != Found::Clear {
            return false;
        }
        let bases: Vec<[f64; 3]> = std::iter::once([0.0; 3]).chain(blocks.iter().map(|(b, _)| *b)).collect();
        // A copy with no block of its own shares the plate of the first place, and the read above has it on that plate.
        let read = |p: &[f64; 3], b: &[f64; 3]| p == b || (laid && *b == [0.0; 3] && !bases.contains(p));
        let pairs = places.iter().flat_map(|p| bases.iter().map(move |b| (p, b)));
        pairs.filter(|(p, b)| !read(p, b)).map(|(p, b)| [p[0] - b[0], p[1] - b[1], p[2] - b[2]]).all(|d| {
            let mut there = self.path.clone();
            for m in &mut there.moves {
                (m.from, m.to) = (moved(m.from, d), moved(m.to, d));
            }
            let there = Job { path: &there, ..*self };
            matches!(there.uncut(), Ok(Some(NoseRead::Clear)))
        })
    }

    /// The path over the grid that `grid` makes for a tool radius: finer and finer while the nose is near.
    ///
    /// `sure`: is a clear answer sure at this radius? A fin between the centres of two cells is not in the grid.
    /// `turned`: a turn between two setups can lay more on the cells than there is, so a centre in the nose is no sure hit.
    fn read(&self, turned: bool, sure: impl Fn(f64) -> bool, grid: impl Fn(f64) -> Result<Option<Dexel>, String>) -> Result<Option<NoseRead>, String> {
        let mut last: Option<(NoseRead, f64)> = None;
        let mut k = 0;
        while k <= HALVINGS {
            let r = self.radius * 0.5_f64.powi(k);
            let Some(dex) = grid(r)? else { return Ok(None) };
            if last.is_some_and(|(_, cell)| dex.cell > 0.99 * cell) {
                break;
            }
            let read = self.over(&dex).ok_or(NO_NUMBER)?;
            last = Some((read, dex.cell));
            let done = match read {
                NoseRead::Clear => k >= CONFIRM || sure(r),
                NoseRead::Near(_) => false,
                NoseRead::Meets(_) => !turned,
            };
            if done || dex.cell <= FINE {
                break;
            }
            // One look at a finer grid confirms a clear one.
            k = if read == NoseRead::Clear { CONFIRM } else { k + 1 };
        }
        Ok(last.map(|(read, _)| read))
    }

    fn over(&self, dex: &Dexel) -> Option<NoseRead> {
        self.nose.read(self.path, self.own_cut.as_ref(), dex)
    }

    /// The uncut block. A box has no fin.
    fn uncut(&self) -> Result<Option<NoseRead>, String> {
        self.read(false, |_| self.own.len() <= BOX, |r| mesh_grid(self.own, r).map(Some))
    }

    /// Is the nose clear of the grid that keeps each cell which the cuts ahead took only a part of?
    fn surely_clear(&self, r: f64) -> bool {
        let plan = crate::rest::posted_plan(self.world, self.op_name, self.setup, r).ok().flatten();
        plan.and_then(|plan| plan.simulate_sure().ok()).and_then(|dex| self.over(&dex)) == Some(NoseRead::Clear)
    }
}

fn said(read: NoseRead) -> Found {
    match read {
        NoseRead::Clear => Found::Clear,
        NoseRead::Near(hit) => Found::Hold(hit, true),
        NoseRead::Meets(hit) => Found::Hold(hit, false),
    }
}

/// The solid of `facets` as columns that a tool of radius `r` is read on.
fn mesh_grid(facets: &[Triangle], r: f64) -> Result<Dexel, String> {
    let b: Aabb = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c])).ok_or("the stock has no shape")?;
    Dexel::from_facets(facets, auto_cell(r, b.max.x - b.min.x, b.max.y - b.min.y)).map_err(|e| e.to_string())
}
