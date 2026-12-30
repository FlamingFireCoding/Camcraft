//! A block or a pair of parallels that stands in a jaw of a built-in vise which the seat check
//! did not read (#10009, #10057, `seat_check`): a vise with no stock in it, a tilted one, or
//! one beside a stock that cannot be read. On the machine the steel stands against the jaw,
//! nearer to the cut than it is drawn, so the cutter can go into it.
//!
//! - **The same steel and the same words** as for a vise that holds the stock: the blocks are
//!   those of `soft::shims_between`, a plain jaw is read by `Shim::jaw` and soft jaws by
//!   `soft::deepest`. No stock is given, so no block carries anything here.
//! - **Each bar of a pair is a block of its own** (#10057): one bar can be in the steel while
//!   the other is clear, and a bar can stand clear behind a jaw. The deeper one is said.
//! - **One time for each piece**: one that the seat has named in a jaw (`Finding::in_jaw`) is
//!   not named again.
//! - **No seat is offered**: no step takes the piece for sure out of the jaw, and a vise that
//!   goes up to the stock can go into it. A vise that is the only workholding and stands
//!   beside the stock offers none either (`bed::say`).
//! - **In the frame of the vise**: each piece is read as it stands from the vise, so a tilted
//!   vise has the same rule as an upright one.
//! - **An imported shape has no sizes** (#9966): the box round its real shape is read. Where
//!   that box meets another fixture, a setup that the old sizes hold stays held (`by_a_box`):
//!   a soft jaw is also read where it stands on the machine, and not only as it is drawn. It
//!   stays held too where any two fixtures of the setup stand in each other. The box can hold a
//!   job that is right. In each other setup the post says that nothing checked the two
//!   ([`unread`]).
//! - **The bed too** (#10164): the old sizes of an imported block or vise can put the block in the
//!   bed. `bed` reads the real shapes and lets such a hold go. It goes away under the same
//!   condition ([`in_the_old_bed`]).
//! - **It takes away its own sizes only**: a piece and a soft jaw that have theirs are read
//!   against each other, also in a vise with an imported shape ([`in_a_soft_jaw`]).
//! - **Not read here**, where no old size holds the setup: the jaws of a mod vise (#9966, #9984),
//!   a block in another block or in a plain fixture, and two other fixtures in each other.
//!
//! Provenance: our own geometry over `seat_check_jaw`.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use self::by_a_box::by_the_boxes;
pub(super) use self::by_a_box::soft_jaw_places;
use super::mod_jaw::{Solid, boxes_meet};
use super::steel::is_reshaped;
use super::{Finding, Level, NOT_CHECKED, Steel, bed, finding, jaw::JawSteel, shims, soft};
use crate::accessory::Accessory;
use crate::accessory::jaw::JawSpec;
use crate::accessory::mesh::cuboid;
use crate::geometry::{Aabb, Point3, Triangle, quat_conjugate, quat_mul, transform_inverse_point, transform_point};
use crate::held_stock::{Plan, TOL};
use crate::schema::{FixtureDef, Location};
use crate::vise_grip::around;
use crate::{fixture, model};

#[path = "seat_check_by_a_box.rs"]
mod by_a_box;

/// A vise, a block, a bar of a pair or a soft jaw, and where it stands in the setup.
#[derive(Clone)]
struct Drawn {
    name: String,
    def: FixtureDef,
    at: Location,
    /// Its real steel, in its own frame.
    mesh: Arc<[Triangle]>,
    /// Its sizes say nothing of that steel: a model was imported over it.
    reshaped: bool,
    /// It is one of the two bars of the parallels `name`, and `def` has that bar as a block. A
    /// pair with an imported shape is one piece, the two bars and the room between them.
    bar: bool,
}

/// A block or a pair in a jaw: how deep it stands there, and in which jaw.
struct InJaw {
    name: String,
    bar: bool,
    deep: f64,
    whose: String,
}

impl InJaw {
    /// "the block 'B' stands 11.000 mm in a jaw", and what to do.
    fn words(&self) -> (String, &'static str) {
        let (words, advice) = if self.bar {
            (format!("the parallels '{}' stand", self.name), soft::PAIR_ADVICE)
        } else {
            (format!("the block '{}' stands", self.name), soft::BLOCK_ADVICE)
        };
        (format!("{words} {:.3} mm in {}", self.deep, self.whose), advice)
    }
}

/// Name each block and each pair in a jaw of a vise of setup `declared`, whose stock is from
/// `from`, where the seat has not named it. `beds` are the pieces in the bed of a vise. The
/// answer has those that are named here, each with its vise.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, beds: &[bed::InBed], out: &mut Vec<Finding>) -> Vec<(String, String)> {
    let setup = declared.unwrap_or_default();
    let (drawn, by_size, others) = drawn_in(world, declared);
    // Only these are what their sizes say.
    let sized: Vec<Drawn> = drawn.iter().filter(|d| !d.reshaped).cloned().collect();
    // Each vise with the pieces that a hold on it names. The seat of a vise with the stock reads
    // the sizes: its hold has said more.
    let mut named: Vec<(String, String)> = Vec::new();
    for v in drawn.iter().filter(|d| d.def.vise.is_some()) {
        let seat = out.iter().filter(|f| bed::is_hold_on(f, &v.name, setup)).flat_map(|f| f.in_jaw.clone());
        named.extend(seat.map(|piece| (v.name.clone(), piece)));
    }
    let is_named = |named: &[(String, String)], vise: &str, piece: &str| named.iter().any(|(v, p)| v == vise && p == piece);
    for v in drawn.iter().filter(|d| d.def.vise.is_some()) {
        for found in held(&drawn, &sized, v) {
            if is_named(&named, &v.name, &found.name) {
                continue;
            }
            let (what, advice) = found.words();
            named.push((v.name.clone(), found.name));
            // Two vises with imported shapes can be asked for the same soft jaw.
            if v.reshaped && out.iter().any(|f| f.level == Level::Hold && f.setup == setup && f.what.contains(&what)) {
                continue;
            }
            bed::say(out, (&v.name, setup, from), what, advice, |_| true);
        }
    }
    // The pieces that only the old sizes of an imported shape hold.
    let let_go: Vec<(&str, String)> = by_size
        .iter()
        .flat_map(|v| in_a_jaw(&by_size, v).into_iter().map(|f| (v.name.as_str(), f.name)))
        .chain(in_the_old_bed(&by_size).into_iter().filter(|(vise, piece)| !beds.iter().any(|b| b.holds(vise, piece))))
        .filter(|(vise, piece)| !is_named(&named, vise, piece))
        .collect();
    let pieces: Vec<&str> = let_go.iter().map(|(_, piece)| piece.as_str()).collect();
    let mut told: Vec<(String, String)> = Vec::new();
    let mut said: Vec<(String, String)> = Vec::new();
    for b in by_the_boxes(&drawn, &others, &pieces) {
        // In a fixture that is no vise the hold stays on the vise that had it.
        let had = let_go.iter().find(|(_, piece)| piece == b.name).or(let_go.first());
        let Some(vise) = b.vise.or(had.map(|(vise, _)| *vise)) else { continue };
        if is_named(&named, vise, b.name) {
            continue;
        }
        named.push((vise.to_owned(), b.name.to_owned()));
        told.extend(b.pair);
        // "A stands in B" is "B stands in A" too: one fault.
        if b.other.as_ref().is_some_and(|other| is_named(&said, other, b.name)) {
            continue;
        }
        said.extend(b.other.map(|other| (b.name.to_owned(), other)));
        bed::say(out, (vise, setup, from), b.what, b.advice, |_| true);
    }
    for v in drawn.iter().filter(|d| d.def.vise.is_some()) {
        for b in drawn.iter().filter(|d| d.is_block()) {
            if is_named(&named, &v.name, &b.name) || (v.reshaped && beds.iter().any(|d| d.holds(&v.name, &b.name))) {
                continue;
            }
            let Some(shape) = unread(&drawn, &sized, v, b) else { continue };
            // One time for the two bars of a pair.
            named.push((v.name.clone(), b.name.clone()));
            out.push(finding(&b.name, setup, from, Level::Unchecked, NOT_CHECKED, bed::unchecked(&v.name, &shape.name)));
        }
    }
    told
}

/// The vises and the blocks of `by_size` that stand in the bed by their sizes, the old ones of an
/// imported shape too.
fn in_the_old_bed(by_size: &[Drawn]) -> Vec<(&str, String)> {
    let mut all = Vec::new();
    for v in by_size {
        let Some(p) = &v.def.vise else { continue };
        for b in by_size {
            let Some(Accessory::Block { length, width, height }) = b.def.accessory else { continue };
            let sizes = cuboid(Point3::new(-0.5 * length, -0.5 * width, 0.0), Point3::new(0.5 * length, 0.5 * width, height));
            if bed::depth(p, &v.at, &sizes, &b.at).is_some() {
                all.push((v.name.as_str(), b.name.clone()));
            }
        }
    }
    all
}

/// The vises, the blocks, the pairs and the soft jaws of setup `declared`: as they are, and
/// each one as its sizes say, also under an imported shape. Then each other fixture, as it is.
fn drawn_in(world: &World, declared: Option<&str>) -> (Vec<Drawn>, Vec<Drawn>, Vec<Drawn>) {
    let (mut drawn, mut by_size, mut others): (Vec<Drawn>, Vec<Drawn>, Vec<Drawn>) = (Vec::new(), Vec::new(), Vec::new());
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let read = matches!(def.accessory, Some(Accessory::Parallels { .. } | Accessory::Block { .. } | Accessory::SoftJaw { .. }));
        let (at, mesh) = (model::transform_of(world, &e).unwrap_or_default(), model::facets_of(world, &e).unwrap_or_default());
        if !read && def.vise.is_none() {
            let reshaped = def.mod_jaw.is_some() && !mesh.is_empty() && is_reshaped(world, &e, &def);
            others.push(Drawn { name, def, at, mesh, reshaped, bar: false });
            continue;
        }
        // Asked of the pair: a bar alone never has the mesh of the two.
        // With no shape at all, its sizes are what there is.
        let reshaped = !mesh.is_empty() && is_reshaped(world, &e, &def);
        let Some(ref pair @ Accessory::Parallels { height, thickness, length, spacing }) = def.accessory else {
            by_size.push(Drawn { name: name.clone(), def: def.clone(), at, mesh: mesh.clone(), reshaped: false, bar: false });
            drawn.push(Drawn { name, def, at, mesh, reshaped, bar: false });
            continue;
        };
        let as_block = |length, width, height| FixtureDef { accessory: Some(Accessory::Block { length, width, height }), ..def.clone() };
        let mut bars: Vec<Drawn> = Vec::new();
        for ([length, width, height], at) in bed::blocks_of(pair, &at) {
            let (lo, hi) = (Point3::new(-0.5 * length, -0.5 * width, 0.0), Point3::new(0.5 * length, 0.5 * width, height));
            // A pair with no shape has none for its bars.
            let mesh = if mesh.is_empty() { mesh.clone() } else { cuboid(lo, hi).into() };
            bars.push(Drawn { name: name.clone(), def: as_block(length, width, height), at, mesh, reshaped: false, bar: true });
        }
        by_size.extend(bars.iter().cloned());
        if reshaped {
            drawn.push(Drawn { name, def: as_block(length, spacing + 2.0 * thickness, height), at, mesh, reshaped, bar: true });
        } else {
            drawn.extend(bars);
        }
    }
    (drawn, by_size, others)
}

impl Drawn {
    fn is_block(&self) -> bool {
        matches!(self.def.accessory, Some(Accessory::Block { .. }))
    }

    fn is_soft_jaw(&self) -> bool {
        matches!(self.def.accessory, Some(Accessory::SoftJaw { .. }))
    }

    /// The box round its real shape, as it stands; `None` for no shape, and for one with a point
    /// that is so far away (1000 km) that the box cannot be computed with.
    fn solid(&self) -> Option<Solid> {
        let near = |p: Point3| [p.x, p.y, p.z].iter().all(|v| v.abs() < 1e9);
        real_box(&self.at, self).filter(|b| near(b.min) && near(b.max)).map(|b| Solid::new(&self.at, b.min, b.max))
    }
}

/// The one with an imported shape, where the block `b` can be in the steel of the vise `v` or
/// of a soft jaw in it, and no sizes tell. It is read by the box round the real shape.
fn unread<'a>(drawn: &'a [Drawn], sized: &[Drawn], v: &'a Drawn, b: &'a Drawn) -> Option<&'a Drawn> {
    let room = |d: &Drawn| real_box(&v.at, d);
    let meet = |d: &Drawn| room(b).zip(room(d)).is_none_or(|(a, b)| boxes_meet(&a, &b));
    if v.reshaped && meet(v) {
        return Some(v);
    }
    if b.reshaped {
        // The box is asked for the jaws that have their sizes, not for the room between them.
        let Some(boxed) = as_its_box(b) else { return Some(b) };
        let mut all: Vec<Drawn> = sized.iter().filter(|d| !d.is_block()).cloned().collect();
        all.push(boxed);
        if !held(drawn, &all, v).is_empty() {
            return Some(b);
        }
    }
    let jaws = drawn.iter().filter(|d| d.reshaped && d.is_soft_jaw());
    let at_it = |j: &Drawn| if v.reshaped { answers_for(drawn, v, j) } else { room(v).zip(room(j)).is_none_or(|(a, b)| boxes_meet(&a, &b)) };
    jaws.filter(|j| at_it(j)).find(|j| meet(j))
}

/// The blocks and the pairs of `sized` that stand in steel at the vise `v`, as far as sizes tell.
fn held(drawn: &[Drawn], sized: &[Drawn], v: &Drawn) -> Vec<InJaw> {
    if v.reshaped { in_a_soft_jaw(drawn, sized, v) } else { in_a_jaw(sized, v) }
}

/// The blocks and the pairs of `sized` in a soft jaw at the vise `v`, whose own sizes say
/// nothing. Each is named one time, in the soft jaw where it stands deepest.
fn in_a_soft_jaw(drawn: &[Drawn], sized: &[Drawn], v: &Drawn) -> Vec<InJaw> {
    let jaws: Vec<&Drawn> = sized.iter().filter(|j| answers_for(drawn, v, j)).collect();
    let mut found: Vec<InJaw> = Vec::new();
    for b in sized {
        for j in &jaws {
            let Some(deep) = depth_in(b, j) else { continue };
            keep_deeper(&mut found, InJaw { name: b.name.clone(), bar: b.bar, deep, whose: format!("the soft jaw '{}'", j.name) });
        }
    }
    found
}

/// Put `new` in `found`, or in the place of the one of its name that is less deep.
fn keep_deeper(found: &mut Vec<InJaw>, new: InJaw) {
    match found.iter_mut().find(|f| f.name == new.name) {
        Some(f) if new.deep > f.deep => *f = new,
        Some(_) => {}
        None => found.push(new),
    }
}

/// Is the vise `v`, which has an imported shape, asked for the soft jaw `j`? Its old sizes can
/// miss a soft jaw that stands in its real shape. So it is asked for each one that no other
/// vise has between its jaws.
fn answers_for(drawn: &[Drawn], v: &Drawn, j: &Drawn) -> bool {
    let has = |o: &Drawn| {
        let steel = [seen_from(&o.at, j)];
        o.def.vise.as_ref().is_some_and(|p| !soft::in_the_jaws(&steel, &own_steel(o), p, &Plan::WORLD).is_empty())
    };
    j.is_soft_jaw() && (has(v) || !drawn.iter().any(has))
}

/// How deep the block or the bar `b` stands in the soft jaw `j`, mm, from the face of the jaw
/// or the wall of its nest, or from its back where that is nearer; `None` for a touch. Only the
/// sizes of the two are read, in the frame of the jaw.
fn depth_in(b: &Drawn, j: &Drawn) -> Option<f64> {
    let Some(Accessory::Block { length, width, height }) = b.def.accessory else { return None };
    let Some(Accessory::SoftJaw { width: wide, height: tall, thickness, .. }) = j.def.accessory else { return None };
    let (block, jaw, plan) = (seen_from(&j.at, b), seen_from(&j.at, j), Plan::WORLD);
    let foot = (around(0.0, length), around(0.0, width));
    let [along, _, up] = shims::block_spans(&block, foot, height, &plan);
    let face = soft::Soft::of(&jaw, true)?.open(along, up, &plan);
    let steel = JawSteel::of_soft((face, thickness), (0.0, tall));
    steel.out_of(steel.span(&block, foot, height, &plan, 0.0, around(0.0, wide))?)
}

/// The box round the real shape of `d` in the frame of a vise at `vise`; `None` for no shape.
fn real_box(vise: &Location, d: &Drawn) -> Option<Aabb> {
    let at = frame_in(vise, &d.at);
    let points = d.mesh.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| transform_point(q, at.pos, at.rot));
    Some(round(points)).filter(|b| b.min.x <= b.max.x)
}

/// The block, the pair or the soft jaw `d` with the sizes of the box round its real shape: a
/// pair is one block, and a soft jaw has no nest. `None` for no shape, and for a vise.
fn as_its_box(d: &Drawn) -> Option<Drawn> {
    with_box(d, &real_box(&d.at, d)?)
}

/// `d` with the sizes and the place of `own`, a box in its own frame.
fn with_box(d: &Drawn, own: &Aabb) -> Option<Drawn> {
    let (lo, hi) = (own.min, own.max);
    let (length, width, height) = (hi.x - lo.x, hi.y - lo.y, hi.z - lo.z);
    // The frame of a block is under its middle, and that of a soft jaw is at its face.
    let (what, y) = match d.def.accessory {
        Some(Accessory::Block { .. }) => (Accessory::Block { length, width, height }, 0.5 * (lo.y + hi.y)),
        Some(Accessory::SoftJaw { .. }) => (Accessory::SoftJaw { width: length, height, thickness: width, spec: JawSpec::default() }, lo.y),
        _ => return None,
    };
    let mut out = d.clone();
    out.def.accessory = Some(what);
    out.at.pos = transform_point(Point3::new(0.5 * (lo.x + hi.x), y, lo.z), d.at.pos, d.at.rot);
    // Its shape is that box too, in the new frame.
    out.mesh = cuboid(Point3::new(-0.5 * length, lo.y - y, 0.0), Point3::new(0.5 * length, hi.y - y, height)).into();
    (out.reshaped, out.bar) = (false, false);
    Some(out)
}

/// The blocks and the pairs of `drawn` that stand in a jaw of the vise `v`, or in a soft jaw
/// between its jaws. Of the two bars of a pair the deeper one.
fn in_a_jaw(drawn: &[Drawn], v: &Drawn) -> Vec<InJaw> {
    let Some(p) = v.def.vise.as_ref() else { return Vec::new() };
    let steel: Vec<Steel> = drawn.iter().filter(|d| d.def.vise.is_none()).map(|d| seen_from(&v.at, d)).collect();
    let own = own_steel(v);
    let plan = Plan::WORLD;
    let jaws = soft::in_the_jaws(&steel, &own, p, &plan);
    let mut found: Vec<InJaw> = Vec::new();
    for t in soft::shims_between(&steel, None, &own, p, &plan, &jaws) {
        if jaws.is_empty() && t.jaw <= TOL {
            continue;
        }
        let name = &t.steel.name;
        let bar = drawn.iter().any(|d| d.bar && d.name == *name);
        // The seat says of a pair how far it reaches past the face of the jaw, also where that
        // is more than the thickness of its bar, and so does a soft jaw.
        let (deep, whose) = if jaws.is_empty() && !bar {
            (t.jaw, "a jaw".to_owned())
        } else {
            let (deep, whose, _) = soft::deepest(&t, &own, p, &plan, &jaws);
            (deep, whose)
        };
        if deep <= TOL {
            continue;
        }
        keep_deeper(&mut found, InJaw { name: name.clone(), bar, deep, whose });
    }
    found
}

/// The vise `v` in its own frame.
fn own_steel(v: &Drawn) -> Steel {
    Steel { name: v.name.clone(), def: v.def.clone(), at: Location::default(), solid: None, outline: None, mesh: None, reshaped: v.reshaped }
}

/// `d` as it stands in the frame of a vise at `vise`.
fn seen_from(vise: &Location, d: &Drawn) -> Steel {
    let at = frame_in(vise, &d.at);
    // Only a soft jaw is asked for its box: its frame is at its face, its body behind it.
    let solid = match d.def.accessory {
        Some(Accessory::SoftJaw { width, height, thickness, .. }) => Some(box_of(&at, [width, thickness, height])),
        _ => None,
    };
    Steel { name: d.name.clone(), def: d.def.clone(), at, solid, outline: None, mesh: None, reshaped: d.reshaped }
}

/// The frame `at` as it stands in the frame of a vise at `vise`.
fn frame_in(vise: &Location, at: &Location) -> Location {
    Location { pos: transform_inverse_point(at.pos, vise.pos, vise.rot), rot: quat_mul(quat_conjugate(vise.rot), at.rot) }
}

/// The box round a soft jaw of `width`, `thickness` and `height` that stands at `at`.
fn box_of(at: &Location, [width, thickness, height]: [f64; 3]) -> Aabb {
    round((0..8).map(|k| {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, -0.5, 0.5) * width, pick(2, 0.0, thickness), pick(4, 0.0, height));
        transform_point(corner, at.pos, at.rot)
    }))
}

/// The box round `points`; with none, its `min` is over its `max`.
fn round(points: impl Iterator<Item = Point3>) -> Aabb {
    let far = f64::INFINITY;
    let none = Aabb { min: Point3::new(far, far, far), max: Point3::new(-far, -far, -far) };
    points.fold(none, |b, q| Aabb {
        min: Point3::new(b.min.x.min(q.x), b.min.y.min(q.y), b.min.z.min(q.z)),
        max: Point3::new(b.max.x.max(q.x), b.max.y.max(q.y), b.max.z.max(q.z)),
    })
}
