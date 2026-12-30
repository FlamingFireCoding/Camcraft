//! A block or a pair at an empty or a tilted vise that only the old sizes of an imported shape
//! hold (#9966, `seat_check_in_a_jaw`). The sizes say nothing of the real shape, so the box round
//! it is read.
//!
//! - **The hold goes away only where the box meets no other fixture of the setup** by more than
//!   [`TOL`]: a vise, a soft jaw, a mod vise jaw, a block, a pair, a plain fixture, and each other
//!   one. The old sizes held the job for one vise, and nothing else reads it after that.
//! - **What has its sizes is read as it is**: the jaws, the bed and the screw housing of a vise,
//!   a soft jaw with its nest, a mod vise jaw, a block. Each other fixture is the box round it.
//!   A box is not the shape: it can hold a job that is right, as the old sizes did.
//! - **A soft jaw is read at two places**: as it is drawn, and where it stands on the machine
//!   when it is drawn in the jaw of its vise ([`against_the_jaw`]). It stands against that jaw,
//!   nearer to the cut, so a block that is clear of the drawn one can be in the real one.
//! - **A soft jaw has one place in the whole setup** ([`no_place`]): the hold goes away only if
//!   one of its possible places is clear of every other fixture at the same time.
//! - **The old rule is asked one more time**, with each imported piece as its box
//!   ([`by_the_old_rule`]): what it still holds stays held.
//! - **The box is in the own frame of the shape**, so a turned one is not read wider.
//! - **Only for a setup that the sizes hold.** For each other one `unread` says that nothing
//!   checked the two.
//! - **No two fixtures stand in each other** ([`in_each_other`]), also where none of them is a
//!   block, a pair or an imported piece: such a setup cannot be made on a machine. A soft jaw is
//!   read at its vise where it stands there, and not as it is drawn in the jaw.
//! - **A soft jaw in the box round an imported vise keeps the hold too.** That box has the room
//!   between the jaws in it, so a soft jaw that stands right is held as well, as the old sizes did.
//! - **A fixture whose shape cannot be read keeps the hold** ([`not_read`]): it has no box.
//!
//! Provenance: our own geometry over the box test of `seat_check_mod_jaw`.

use flecs_ecs::prelude::World;

use super::super::mod_jaw::{self, Solid, boxes_meet};
use super::super::{bed, jaw};
use super::{Drawn, InJaw, answers_for, as_its_box, depth_in, drawn_in, in_a_jaw, real_box, with_box};
use crate::geometry::{Aabb, Point3, quat_rotate_point};
use crate::held_stock::{Range, TOL};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip::{self, around};

/// A fixture in the steel of another one, by the box round an imported shape.
pub(super) struct Boxed<'a> {
    pub(super) name: &'a str,
    /// The vise that has the hold; `None` for the one that had it by the old sizes.
    pub(super) vise: Option<&'a str>,
    /// "the block 'B' stands 5.000 mm in a jaw", with the way round, and what to do.
    pub(super) what: String,
    pub(super) advice: &'static str,
    /// The vise and the piece in its bed, or in its whole steel, that are named here: `bed` does
    /// not say them again. A soft jaw is here with each fixture that it is named with.
    pub(super) pair: Option<(String, String)>,
    /// The fixture that it stands in, where that is known.
    pub(super) other: Option<String>,
    deep: f64,
}

/// What to do with two fixtures that are in each other away from the jaws of a vise.
const APART: &str = "move the two fixtures apart";
const BED: &str = "the bed of the vise";

/// What stays held of `let_go`, the pieces that only the old sizes of an imported shape hold:
/// each one that stands in another fixture. Where none of them does, each other piece of the
/// setup that does: the setup was held, and it does not post with a piece that can be in steel.
/// Where nothing does, a fixture whose shape cannot be read.
/// `others` are the fixtures that are no vise, no soft jaw, no block and no pair.
pub(super) fn by_the_boxes<'a>(drawn: &'a [Drawn], others: &'a [Drawn], let_go: &[&str]) -> Vec<Boxed<'a>> {
    let mut all: Vec<Boxed> = Vec::new();
    if let_go.is_empty() {
        return all;
    }
    for b in drawn.iter().filter(|d| d.is_block() || d.reshaped) {
        let Some(new) = in_a_box(drawn, others, b) else { continue };
        // Of the two bars of a pair the deeper one.
        match all.iter_mut().find(|o| o.name == new.name) {
            Some(o) if new.deep > o.deep => *o = new,
            Some(_) => {}
            None => all.push(new),
        }
    }
    for old in by_the_old_rule(drawn).into_iter().chain(in_each_other(drawn, others)).chain(no_place(drawn, others)) {
        if !all.iter().any(|o| o.name == old.name) {
            all.push(old);
        }
    }
    let (same, rest): (Vec<Boxed>, Vec<Boxed>) = all.into_iter().partition(|b| let_go.contains(&b.name));
    let held = if same.is_empty() { rest } else { same };
    if !held.is_empty() {
        return held;
    }
    // What was not read is not clear.
    drawn.iter().chain(others).find(|d| d.solid().is_none()).map(not_read).into_iter().collect()
}

/// `d` has no shape, so there is no box to read.
fn not_read(d: &Drawn) -> Boxed<'_> {
    let what = format!("the fixture '{}' has no shape that can be read, so nothing checked if it stands in another fixture", d.name);
    Boxed { name: &d.name, vise: None, what, advice: "import the shape of that fixture again, or, if it has sizes, make it again in CamCraft", pair: None, other: None, deep: 0.0 }
}

/// What the rule for known sizes holds with the box of each imported piece in place of its old
/// sizes. A vise with an imported shape has no known jaws, so it is not asked.
fn by_the_old_rule(drawn: &[Drawn]) -> Vec<Boxed<'_>> {
    let boxed: Vec<Drawn> = drawn.iter().filter_map(|d| if d.reshaped { as_its_box(d) } else { Some(d.clone()) }).collect();
    let mut all: Vec<Boxed> = Vec::new();
    for v in drawn.iter().filter(|d| d.def.vise.is_some() && !d.reshaped) {
        for found in in_a_jaw(&boxed, v) {
            let Some(b) = drawn.iter().find(|d| d.name == found.name) else { continue };
            let jaw = drawn.iter().find(|d| d.is_soft_jaw() && found.whose.ends_with(&format!("'{}'", d.name)));
            all.push(boxed_in(b, jaw, Some(v), found.deep, found.whose));
        }
    }
    all
}

/// The fixtures that stand in another one, where [`in_a_box`] does not ask the two at each place:
/// no block, no pair and no imported vise, and each soft jaw against each of them. It is read only
/// in a setup that the old sizes hold.
fn in_each_other<'a>(drawn: &'a [Drawn], others: &'a [Drawn]) -> Vec<Boxed<'a>> {
    let read: Vec<&Drawn> = drawn.iter().filter(|d| !d.is_block()).chain(others).collect();
    let mut all: Vec<Boxed> = Vec::new();
    for (i, first) in read.iter().enumerate() {
        for second in &read[i + 1..] {
            let imported = |d: &Drawn| d.is_soft_jaw() && d.reshaped;
            // The words name the vise as the steel, and an imported soft jaw as the piece, as
            // `in_a_box` does: it is said one time.
            let turn = first.def.vise.is_some() || (imported(second) && !imported(first));
            let (b, o) = if turn { (*second, *first) } else { (*first, *second) };
            // An imported vise is asked for the soft jaws only.
            if [b, o].iter().any(|d| d.def.vise.is_some() && d.reshaped) && !b.is_soft_jaw() {
                continue;
            }
            let (steel, other) = (steel_at(drawn, b, o), steel_at(drawn, o, b));
            let deep = steel.iter().flat_map(|s| other.iter().map(|t| s.depth_in(t))).fold(0.0, f64::max);
            if deep > TOL {
                all.push(boxed_in(b, Some(o), None, deep, o.called()));
            }
        }
    }
    all
}

/// The steel of `d` for a look at `o`: [`steel_of`] it. A soft jaw is also at each place of
/// [`against_the_jaw`]; for the vise that it is drawn in, only where it stands. An imported vise
/// says not where that is, so there it is as it is drawn. If the soft jaw has one place that is
/// clear of all, [`no_place`] says.
fn steel_at(drawn: &[Drawn], d: &Drawn, o: &Drawn) -> Vec<Solid> {
    if !d.is_soft_jaw() || (o.def.vise.is_some() && o.reshaped) {
        return steel_of(d);
    }
    let there = against_the_jaw(drawn, d);
    let in_it: Vec<Solid> = there.iter().filter(|(_, v)| v.name == o.name).filter_map(|(j, _)| j.solid()).collect();
    if in_it.is_empty() { d.solid().into_iter().chain(there.iter().filter_map(|(j, _)| j.solid())).collect() } else { in_it }
}

/// The steel of `d` as it is drawn: the parts of a vise and of a mod vise jaw that have their
/// sizes, else the box round it.
fn steel_of(d: &Drawn) -> Vec<Solid> {
    match (&d.def.vise, &d.def.mod_jaw) {
        (Some(p), _) if !d.reshaped => vise_steel(p, &d.at).into_iter().map(|(s, _)| s).collect(),
        (_, Some(j)) if !d.reshaped => mod_jaw::steel_of(j, &d.at).into(),
        _ => d.solid().into_iter().collect(),
    }
}

/// `d` at each place that it can have in the setup. A soft jaw that is drawn in the jaw of a vise
/// with its sizes stands against that jaw: one place for each such vise. Each other fixture, and
/// each other soft jaw, has the one where it is drawn.
fn places_of(drawn: &[Drawn], d: &Drawn) -> Vec<Drawn> {
    let there = if d.is_soft_jaw() { against_the_jaw(drawn, d) } else { Vec::new() };
    let known: Vec<Drawn> = there.into_iter().filter(|(_, v)| !v.reshaped).map(|(j, _)| j).collect();
    if known.is_empty() { vec![d.clone()] } else { known }
}

/// A fixture with its steel at each of its places.
type Placed<'a> = (&'a Drawn, Vec<Vec<Solid>>);

/// Each fixture that is no block and no pair, at each of [`places_of`] it.
fn placed<'a>(drawn: &'a [Drawn], others: &'a [Drawn]) -> Vec<Placed<'a>> {
    let read = drawn.iter().filter(|d| !d.is_block()).chain(others);
    read.map(|d| (d, places_of(drawn, d).iter().map(steel_of).collect())).collect()
}

/// Where `j` stands deepest in another fixture of `all`, with its steel at `place`; `None` for a
/// place that is clear of all.
fn deepest_at<'a>(all: &[Placed<'a>], j: &Drawn, place: &[Solid]) -> Option<(f64, &'a Drawn)> {
    let rest = all.iter().filter(|(o, _)| o.name != j.name);
    let depths = rest.flat_map(|(o, its)| its.iter().flatten().flat_map(move |t| place.iter().map(move |s| (s.depth_in(t), *o))));
    depths.filter(|(deep, _)| *deep > TOL).max_by(|a, b| a.0.total_cmp(&b.0))
}

/// Each soft jaw of setup `declared`, by its name, with the places that it can have, and if each
/// one is clear of every other fixture. `bed` asks the soft jaw there, and at no place of its own.
pub(in super::super) fn soft_jaw_places(world: &World, declared: Option<&str>) -> Vec<(String, Vec<(Location, bool)>)> {
    let (drawn, _, others) = drawn_in(world, declared);
    let (drawn, all) = (&drawn, placed(&drawn, &others));
    let jaws = drawn.iter().filter(|d| d.is_soft_jaw());
    jaws.map(|j| (j.name.clone(), places_of(drawn, j).iter().map(|there| (there.at, deepest_at(&all, j, &steel_of(there)).is_none())).collect())).collect()
}

/// The soft jaws that have no place in the setup. A soft jaw has one place, so one of
/// [`places_of`] it must be clear of each other fixture at the same time: clear of one vise at one
/// place and of the next vise at another place is not clear. The one that is nearest to clear is
/// said. Another soft jaw is read at each of its own places. A block and a pair are not asked
/// here: [`in_a_box`] reads them at each place, and with the nest.
fn no_place<'a>(drawn: &'a [Drawn], others: &'a [Drawn]) -> Vec<Boxed<'a>> {
    let steel = placed(drawn, others);
    let mut all = Vec::new();
    for (j, places) in steel.iter().filter(|(d, _)| d.is_soft_jaw()) {
        // One place that is clear of all is `None` for the whole.
        let Some(hits) = places.iter().map(|place| deepest_at(&steel, j, place)).collect::<Option<Vec<_>>>() else { continue };
        if let Some((deep, o)) = hits.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
            all.push(boxed_in(j, Some(o), None, deep, o.called()));
        }
    }
    all
}

/// `b` stands `deep` in `whose`, the steel of `o` where that can have an imported shape.
fn boxed_in<'a>(b: &'a Drawn, o: Option<&Drawn>, vise: Option<&'a Drawn>, deep: f64, whose: String) -> Boxed<'a> {
    let all_of_it = |o: &&Drawn| b.is_soft_jaw() || (o.def.vise.is_some() && (whose == BED || whose == o.called()));
    let pair = match o {
        // The vise is the one that is named as the piece.
        Some(o) if b.def.vise.is_some() => Some((b.name.clone(), o.name.clone())),
        _ => o.filter(all_of_it).map(|o| (o.name.clone(), b.name.clone())),
    };
    let other = o.map(|o| o.name.clone());
    let (mut what, advice) = if b.is_block() {
        InJaw { name: b.name.clone(), bar: b.bar, deep, whose }.words()
    } else {
        (format!("{} stands {deep:.3} mm in {whose}", b.called()), APART)
    };
    let shapes: Vec<&Drawn> = o.into_iter().chain([b]).filter(|d| d.reshaped).collect();
    let mut ways = "move the piece".to_owned();
    if shapes.iter().any(|d| d.is_block()) {
        ways.push_str(", or import the shape as it stands clear");
    }
    // The box round a vise or a nest is full, also where the shape has room for the piece.
    for d in shapes.iter().filter(|d| !d.is_block()) {
        ways.push_str(&format!(", or make {} by its sizes in CamCraft", d.called()));
    }
    match shapes[..] {
        [] => {}
        [d] => what.push_str(&format!(" ('{}' has an imported shape, and the depth is that of a box round it: {ways})", d.name)),
        _ => {
            let names: Vec<String> = shapes.iter().map(|d| format!("'{}'", d.name)).collect();
            what.push_str(&format!(" ({} have imported shapes, and the depth is that of the boxes round them: {ways})", names.join(" and ")));
        }
    }
    let at_a_vise = o.is_none_or(|o| o.def.vise.is_some() || o.is_soft_jaw());
    Boxed { name: &b.name, vise: vise.map(|v| v.name.as_str()), what, advice: if at_a_vise { advice } else { APART }, pair, other, deep }
}

/// Where `b` stands deepest in another fixture of the setup.
fn in_a_box<'a>(drawn: &'a [Drawn], others: &'a [Drawn], b: &'a Drawn) -> Option<Boxed<'a>> {
    let block = b.solid()?;
    let in_soft = |j: &Drawn| if j.reshaped || !b.is_block() { j.solid().map(|s| block.depth_in(&s)) } else { depth_in(&as_its_box(b)?, j) };
    let mut deepest: Option<Boxed> = None;
    for o in drawn.iter().chain(others).filter(|o| o.name != b.name) {
        // A soft jaw stands in its vise. A block is read from its own side.
        let in_place = (b.def.vise.is_some() && o.is_soft_jaw()) || (b.is_soft_jaw() && o.def.vise.is_some());
        if in_place || (!b.is_block() && o.is_block()) {
            continue;
        }
        // The hold is on the vise that has the soft jaw, else on the nearest one.
        let at_it = |v: &&Drawn| if o.is_soft_jaw() { v.def.vise.is_some() && answers_for(drawn, v, o) } else { v.def.vise.is_some() && v.name == o.name };
        let off = |v: &Drawn| (v.at.pos.x - o.at.pos.x).hypot(v.at.pos.y - o.at.pos.y).hypot(v.at.pos.z - o.at.pos.z);
        let near = drawn.iter().filter(at_it).min_by(|a, b| off(a).total_cmp(&off(b)));
        let mut steel: Vec<(f64, String, Option<&Drawn>)> = Vec::new();
        match (&o.def.vise, &o.def.mod_jaw) {
            (Some(p), _) if !o.reshaped => steel.extend(vise_steel(p, &o.at).iter().map(|(s, whose)| (block.depth_in(s), (*whose).to_owned(), near))),
            (_, Some(j)) if !o.reshaped => steel.extend(mod_jaw::deep_in(&block, j, &o.at).map(|deep| (deep, o.called(), None))),
            _ if o.is_soft_jaw() => {
                steel.extend(in_soft(o).map(|deep| (deep, o.called(), near)));
                steel.extend(against_the_jaw(drawn, o).iter().filter_map(|(j, v)| Some((in_soft(j)?, o.called(), Some(*v)))));
            }
            _ => steel.extend(o.solid().map(|s| (block.depth_in(&s), o.called(), near))),
        }
        for (deep, whose, vise) in steel {
            if deep > TOL && deepest.as_ref().is_none_or(|d| deep > d.deep) {
                deepest = Some(boxed_in(b, Some(o), vise, deep, whose));
            }
        }
    }
    deepest
}

/// Where the soft jaw `j` can stand on the machine, for each vise that it is drawn in. At a vise
/// with its sizes its back is against the face of the jaw that it is drawn in: the way there is
/// across the vise, by its real back. A vise with an imported shape says not where its jaws are,
/// so there it is all the steel from its back to the other end of that shape.
fn against_the_jaw<'a>(drawn: &'a [Drawn], j: &Drawn) -> Vec<(Drawn, &'a Drawn)> {
    let mut all = Vec::new();
    for v in drawn {
        let Some((p, own)) = v.def.vise.as_ref().zip(real_box(&v.at, j)) else { continue };
        if v.reshaped {
            let (Some(shape), Some(mine), Some(its)) = (real_box(&v.at, v), real_box(&j.at, j), real_box(&j.at, v)) else { continue };
            if boxes_meet(&own, &shape) {
                let min = Point3::new(mine.min.x, mine.min.y.min(its.min.y), mine.min.z);
                all.extend(with_box(j, &Aabb { min, max: mine.max }).map(|there| (there, v)));
            }
            continue;
        }
        let faces = vise_grip::jaws(p);
        for plus in [true, false] {
            let in_it = |s: &jaw::JawSteel| {
                let (min, max) = (Point3::new(-0.5 * p.width, s.across.0, s.up.0), Point3::new(0.5 * p.width, s.across.1, s.up.1));
                s.plus == plus && boxes_meet(&own, &Aabb { min, max })
            };
            if !jaw::steel(p).iter().any(in_it) {
                continue;
            }
            let way = if plus { faces.1 - own.max.y } else { faces.0 - own.min.y };
            let way = quat_rotate_point(v.at.rot, Point3::new(0.0, way, 0.0));
            let mut there = j.clone();
            there.at.pos = Point3::new(j.at.pos.x + way.x, j.at.pos.y + way.y, j.at.pos.z + way.z);
            all.push((there, v));
        }
    }
    all
}

/// All the steel of the vise `p` at `at`, which has the shape of its sizes, as boxes. What
/// stands on the bed goes down through it: a thin plate on the seam of the two is in one box.
fn vise_steel(p: &ViseParams, at: &Location) -> Vec<(Solid, &'static str)> {
    let along = around(0.0, p.width);
    let part = |across: Range, up: Range| Solid::new(at, Point3::new(along.0, across.0, up.0), Point3::new(along.1, across.1, up.1));
    let [_, across, up] = bed::bed(p);
    let mut parts: Vec<(Range, Range, &'static str)> = jaw::steel(p).iter().map(|j| (j.across, j.up, "a jaw")).collect();
    if matches!(p.style, ViseStyle::Standard) {
        parts.push(((across.0, across.0 + p.housing_length), (0.0, p.housing_height), "the screw housing of the vise"));
    }
    let mut all = vec![(part(across, up), BED)];
    for (wide, tall, whose) in parts {
        all.push((part(wide, tall), whose));
        let on_the_bed = (wide.0.max(across.0), wide.1.min(across.1));
        if on_the_bed.1 > on_the_bed.0 {
            all.push((part(on_the_bed, (up.0, tall.1)), whose));
        }
    }
    all
}

impl Drawn {
    /// What it is and its name, in words. What has no sizes here is read by the box round it.
    fn called(&self) -> String {
        let word = if self.def.vise.is_some() {
            "the vise"
        } else if self.is_soft_jaw() {
            "the soft jaw"
        } else if self.def.mod_jaw.is_some() {
            "the mod vise jaw"
        } else if self.bar {
            "the parallels"
        } else if self.is_block() {
            "the block"
        } else {
            "the box round the fixture"
        };
        format!("{word} '{}'", self.name)
    }
}
