//! #10179: the spindle nose against the stock while the tool cuts. The laws of the path read the tool, the shank and the holder
//! against the stock, and none read the nose that stands on the top of them. A short tool in a deep channel took the nose into the
//! two walls, and the job posted.
//!
//! The read is live and never kept with the path, as the way up of a leaning tool ([`super::tilted_retract`]). It takes the nose
//! that this law takes (the machine's stated body on the top of the assembly), and the stock that stands after the cuts ahead in
//! the program that posts ([`crate::rest::posted_plan`]).
//!
//! What it does not read it names ([`not_judged`]), and only for an operation whose assembly goes under the top of its stock: a
//! tool over the stock needs no read. Clear is a proof: the nose is over all that stands, or a field that is nowhere under the stock
//! is clear of it on each part of each move ([`Nose::surely_clear`]). Where neither is so, and no hit is found, the job is named.
//!
//! Provenance: our own reading of the shop rule that the spindle stays clear of standing stock (machine-tool handbooks); no
//! vendor material consulted.

use std::cell::OnceCell;

use flecs_ecs::prelude::World;

use super::nose_in_stock_field::{NO_CARRY, covering, is_box, mesh_grid, own_cut, own_stock};
use super::Operation;
use super::material::GOUGE_TOL;
use super::tilted_retract::{cutter_of, moved};
use crate::cl::{ArcPlane, Toolpath};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::machine::{Kind, Machine};
use crate::model;
use crate::rest::CopiesAhead;
use crate::stock_sim::{Dexel, TiltRead};
use crate::verify::{Nose, NoseHit, NoseRead, OwnCut, Warning};

/// The start of the coverage line.
pub const NOT_JUDGED: &str = "spindle nose not checked against the stock while the tool cuts";

/// How often the cell is halved where the nose is near the stock.
const HALVINGS: i32 = 3;
/// A cell this fine is not halved again, mm.
const FINE: f64 = 0.1;

const NO_NUMBER: &str = "a position or a size is not a number";
const LEANS: &str = "the tool leans or the part turns";
const COPY: &str = "a copy in a pattern folder or the block of a different folder is near";
const THIN: &str = "the nose is closer to the stock than its cells can tell, or a thin fin can stand beside it";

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
    // Where the program has the path over a block, from the one place over the one block that is read here.
    let places = crate::rest::places(world, op_name);
    let Ok(blocks) = crate::rest::blocks_past_the_first(world, op_name, setup) else { return Found::Unread(COPY.into()) };
    let bases: Vec<[f64; 3]> = std::iter::once([0.0; 3]).chain(blocks.iter().map(|(b, _)| *b)).collect();
    let mut shifts: Vec<[f64; 3]> = places.iter().flat_map(|p| bases.iter().map(move |b| [p[0] - b[0], p[1] - b[1], p[2] - b[2]])).collect();
    shifts.push([0.0; 3]);
    let block = |d: &[f64; 3]| Aabb { min: moved(all.min, d.map(|v| -v)), max: moved(all.max, d.map(|v| -v)) };
    if !Nose::stands_on(path) {
        let len = housing.map_or(0.0, |h| h.1);
        // What stands over the stated nose, or over the tool where none is stated, has no width that is known.
        let unstated = housing.is_none() || machine.as_ref().is_some_and(|m| m.spindle_nose_only);
        let over = Nose { foot: nose.foot + len, ..nose };
        let near = |b: &Aabb| (housing.is_some() && nose.leans_into(path, len, b)) || (unstated && over.any_width_leans_into(path, b));
        return if shifts.iter().map(block).any(|b| near(&b)) { Found::Unread(LEANS.into()) } else { Found::Clear };
    }
    let under = |n: &Nose| shifts.iter().any(|d| n.goes_under(path, all.max.z - d[2]));
    if !under(&nose) {
        return Found::Clear;
    }
    if path.moves.iter().any(|m| m.rotary.is_some()) {
        return Found::Unread(LEANS.into());
    }
    let Some((_, len)) = housing else { return Found::Unread(no_nose(machine.as_ref())) };
    if kind == Kind::MillTurn {
        return Found::Unread("the machine is a mill-turn".into());
    }
    let own_cut = match own_cut(world, op_name, path) {
        Ok(own_cut) => own_cut,
        Err(why) => return Found::Unread(why),
    };
    let copies = OnceCell::new();
    let job = Job { world, op_name, setup, path, nose, own_cut, own: &own, standing: &standing, radius: cutter.radius, copies: Some(&copies) };
    match crate::rest::as_alone(|| job.first_place()) {
        Found::Clear => {}
        other => return other,
    }
    if !job.copies_clear(&places, &bases) {
        return Found::Unread(COPY.into());
    }
    // #7251: the nose is read, and the wider head over it is not stated.
    let head = Nose { foot: nose.foot + len, ..nose };
    if machine.is_some_and(|m| m.spindle_nose_only) && under(&head) {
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

/// What the read of one stock says.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// Proven.
    Clear,
    /// No hit is found, and no proof that there is none.
    Unsure,
    Hit(NoseHit, bool),
}

struct Job<'a> {
    world: &'a World,
    op_name: &'a str,
    setup: Option<&'a str>,
    path: &'a Toolpath,
    nose: Nose,
    own_cut: Option<OwnCut>,
    own: &'a [Triangle],
    /// The corners of the stock that an earlier setup in the same hold left.
    standing: &'a [Point3],
    radius: f64,
    /// What the folders ahead cut at their other copies, read when it is asked for. `None`: the read is not the one of the first place.
    copies: Option<&'a OnceCell<Result<CopiesAhead, String>>>,
}

impl Job<'_> {
    /// The operation where it is, as if it were in no pattern folder.
    fn first_place(&self) -> Found {
        match self.in_the_program() {
            // A copy that is not read can have taken the wall away.
            Found::Hold(..) if self.copies().map_or(true, |c| c.is_some_and(|c| c.lost)) => Found::Unread(COPY.into()),
            found => found,
        }
    }

    fn copies(&self) -> Result<Option<&CopiesAhead>, String> {
        let read = self.copies.map(|c| c.get_or_init(|| CopiesAhead::of(self.world, self.op_name, self.setup)));
        read.map(|c| c.as_ref().map_err(Clone::clone)).transpose()
    }

    /// `dex` less the cuts of the other copies ahead.
    fn less_copies(&self, dex: Dexel) -> Result<Dexel, String> {
        match self.copies()? {
            Some(copies) => copies.cut(dex),
            None => Ok(dex),
        }
    }

    /// Is the nose surely clear of what `dex` covers, less the sure cuts of the other copies ahead?
    fn surely_with_copies(&self, dex: Dexel) -> bool {
        self.surely(&dex) || self.copies().ok().flatten().filter(|c| !c.is_empty()).and_then(|c| c.surely_cut(dex).ok()).is_some_and(|dex| self.surely(&dex))
    }

    fn in_the_program(&self) -> Found {
        let own = self.own_block();
        if self.standing.is_empty() {
            return own;
        }
        // #9164: a setup in the hold of the one before it stands in the stock of that one.
        match self.read(true, |r| self.sure_of_the_standing(r), |r| self.standing(r)) {
            Ok(Some(Seen::Clear)) if own == Found::Clear => own,
            // The setup says that its block is uncut, and the program cut it before.
            Ok(Some(Seen::Clear | Seen::Unsure)) if own != Found::Clear => Found::Unread("an earlier setup in the same hold cut the stock".into()),
            Ok(Some(seen)) => said(seen),
            Ok(None) | Err(_) if own == Found::Clear => Found::Unread("the stock of an earlier setup in the same hold cannot be read".into()),
            Ok(None) | Err(_) => own,
        }
    }

    /// The block of the setup: uncut, then after the cuts ahead.
    fn own_block(&self) -> Found {
        if covering(self.own, self.radius).is_ok_and(|dex| self.surely(&dex)) {
            return Found::Clear;
        }
        let judged = super::carried_stock::judged(self.world, self.op_name, self.setup, self.radius);
        if judged.map_or(true, |j| j.distrust_prior) {
            return self.uncut_or(|_| Found::Unread(NO_CARRY.into()));
        }
        let turned = crate::rest::crosses_setup(self.world, self.op_name, self.setup);
        match self.read(turned, |r| self.sure_after_the_cuts(r), |r| self.ahead(r)) {
            Ok(None) => self.uncut_or(said),
            Ok(Some(seen)) => said(seen),
            // More is cut than the program cuts, and the nose is in the stock.
            Err(why) => self.uncut_or(|_| match self.read(turned, |_| false, |r| self.ahead_with_suppressed(r)) {
                Ok(Some(hit @ Seen::Hit(_, false))) => said(hit),
                _ => Found::Unread(format!("the stock after the cuts ahead cannot be read: {why}")),
            }),
        }
    }

    /// Clear where the uncut block is clear, else what `more` says.
    fn uncut_or(&self, more: impl Fn(Seen) -> Found) -> Found {
        match self.uncut() {
            Ok(Some(Seen::Clear)) | Ok(None) => Found::Clear,
            Ok(Some(seen)) => more(seen),
            Err(why) => Found::Unread(why),
        }
    }

    fn ahead(&self, r: f64) -> Result<Option<Dexel>, String> {
        match crate::rest::posted_plan(self.world, self.op_name, self.setup, r)? {
            Some(plan) => self.less_copies(plan.simulate()?).map(Some),
            // Only the other copies of a folder cut.
            None if self.copies()?.is_some_and(|c| !c.is_empty()) => self.less_copies(mesh_grid(self.own, r)?).map(Some),
            None => Ok(None),
        }
    }

    /// [`Self::ahead`] with the cuts of the suppressed operations too.
    fn ahead_with_suppressed(&self, r: f64) -> Result<Option<Dexel>, String> {
        crate::rest::prior_plan(self.world, self.op_name, self.setup, r)?.map(|plan| self.less_copies(plan.simulate()?)).transpose()
    }

    /// The stock of the setups before in the same hold, less the cuts ahead in this one.
    fn standing(&self, r: f64) -> Result<Option<Dexel>, String> {
        let Some(grid) = crate::rest::standing_stock(self.world, self.op_name, self.setup, r, TiltRead::Covering)? else { return Ok(None) };
        crate::rest::SharedCuts::of(self.world, self.op_name, self.setup)?.cut(grid).and_then(|dex| self.less_copies(dex)).map(Some)
    }

    /// Is the nose surely clear of the box round that stock, less the cuts ahead in this setup?
    fn sure_of_the_standing(&self, r: f64) -> bool {
        let cuts = crate::rest::SharedCuts::of(self.world, self.op_name, self.setup);
        self.sure_box(r).is_some_and(|dex| self.surely(&dex) || cuts.and_then(|cuts| cuts.cut(dex)).is_ok_and(|dex| self.surely_with_copies(dex)))
    }

    /// The box round the stock that an earlier setup left, as a field for a tool of radius `r`.
    fn sure_box(&self, r: f64) -> Option<Dexel> {
        let b = crate::setup_align::bounds(self.standing.iter().copied())?;
        covering(&crate::geometry::cube(b.min, b.max).facets, r).ok()
    }

    /// Each other place of a pattern folder, over its own block and over each other one. The highest stock of all copies is read, so
    /// this can clear them and cannot hold them.
    fn copies_clear(&self, places: &[[f64; 3]], bases: &[[f64; 3]]) -> bool {
        if bases.len() == 1 && places == [[0.0; 3]] {
            return true;
        }
        let laid = !crate::rest::same_as_alone(self.world, self.op_name, self.setup);
        if laid && (Job { copies: None, ..*self }).own_block() != Found::Clear {
            return false;
        }
        // A copy with no block of its own shares the plate of the first place, and the read above has it on that plate.
        let read = |p: &[f64; 3], b: &[f64; 3]| p == b || (laid && *b == [0.0; 3] && !bases.contains(p));
        places.iter().flat_map(|p| bases.iter().map(move |b| (p, b))).all(|(p, b)| {
            let d = [p[0] - b[0], p[1] - b[1], p[2] - b[2]];
            let mut there = self.path.clone();
            for m in &mut there.moves {
                (m.from, m.to) = (moved(m.from, d), moved(m.to, d));
                if let Some(arc) = &mut m.arc {
                    let (u, v) = match arc.plane {
                        ArcPlane::Xy => (d[0], d[1]),
                        ArcPlane::Xz => (d[0], d[2]),
                        ArcPlane::Yz => (d[1], d[2]),
                    };
                    (arc.center.x, arc.center.y) = (arc.center.x + u, arc.center.y + v);
                }
            }
            let there = Job { path: &there, copies: None, ..*self };
            // The stock of the setup before stands beside each copy, and only the first place was read in it.
            let past = self.standing.is_empty() || d == [0.0; 3] || matches!(there.read(false, |r| there.sure_box(r).is_some_and(|dex| there.surely(&dex)), |_| Ok(None)), Ok(Some(Seen::Clear)));
            past && (read(p, b) || matches!(there.uncut(), Ok(Some(Seen::Clear))))
        })
    }

    /// The path over the grid that `grid` makes for a tool radius: finer and finer until the answer is sure.
    ///
    /// `sure`: is the nose surely clear at this radius? The grid itself says it never: a fin between the centres of two cells is not in it.
    /// `turned`: a turn between two setups can lay more on the cells than there is, so a centre in the nose is no sure hit.
    fn read(&self, turned: bool, sure: impl Fn(f64) -> bool, grid: impl Fn(f64) -> Result<Option<Dexel>, String>) -> Result<Option<Seen>, String> {
        let mut last: Option<(Seen, f64)> = None;
        for k in 0..=HALVINGS {
            let r = self.radius * 0.5_f64.powi(k);
            if sure(r) {
                return Ok(Some(Seen::Clear));
            }
            let Some(dex) = grid(r)? else { return Ok(None) };
            if last.is_some_and(|(_, cell)| dex.cell > 0.99 * cell) {
                break;
            }
            let seen = match self.nose.read(self.path, self.own_cut.as_ref(), &dex).ok_or(NO_NUMBER)? {
                NoseRead::Clear => Seen::Unsure,
                NoseRead::Near(hit) => Seen::Hit(hit, true),
                NoseRead::Meets(hit) => Seen::Hit(hit, false),
            };
            last = Some((seen, dex.cell));
            if dex.cell <= FINE || (!turned && matches!(seen, Seen::Hit(_, false))) {
                break;
            }
        }
        Ok(last.map(|(seen, _)| seen))
    }

    fn surely(&self, dex: &Dexel) -> bool {
        self.nose.surely_clear(self.path, self.own_cut.as_ref(), dex)
    }

    /// The uncut block.
    fn uncut(&self) -> Result<Option<Seen>, String> {
        let sure = |r| covering(self.own, r).is_ok_and(|dex| self.surely(&dex));
        self.read(false, sure, |r| mesh_grid(self.own, r).map(Some))
    }

    /// Is the nose surely clear of the block less what the cuts ahead surely took?
    fn sure_after_the_cuts(&self, r: f64) -> bool {
        let less = covering(self.own, r).and_then(|dex| crate::rest::less_the_sure_cuts(self.world, self.op_name, self.setup, dex));
        if less.is_ok_and(|dex| self.surely_with_copies(dex)) {
            return true;
        }
        // A cut that not each copy of a folder has in the same way is only in the grid of the copies. That one starts on the centres
        // of the cells, which are the whole of a box and of no other shape.
        let copies = is_box(self.own) && !crate::rest::same_as_alone(self.world, self.op_name, self.setup);
        let plan = || crate::rest::posted_plan(self.world, self.op_name, self.setup, r).ok().flatten();
        copies && plan().and_then(|plan| plan.simulate_sure().ok()).is_some_and(|dex| self.surely(&dex))
    }
}

fn said(seen: Seen) -> Found {
    match seen {
        Seen::Clear => Found::Clear,
        Seen::Unsure => Found::Unread(THIN.into()),
        Seen::Hit(hit, near) => Found::Hold(hit, near),
    }
}
