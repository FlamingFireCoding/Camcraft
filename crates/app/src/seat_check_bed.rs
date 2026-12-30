//! A block, a pair of parallels, a soft jaw or a fixture from a file that stands in the bed of a
//! built-in vise (#9674, #10061, #10164, `seat_check`): the steel under the floor, down to the
//! table. No steel can stand there on a machine. It stands on the floor, higher than it is
//! drawn, and a program that clears the drawn one can cut into the real one.
//!
//! - **One rule for each vise**: with plain jaws, with soft jaws, with no stock in it,
//!   tilted, or beside a stock that cannot be read. So it is asked here, one time, after
//!   the seat was judged, and not in one of its paths.
//! - **The shape as it is drawn** (#10164, [`depth`]): the facets of the piece, never its sizes.
//!   An import over a block keeps the sizes of the old block. So a bar of a pair, a notch
//!   and a leg of a fixture are each read where they are, and no box stands for them.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] on an axis of the vise is
//!   none. A block that stands on the floor, against a side of the vise, or under the
//!   vise has no finding.
//! - **The depth is a height**: from the lowest to the highest steel of the piece between the
//!   floor and the underside of the vise, where it is over the bed.
//! - **A soft jaw is asked where it stands on the machine** (#9983, [`stands_at`]): against the jaw
//!   that it is drawn in. It has one place in the whole setup, and that is the one of
//!   `seat_check_by_a_box`. It is held where no place is clear of every other fixture and one of
//!   them is in a bed.
//! - **A vise with an imported shape has no known bed** (#9983, [`Vise::steel`]): its old sizes say
//!   nothing. A piece in the old bed is held only where the two real shapes share steel. A piece
//!   in that steel away from the old bed, and a soft jaw, which belongs in such a vise, are said
//!   and not held. Where the meshes cannot tell, the post says that nothing checked the two.
//! - **One fault, one time**: what `seat_check_in_a_jaw` has said of a piece in the bed is not
//!   said again ([`judge`]). It also keeps the holds of the old sizes that this rule lets go.
//! - **Not read here**: a strap clamp, a plate, a rotary subplate, a chuck and a mod vise.
//! - **Not read here**: the jaws, and the step of a grip jaw. `seat_check_in_a_jaw` asks them
//!   for each vise in the same way, and says it with [`say`].
//!
//! Provenance: our own geometry over the profiles of `vise::mesh` and
//! `vise::self_centering`; the cut at a plane is the one of
//! `seat_check_shims`.

use std::rc::Rc;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::steel::is_reshaped;
use super::{Finding, HOLDS_NOTHING, Level, NOT_CHECKED, OFF_THE_STOCK, Step, finding, in_a_jaw, is_plain};
use crate::accessory::Accessory;
use crate::fixture_clash::{Solid, place};
use crate::geometry::{Point3, Triangle, transform_point};
use crate::held_stock::{Range, TOL};
use crate::schema::{FixtureDef, Location};
use crate::vise::{ViseParams, ViseStyle};
use crate::{fixture, model};

#[path = "seat_check_bed_read.rs"]
mod facets;

pub(super) use facets::cut;
use facets::{Read, read};

/// A block by its sizes: length, width, height.
type Sizes = [f64; 3];

/// `what` at `at` as blocks, each with its own place: a block is one, and a pair of parallels
/// is its two bars. Nothing for each other accessory.
pub(super) fn blocks_of(what: &Accessory, at: &Location) -> Vec<(Sizes, Location)> {
    match *what {
        Accessory::Block { length, width, height } => vec![([length, width, height], *at)],
        Accessory::Parallels { height, thickness, length, spacing } => [-0.5, 0.5]
            .map(|side| {
                let pos = transform_point(Point3::new(0.0, side * (spacing + thickness), 0.0), at.pos, at.rot);
                ([length, thickness, height], Location { pos, ..*at })
            })
            .into(),
        _ => Vec::new(),
    }
}

/// A piece that can stand in the bed: its name, what it is, its facets in its own frame, and
/// where it stands.
struct Piece {
    name: String,
    noun: &'static str,
    facets: Arc<[Triangle]>,
    at: Location,
    /// It is a soft jaw that can stand at more than one vise.
    many: bool,
}

/// A vise, and where it stands.
struct Vise {
    name: String,
    p: ViseParams,
    at: Location,
    /// Its real steel in the setup, where a model was imported over it.
    steel: Option<Vec<Triangle>>,
}

/// A piece in the bed of a vise.
pub(super) struct InBed {
    vise: Rc<Vise>,
    piece: Rc<Piece>,
    says: Says,
}

/// What is known of a piece in the bed.
#[derive(Clone, Copy, PartialEq)]
enum Says {
    /// So much of its height is in the bed, mm.
    Deep(f64),
    /// It is in the real steel of a vise with an imported shape.
    InSteel,
    /// The same away from the old bed, or a soft jaw: it is said, and not held.
    Drawn,
    /// It can be in that steel, and nothing tells.
    Unread,
}

impl InBed {
    /// Is it the hold on the piece `piece` at the vise `vise`?
    pub(super) fn holds(&self, vise: &str, piece: &str) -> bool {
        matches!(self.says, Says::Deep(_) | Says::InSteel) && self.vise.name == vise && self.piece.name == piece
    }
}

/// What a fixture that is asked here is called; `None` for one that is not asked.
fn noun_of(def: &FixtureDef) -> Option<&'static str> {
    match def.accessory {
        Some(Accessory::Block { .. }) => Some("block"),
        Some(Accessory::Parallels { .. }) => Some("parallels"),
        Some(Accessory::StepBlock { .. }) => Some("step block"),
        Some(Accessory::SoftJaw { .. }) => Some("soft jaw"),
        _ => is_plain(def).then_some("fixture"),
    }
}

/// Each piece of setup `declared` in the bed of a vise.
pub(super) fn found(world: &World, declared: Option<&str>) -> Vec<InBed> {
    let (mut vises, mut pieces) = (Vec::new(), Vec::new());
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let at = model::transform_of(world, &e).unwrap_or_default();
        let drawn = model::facets_of(world, &e).filter(|f| !f.is_empty());
        if let Some(p) = &def.vise {
            let steel = drawn.filter(|_| is_reshaped(world, &e, &def)).map(|f| f.iter().map(|t| place(*t, at)).collect());
            vises.push(Rc::new(Vise { name, p: p.clone(), at, steel }));
        } else if let Some(noun) = noun_of(&def) {
            // With no shape at all, its sizes are what there is.
            let made = || def.accessory.as_ref().and_then(|a| a.mesh().ok()).map(Arc::from);
            pieces.extend(drawn.or_else(made).map(|facets| Piece { name, noun, facets, at, many: false }));
        }
    }
    if !vises.is_empty() && pieces.iter().any(|p| p.noun == "soft jaw") {
        let places = in_a_jaw::soft_jaw_places(world, declared);
        for piece in &mut pieces {
            let Some((_, places)) = places.iter().find(|(name, _)| *name == piece.name) else { continue };
            (piece.at, piece.many) = (stands_at(&vises, piece, places), places.len() > 1);
        }
    }
    let pieces: Vec<Rc<Piece>> = pieces.into_iter().map(Rc::new).collect();
    let mut all = Vec::new();
    for vise in &vises {
        for piece in &pieces {
            let read = read(&vise.p, &vise.at, &piece.facets, &piece.at);
            let says = match (&vise.steel, read) {
                (Some(steel), read) => in_steel(steel, piece, matches!(read, Read::Deep(_))),
                (None, Read::Deep(deep)) => Some(Says::Deep(deep)),
                (None, Read::Open) => Some(Says::Unread),
                (None, Read::Clear) => None,
            };
            all.extend(says.map(|says| InBed { vise: vise.clone(), piece: piece.clone(), says }));
        }
    }
    all
}

/// Where the soft jaw `piece` stands, of its `places`, each with the word if it is clear of every
/// other fixture: at a clear one. Where there is none, at the one that is the least deep in a bed.
fn stands_at(vises: &[Rc<Vise>], piece: &Piece, places: &[(Location, bool)]) -> Location {
    if let Some((at, _)) = places.iter().find(|(_, clear)| *clear) {
        return *at;
    }
    let deepest = |at: &Location| vises.iter().filter(|v| v.steel.is_none()).filter_map(|v| depth(&v.p, &v.at, &piece.facets, at)).reduce(f64::max);
    let in_a_bed = places.iter().filter_map(|(at, _)| Some((deepest(at)?, *at)));
    let least = in_a_bed.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at)| at);
    least.or(places.first().map(|(at, _)| *at)).unwrap_or(piece.at)
}

/// Is `piece` in `steel`, the real shape of a vise? `None` where the two are clear. `in_the_bed`:
/// is it in the bed that the old sizes of the vise make?
fn in_steel(steel: &[Triangle], piece: &Piece, in_the_bed: bool) -> Option<Says> {
    let body: Vec<Triangle> = piece.facets.iter().map(|t| place(*t, piece.at)).collect();
    let (body, steel) = (Solid::new(&body), Solid::new(steel));
    if body.clash(&steel, TOL).is_some() {
        // A soft jaw stands against a jaw that nobody knows the place of.
        return Some(if in_the_bed && piece.noun != "soft jaw" { Says::InSteel } else { Says::Drawn });
    }
    body.unread(&steel, TOL).then_some(Says::Unread)
}

/// Say what is in the bed of each vise of setup `setup`, whose stock is from `from`: in the hold
/// that its vise has already, else in one of its own. `told` are the vises and the pieces that a
/// hold has named in the bed.
pub(super) fn judge(found: &[InBed], told: &[(String, String)], (setup, from): (&str, &str), out: &mut Vec<Finding>) {
    for InBed { vise, piece, says } in found {
        // A soft jaw with no clear place is one fault, at whatever vise it was said.
        let same = |(v, p): &(String, String)| (*v == vise.name && *p == piece.name) || (piece.many && [v, p].contains(&&piece.name));
        if told.iter().any(same) {
            continue;
        }
        let named = format!("the {} '{}' {}", piece.noun, piece.name, if piece.noun == "parallels" { "stand" } else { "stands" });
        let on = (vise.name.as_str(), setup, from);
        match says {
            Says::Deep(deep) => {
                let advice = format!("lift the {} out of the bed of the vise", piece.noun);
                say(out, on, format!("{named} {deep:.3} mm in the bed of the vise"), &advice, |steps: &[Step]| still_in(steps, vise, piece));
            }
            Says::InSteel => {
                let advice = format!("move the {} out of the steel of the vise", piece.noun);
                say(out, on, format!("{named} in the steel of the vise, which has an imported shape"), &advice, |_| true);
            }
            // `seat_check_in_a_jaw` says it of a block and of a pair.
            Says::Drawn | Says::Unread if vise.steel.is_some() && ["block", "parallels"].contains(&piece.noun) => {}
            Says::Drawn => {
                let what = format!("it is drawn in the steel of the vise '{}', which has an imported shape: compare the two with the machine", vise.name);
                out.push(finding(&piece.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
            }
            Says::Unread => {
                let what = unchecked(&vise.name, if vise.steel.is_some() { &vise.name } else { &piece.name });
                if !out.iter().any(|f| f.fixture == piece.name && f.setup == setup && f.what == what) {
                    out.push(finding(&piece.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
                }
            }
        }
    }
}

/// The words for a piece at the vise `vise` where the imported shape of `shape` tells nothing.
pub(super) fn unchecked(vise: &str, shape: &str) -> String {
    format!("it stands at the vise '{vise}', and '{shape}' has an imported shape: nothing checked if the two are in each other")
}

/// Is `f` the hold on the seat of the vise `vise` of `setup`?
pub(super) fn is_hold_on(f: &Finding, vise: &str, setup: &str) -> bool {
    f.level == Level::Hold && f.kind == OFF_THE_STOCK && f.setup == setup && f.fixture == vise
}

/// Say `what` of a block in the steel of `vise`: in the hold that the vise has already, else in
/// one of its own. `still`: does the block stand in that steel after these steps too?
pub(super) fn say(out: &mut Vec<Finding>, (vise, setup, from): (&str, &str, &str), what: String, advice: &str, still: impl Fn(&[Step]) -> bool) {
    // The hold on a vise that is beside the stock is a finding of its own. It offers no seat
    // where this one says that the vise cannot be seated.
    let beside = |f: &&mut Finding| f.kind == HOLDS_NOTHING && f.setup == setup && f.fixture == vise;
    for f in out.iter_mut().filter(beside) {
        f.refusal.get_or_insert_with(|| advice.into());
        f.steps.clear();
    }
    let Some(f) = out.iter_mut().find(|f| is_hold_on(f, vise, setup)) else {
        let mut f = finding(vise, setup, from, Level::Hold, OFF_THE_STOCK, what);
        f.refusal = Some(advice.into());
        out.push(f);
        return;
    };
    f.what = format!("{}, {what}", f.what);
    // No word of the user covers a block that cannot stand where it is.
    f.hang = None;
    // The seat stays only where it takes the vise and the block apart. A refusal that is
    // there already has the first word.
    if f.refusal.is_none() && still(&f.steps) {
        f.refusal = Some(advice.into());
        f.steps.clear();
    }
}

/// Does the piece stand in the bed after `steps` too?
fn still_in(steps: &[Step], vise: &Vise, piece: &Piece) -> bool {
    let (mut p, mut at, mut stands) = (&vise.p, &vise.at, &piece.at);
    for s in steps {
        match s {
            Step::Vise(n, to) if *n == vise.name => p = to,
            Step::Move(n, to) if *n == vise.name => at = to,
            Step::Move(n, to) if *n == piece.name => stands = to,
            _ => {}
        }
    }
    depth(p, at, &piece.facets, stands).is_some()
}

/// The bed in the frame of its vise: along the jaws, across them, and up.
pub(super) fn bed(p: &ViseParams) -> [Range; 3] {
    let across = match p.style {
        ViseStyle::Standard => (p.jaw_body_depth - p.length, p.jaw_body_depth),
        ViseStyle::SelfCentering(_) => (-0.5 * p.length, 0.5 * p.length),
    };
    // The frame of a vise with a grip step is on the step, and its floor is lower.
    let floor = -p.seat_height();
    [(-0.5 * p.width, 0.5 * p.width), across, (floor - p.base_height, floor)]
}

/// How much of the height of a body stands in the bed of the vise `p` at `at`; `None` for no
/// more than a touch, and for a mesh that does not tell ([`Read::Open`]).
pub(super) fn depth(p: &ViseParams, at: &Location, facets: &[Triangle], stands: &Location) -> Option<f64> {
    if let Read::Deep(deep) = read(p, at, facets, stands) { Some(deep) } else { None }
}
