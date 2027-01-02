//! What the holders beside a plain vise have of the stock (#9505): plain soft jaws and
//! the blocks of a mod vise. The reading is that of a vise jaw ([`super::of_jaws`]),
//! asked where the holder touches on each side: it can only add a word.
//! Provenance: our own design over `held_stock`.

use std::cell::OnceCell;

use super::{ENOUGH, Grip, Scene, at_jaw, region};
use crate::geometry::{Point3, transform_point};
use crate::held_stock::{Plan, Range};
use crate::modvise::JawParams;
use crate::schema::Location;
use crate::vise_grip::around;

/// A jaw with one flat face, in a frame: its heights, its width along, and whether it
/// is on the +y side of the stock.
pub(in crate::seat_check) type Side = (Range, Range, bool);

/// One jaw: its face at `face` across `plan`, and the stock `into` (1 or -1) from it.
fn of_face(s: &Scene, plan: &Plan, (z, wide): (Range, Range), (face, into): (f64, f64), tall: bool) -> Grip {
    let kept = OnceCell::new();
    let mut grip = at_jaw(s, plan, (z, wide), (face, into), &kept, false);
    if grip == Grip::Held {
        grip = at_jaw(s, plan, (z, wide), (face, into), &kept, true);
    }
    // Jaws that are themselves this low are made to hold so little.
    if grip == Grip::Held && tall && z.1 - z.0 > ENOUGH {
        grip = region::height_at(s, plan, (z, wide), (face, into)).unwrap_or(Grip::Held);
    }
    grip
}

/// The worst of the jaws `sides` in the frame `plan`, each at the face of the stock.
/// `tall`: the height of the stock in them is judged too.
pub(in crate::seat_check) fn of_sides(s: &Scene, plan: &Plan, sides: &[Side], tall: bool) -> Grip {
    let side = |&(z, wide, far): &Side| {
        let on = s.held.faces(plan, z, wide).ok().flatten()?;
        Some(of_face(s, plan, (z, wide), if far { (on.1, -1.0) } else { (on.0, 1.0) }, tall))
    };
    Grip::worst(sides.iter().filter_map(side))
}

/// The better of two jaws on one side: one that holds is enough.
fn best(a: Grip, b: Grip) -> Grip {
    match (a, b) {
        (Grip::Held, _) | (_, Grip::Held) => Grip::Held,
        (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.max(b)),
        (Grip::Small(a), Grip::Unread) | (Grip::Unread, Grip::Small(a)) => Grip::Small(a),
        (Grip::Unread, Grip::Unread) => Grip::Unread,
    }
}

/// Mod vise blocks that touch the stock: the worse of its two sides, each with the
/// best block on it.
pub(in crate::seat_check) fn of_blocks(s: &Scene, blocks: &[(&Location, &JawParams)]) -> Grip {
    let toward = |at: &Location| {
        let d = transform_point(Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 0.0), at.rot);
        (d.x, d.y)
    };
    let Some(first) = blocks.first().map(|b| toward(b.0)) else { return Grip::Held };
    let mut sides: [Option<Grip>; 2] = [None, None];
    for &(at, jaw) in blocks {
        let Some(plan) = Plan::of(at) else { continue };
        let (z, wide) = ((at.pos.z, at.pos.z + jaw.jaw_height), around(jaw.centre_x(), jaw.jaw_width));
        let Some(on) = s.held.faces(&plan, z, wide).ok().flatten() else { continue };
        let grip = of_face(s, &plan, (z, wide), (on.0, 1.0), true);
        let d = toward(at);
        let side = &mut sides[usize::from(d.0 * first.0 + d.1 * first.1 < 0.0)];
        *side = Some(side.map_or(grip, |held| best(held, grip)));
    }
    Grip::worst(sides.into_iter().flatten())
}
