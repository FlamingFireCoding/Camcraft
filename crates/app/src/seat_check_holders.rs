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
use crate::seat_check::other::OPPOSITE;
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

/// Mod vise blocks that touch the stock: each block that has another one against it
/// counts, with the best of those that push its way; the worst of them. A block with none
/// against it, as a stop at a side, grips nothing and hushes nothing.
pub(in crate::seat_check) fn of_blocks(s: &Scene, blocks: &[(&Location, &JawParams)]) -> Grip {
    let toward = |at: &Location| {
        let d = transform_point(Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 0.0), at.rot);
        let long = d.x.hypot(d.y);
        (long > 1e-6).then_some((d.x / long, d.y / long))
    };
    let read: Vec<((f64, f64), Grip)> = blocks
        .iter()
        .filter_map(|&(at, jaw)| {
            let (dir, plan) = (toward(at)?, Plan::of(at)?);
            let (z, wide) = ((at.pos.z, at.pos.z + jaw.jaw_height), around(jaw.centre_x(), jaw.jaw_width));
            let on = s.held.faces(&plan, z, wide).ok().flatten()?;
            Some((dir, of_face(s, &plan, (z, wide), (on.0, 1.0), true)))
        })
        .collect();
    let dot = |a: (f64, f64), b: (f64, f64)| a.0 * b.0 + a.1 * b.1;
    let side = |way: (f64, f64)| read.iter().filter(|o| dot(way, o.0) > -OPPOSITE).map(|o| o.1).reduce(best);
    let mated = |way: (f64, f64)| read.iter().any(|o| dot(way, o.0) < OPPOSITE);
    Grip::worst(read.iter().filter(|o| mated(o.0)).filter_map(|o| side(o.0)))
}
