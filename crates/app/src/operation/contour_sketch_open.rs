//! Open DXF contour side choices, resolved against the operation's document (#4717).
//! Provenance: existing CamCraft sketch identity and open-run cutter-radius offset law.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::links::Compensation;
use crate::machining2d::{self, ContourParams, GenError, Side, SidedWall};
use crate::model;
use crate::schema::Operation;

use super::contour_sketch::{ResolvedSketchChain, resolve_plan, validate_plan};
use super::{ChainSide, OpParams, SrcRef};

pub(super) fn notes(items: &[ResolvedSketchChain], outside: usize, inside: usize, open: usize) -> Vec<String> {
    if outside + inside + open == 0 { return Vec::new() }
    let sided = items.iter().filter(|item| item.open_side.is_some()).count();
    let summary = if sided == 0 {
        format!("DXF sketch contour: {outside} outside, {inside} inside, {open} open centerline")
    } else {
        format!("DXF sketch contour: {outside} outside, {inside} inside, {} open centerline, {sided} sided open", open - sided)
    };
    vec![summary]
}

pub(super) fn side_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    if let Some(why) = override_refusal(world, src, params) { return Some(why) }
    whole_source_refusal(world, src, params)
}

pub(super) fn whole_source_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    let OpParams::Contour { side, .. } = params else { return None };
    // #8172: a negative wall stock is cut on every source; a model source
    // reads its wall allowance apart from its floor allowance (0 or more).
    if *side != Side::Inside || matches!(src, SrcRef::Selection(_))
        || !crate::sketch_model::source_profiles(world, src).is_empty()
    { return None }
    Some(INSIDE_ON_WHOLE.into())
}

/// #8172: a negative wall stock on a Contour that rides an open Boundary
/// over a part. The ride, its extension and its ends read no picked wall,
/// so the undersize would cut whatever part wall lies along them; main's
/// refusal stands there, by name, at the door and at Generate.
pub(super) const NEGATIVE_OPEN_ON_PART: &str = "a negative stock_to_leave (an undersize wall) is not cut along an open \
    Boundary over a part - the ride, its extension and its ends would cut part walls that were not picked; set \
    stock_to_leave to 0 or more, or remove the open Boundary and pick the edge as the selection";

/// [`NEGATIVE_OPEN_ON_PART`] at the door: a Contour at a negative stock
/// with an open Boundary, on a source that reads a part (not the stock
/// outline, not drawn chains).
pub(super) fn open_undersize_refusal(world: &World, src: &SrcRef, params: &OpParams, area: &super::AreaControls) -> Option<String> {
    let OpParams::Contour { stock_to_leave, .. } = params else { return None };
    (*stock_to_leave < 0.0 && area.open.is_some() && !matches!(src, SrcRef::Stock)
        && crate::sketch_model::source_profiles(world, src).is_empty())
    .then(|| NEGATIVE_OPEN_ON_PART.into())
}

const INSIDE_ON_WHOLE: &str = "Side 'Inside' needs picked rings: this source machines the whole model section, whose \
    hole walls are already cut from inside - switch Side to Auto, or pick the wall's edges";

/// Generation's backstops for a committed file that carries what the
/// commands refuse: Inside on a whole-model source (the mirror-gouge law
/// must never reach a path), and #8172's negative wall stock on an open
/// Boundary (`open`) over a part solid.
pub(super) fn file_backstop(no_sketch: bool, side: Side, src: &SrcRef, (open, stock_to_leave, part_solid): (bool, f64, bool)) -> Result<(), GenError> {
    if no_sketch && side == Side::Inside && !matches!(src, SrcRef::Selection(_)) {
        return Err(GenError::Invalid(INSIDE_ON_WHOLE.into()));
    }
    if open && stock_to_leave < 0.0 && part_solid {
        return Err(GenError::Invalid(NEGATIVE_OPEN_ON_PART.into()));
    }
    Ok(())
}

// #8172: what the picks record of the part's facets (the 400-line law).
#[path = "undersize_identity.rs"]
mod undersize_identity;
pub(super) use undersize_identity::pick_identity;

/// #8172: the picked rings and runs of a selection as picked, kept BEFORE
/// the area law and the Limit (`contour_limit::selection`). The undersize
/// skin is theirs alone: a ring the Boundary adds (an Include of the
/// silhouette or of another face, a positive offset) is not picked, and
/// the undersize must not cut it.
pub(super) struct UndersizePicks {
    rings: Vec<Vec<Point2>>,
    runs: Vec<Vec<Point2>>,
}

impl UndersizePicks {
    pub(super) fn new(loops: &[crate::geo2d::Loop], runs: &[Vec<Point2>]) -> Self {
        Self { rings: loops.iter().map(|l| l.points().to_vec()).collect(), runs: runs.to_vec() }
    }
}

/// #8172: the generated `path` of the `picks` of a part solid at a
/// negative stock to leave removes only material whose nearest wall is the
/// picked wall: no wall the picks do not name (`ident`, by identity), of
/// the part or of a kept or neighbour part (`others`), and no other pick
/// stands within twice the undersize of a picked wall
/// ([`machining2d::undersize_wall_isolation`]), and the tool reaches
/// nothing beyond the picked wall's skin
/// ([`machining2d::undersize_pick_refusal`]). Else refused by name. Not
/// read off a part, or at 0 or more. An identity laid over other facets
/// than `facets` names nothing.
pub(super) fn undersize_pick(
    part_solid: bool,
    picks: &UndersizePicks,
    path: &Toolpath,
    (facets, bodies, ident): (&[crate::geometry::Triangle], &[std::ops::Range<usize>], &machining2d::PickIdentity),
    others: [&[crate::geometry::Triangle]; 2],
    radius: f64,
    stock_to_leave: f64,
) -> Result<(), GenError> {
    if !part_solid || stock_to_leave >= 0.0 {
        return Ok(());
    }
    let none = machining2d::PickIdentity::default();
    let ident = if ident.picked.len() == facets.len() && ident.face.len() == facets.len() { ident } else { &none };
    machining2d::undersize_wall_isolation(path, &picks.rings, &picks.runs, &[facets, others[0], others[1]], ident, stock_to_leave)?;
    machining2d::undersize_pick_refusal(path, &picks.rings, &picks.runs, facets, bodies, radius, stock_to_leave)?;
    for other in others {
        machining2d::undersize_pick_refusal(path, &picks.rings, &picks.runs, other, &[], radius, stock_to_leave)?;
    }
    Ok(())
}

/// #8172: a whole-model Contour of a part solid at a negative stock keeps
/// its tool its full radius off every kept or neighbour part (`others`),
/// at every height its path goes - a Boundary that includes another
/// model's face would otherwise ride that model undersize. Refused by name.
pub(super) fn undersize_whole(part_solid: bool, path: &Toolpath, others: [&[crate::geometry::Triangle]; 2], radius: f64, stock_to_leave: f64) -> Result<(), GenError> {
    if !part_solid || stock_to_leave >= 0.0 {
        return Ok(());
    }
    for other in others {
        machining2d::undersize_whole_refusal(path, other, radius, stock_to_leave)?;
    }
    Ok(())
}

/// Loaded sided rows must resolve even when the source is an ordinary solid.
pub(super) fn override_refusal(world: &World, src: &SrcRef, params: &OpParams) -> Option<String> {
    super::contour_chain_rows::generation_refusal(world, src, params)
}

/// The walls of one operation. Both lists are empty when no open chain has
/// a side, so an operation without one does no wall work at all.
pub(super) struct SidedWalls {
    /// Sided open chains and closed chains: what a sided path must clear.
    all: Vec<SidedWall>,
    /// Sided open chains alone: what closed and unset paths must clear.
    open: Vec<SidedWall>,
}

// The sampler drops a point within 1e-9 mm of the one before it, and a closed
// chain's last point within 1e-7 mm of its first.
const DROPPED_POINT: f64 = 1e-7;

fn wall_of(item: &ResolvedSketchChain) -> SidedWall {
    let mut pts = item.pts.clone();
    if item.closed && let Some(first) = pts.first().copied() { pts.push(first); }
    SidedWall { label: item.label.clone(), pts, error: item.sample_error + DROPPED_POINT }
}

pub(super) fn sided_walls(items: &[ResolvedSketchChain], distance: f64) -> Result<SidedWalls, GenError> {
    let open: Vec<_> = items.iter().filter(|item| !item.closed && item.open_side.is_some()).map(wall_of).collect();
    if open.is_empty() { return Ok(SidedWalls { all: Vec::new(), open }) }
    let all: Vec<_> = items.iter().filter(|item| item.closed || item.open_side.is_some()).map(wall_of).collect();
    // Only a sided chain's own ride must be provable at `distance`. A closed
    // wall keeps its full error, so only a cut that comes near it refuses.
    // `ride` names a distance that is too small for any wall itself.
    if distance.is_finite() && distance > 0.001
        && let Some(wall) = open.iter().find(|wall| !machining2d::sided_wall_resolves(wall, distance))
    {
        return Err(GenError::Invalid(format!(
            "{}: the drawn curve is too large for the wall check - its sampled chords can be {:.4} mm off, too much for cutter radius plus wall stock of {distance:.3} mm; split the curve into shorter arcs in the drawing",
            wall.label, wall.error
        )));
    }
    Ok(SidedWalls { all, open })
}

/// Only sided open chains impose the added wall constraint on other passes.
pub(super) fn check_closed_path(
    walls: &SidedWalls, closed: Option<&ResolvedSketchChain>,
    path: &Toolpath, params: &ContourParams,
) -> Result<(), GenError> {
    if walls.open.is_empty() { return Ok(()) }
    machining2d::sided_chain_path_clear(path, &walls.open,
        params.tool_diameter * 0.5 + params.stock_to_leave,
        params.links.approach.entry_top(params.top_z))
        .map_err(|error| error.map_msg(|message| match closed {
            Some(chain) => format!("{}: {message}", chain.label),
            None => format!("closed sketch loops cut as one group: {message}"),
        }))
}

/// Preserve a centerline's moves, but do not let a mixed operation cut a
/// selected sided wall. A separate centerline operation retains the old path.
pub(super) fn check_unset_path(
    walls: &SidedWalls, item: &ResolvedSketchChain,
    path: &Toolpath, params: &ContourParams,
) -> Result<(), GenError> {
    if item.open_side.is_none() {
        check_closed_path(walls, Some(item), path, params).map_err(|error| error.map_msg(|message|
            format!("{message}; cut the unset chain in its own operation")))?;
    }
    Ok(())
}

pub(super) fn label_sided(item: &ResolvedSketchChain, error: GenError) -> GenError {
    if item.open_side.is_some() {
        error.map_msg(|message| format!("{}: {message}", item.label))
    } else { error }
}

fn ride(
    item: &ResolvedSketchChain,
    walls: &[SidedWall],
    distance: f64,
    leave: f64,
    want_wall: bool,
    check_nominal: bool,
) -> Result<(Vec<Point2>, Option<Vec<Point2>>), GenError> {
    let Some(side) = item.open_side else { return Ok((item.pts.clone(), None)) };
    let left = match side {
        ChainSide::Left => true,
        ChainSide::Right => false,
        ChainSide::Inside | ChainSide::Outside => return Err(GenError::Invalid(format!(
            "{}: {} needs a closed sketch chain", item.label, side.word()
        ))),
    };
    if !distance.is_finite() || distance <= 0.001 {
        return Err(GenError::Invalid(format!("{}: cutter radius plus wall stock must exceed 0.001 mm", item.label)));
    }
    let mut source = machining2d::sided_chain_simple(&item.pts)
        .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
    if item.authored_reversed ^ item.reverse { source.reverse(); }
    let mut run = machining2d::offset_run_side(&source, distance, left)
        .map_err(|error| GenError::Invalid(format!("{}: {error}", item.label)))?
        .ok_or_else(|| GenError::Invalid(format!(
            "{}: the {} offset of {distance:.3} mm folds or vanishes; choose a smaller tool or a gentler chain",
            item.label, side.word()
        )))?;
    // The existing offset law leaves source material on the left. The
    // existing contour planner expects climb order, with material right.
    run.reverse();
    if check_nominal {
        machining2d::sided_chain_ride_clear(&run, walls, distance)
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
    }
    let wall = want_wall
        .then(|| machining2d::open_wall_at_leave(&source, leave, left)
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label))))
        .transpose()?;
    Ok((run, wall))
}

/// #5606: does the drawn direction, after the per-chain Reverse, run the
/// canonical samples in their stored order?
pub(super) fn drawn_forward(item: &ResolvedSketchChain) -> bool {
    !(item.authored_reversed ^ item.reverse)
}

pub(super) fn generate(
    item: &ResolvedSketchChain, params: &ContourParams, climb: bool,
    avoid: Option<&crate::verify::AvoidSpec>, walls: &SidedWalls,
) -> Result<Toolpath, GenError> {
    let mut cp = params.clone();
    cp.side = Side::Auto;
    // #5606: a sided ride is in climb order already. An unset (centerline)
    // chain has no material side for climb to name: it rides its drawn
    // direction, which the per-chain Reverse flips. The walk takes the
    // canonical samples in order when this flag is set, reversed otherwise.
    cp.climb = if item.open_side.is_some() { climb } else { drawn_forward(item) };
    if item.open_side.is_some() {
        if cp.tab_count > 0 {
            return Err(GenError::Invalid(format!("{}: tabs are not supported on a sided open sketch chain; clear the tabs", item.label)));
        }
        if !cp.picks.start.is_empty() {
            return Err(GenError::Invalid(format!("{}: the offset open sketch chain has no proved source start-point mapping; clear the start point", item.label)));
        }
        if !cp.picks.exit.is_empty() {
            return Err(GenError::Invalid(format!("{}: a sided open sketch chain leaves at its endpoint; clear the picked exit point", item.label)));
        }
    }
    let distance = cp.tool_diameter * 0.5 + cp.stock_to_leave;
    let check_nominal = avoid.is_none_or(|spec| spec.is_empty());
    let want_wall = item.open_side.is_some() && cp.links.approach.compensation == Compensation::Control;
    let (run, wall) = ride(item, &walls.all, distance, cp.stock_to_leave, want_wall, check_nominal)?;
    let path = match (item.open_side.is_some(), avoid) {
        (true, Some(spec)) => machining2d::contour_along_sided_chain_avoid(&run, wall.as_deref(), &cp, spec),
        (true, None) => machining2d::contour_along_sided_chain(&run, wall.as_deref(), &cp),
        (false, Some(spec)) => machining2d::contour_along_chain_avoid(&run, &cp, spec),
        (false, None) => machining2d::contour_along_chain(&run, &cp),
    };
    let path = path.map_err(|error| if item.open_side.is_none() {
        error.map_msg(|message| message.replace("the endpoint chosen by climb",
            "its drawn start (its drawn end when reversed)"))
    } else { error });
    let mut path = path.map_err(|error| {
        // Keep the existing empty-room reason recognizable until the caller
        // decides whether this chain is skipped or the whole job is refused.
        if item.open_side.is_some() && !super::contour_sketch::is_avoid_empty_room(&error, avoid) {
            error.map_msg(|message| format!("{}: {message}", item.label))
        } else { error }
    })?;
    if item.open_side.is_none() {
        path.notes.push(format!("{}: open centerline cut {}", item.label,
            if item.reverse { "against its drawn direction (reversed)" } else { "in its drawn direction" }));
    }
    if let Some(side) = item.open_side {
        machining2d::sided_chain_path_clear(&path, &walls.all, distance, cp.links.approach.entry_top(cp.top_z))
            .map_err(|error| error.map_msg(|message| format!("{}: {message}", item.label)))?;
        path.notes.push(format!("{}: {} of the authored chain after reversal, offset {:.3} mm (cutter radius plus wall stock)",
            item.label, side.word(), cp.tool_diameter * 0.5 + cp.stock_to_leave));
    }
    Ok(path)
}

pub(super) fn preview(world: &World, op: &Operation) -> Result<Vec<Vec<Point2>>, GenError> {
    let plan = resolve_plan(world, &op.src, &op.params)?;
    // Legacy centerline previews remain visible even when generation refuses
    // compensation or another operation setting on this already selected run.
    if !plan.items.iter().any(|item| item.open_side.is_some()) { return Ok(plan.open_chains()) }
    let comp = op.params.links().is_some_and(|links| links.approach.compensation.in_control());
    validate_plan(&plan, comp, "Control/Wear")?;
    let OpParams::Contour { stock_to_leave, .. } = &op.params else {
        return Err(GenError::Invalid("not a 2D Contour operation".into()));
    };
    let tool = model::find_by_name(world, &op.tool).and_then(|entity| model::tool_of(world, &entity))
        .ok_or_else(|| GenError::Invalid(format!("no tool named '{}'", op.tool)))?;
    let distance = tool.diameter * 0.5 + stock_to_leave;
    let walls = sided_walls(&plan.items, distance)?;
    // Preview is the nominal ride, not the clipped cut. Resolve the same
    // protected items as generation; surviving cutting moves are checked there.
    let check_nominal = if op.area.do_not_touch.is_default() { true } else {
        super::avoid::collect_items(world, op.setup.as_deref(), &op.area.do_not_touch, None)?.is_empty()
    };
    plan.items.iter().filter(|item| !item.closed)
        .map(|item| ride(item, &walls.all, distance, *stock_to_leave, false, check_nominal).map(|(run, _)| run)).collect()
}

#[cfg(test)]
mod undersize_whole_tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::{Point3, Triangle};

    /// An axis-aligned box, its faces turned out.
    fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
        let p = |i: usize| Point3::new([lo[0], hi[0]][i & 1], [lo[1], hi[1]][(i >> 1) & 1], [lo[2], hi[2]][(i >> 2) & 1]);
        let mut f = Vec::new();
        for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            f.push(Triangle::new(p(q[0]), p(q[1]), p(q[2])));
            f.push(Triangle::new(p(q[0]), p(q[2]), p(q[3])));
        }
        f
    }

    #[test]
    fn a_kept_part_within_reach_of_a_whole_model_undersize_is_refused_as_a_neighbour_is() {
        // #8172: a pass at x 2.7 (Ø6 at -0.3 beside the source's wall at
        // x 0) reaches x 5.7; B from x 5.5 to Z 6 is cut 0.2 mm at Z 3.
        // Kept parts and neighbour parts are both read.
        let b = block([5.5, -20.0, 0.0], [25.5, 20.0, 6.0]);
        let m = Move::new(MoveKind::Feed, Point3::new(2.7, -20.0, 3.0), Point3::new(2.7, 20.0, 3.0), Some(500.0));
        let path = Toolpath { moves: vec![m], ..Toolpath::default() };
        let none: &[Triangle] = &[];
        for (tag, others) in [("kept", [&b[..], none]), ("neighbour", [none, &b[..]])] {
            let e = undersize_whole(true, &path, others, 3.0, -0.3).expect_err(tag);
            assert!(e.to_string().contains("would cut another part"), "{tag}: {e}");
            assert!(undersize_whole(true, &path, others, 3.0, 0.0).is_ok(), "{tag}: nothing is read at 0");
        }
        assert!(undersize_whole(true, &path, [none, none], 3.0, -0.3).is_ok());
    }
}
