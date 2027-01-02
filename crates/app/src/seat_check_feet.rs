//! What a top has of the stock (#8587), over each of its feet.
//! Provenance: our own design over the contact of `seat_check_grip`.

use super::{Contact, ENOUGH, Grip, region, scan};
use crate::held_stock::{Foot, Plan, TOL};
use crate::seat_check::Scene;

/// What a top at the height `z`, with the feet `feet`, has of the stock: the best of its
/// feet that touch.
pub(in crate::seat_check) fn of_feet(s: &Scene, plan: &Plan, z: f64, feet: &[Foot]) -> Grip {
    let film = s.held.tol;
    let foot = |f: &Foot| -> Option<Grip> {
        s.held.heights(plan, *f).filter(|h| (h.0 - z).abs() <= film)?;
        let c = Contact { s, plan, foot: *f, z: (z - film, z + film), band: (z - film, z + film + 4.0 * TOL), top: Some(z) };
        // The contact of the stock itself, along and across. The section at `u` is read where
        // the stock touches over the other way, never at fixed places of the foot: a short
        // contact on a wide plate is between those.
        let on = [c.pieces(0, ENOUGH), c.pieces(1, ENOUGH)];
        // Is there material `d` mm over the top, over the contact in the section at `u`?
        let deep = |of: usize, u: f64, d: f64| {
            on[1 - of].iter().flat_map(|r| (0..17).map(move |k| r.0 + (r.1 - r.0) * (f64::from(k) + 0.5) / 17.0)).any(|v| {
                let (x, y) = if of == 0 { plan.world(u, v) } else { plan.world(v, u) };
                s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(|p| p.0 <= z + d && z + d <= p.1))
            })
        };
        // A foot that is itself narrow says its own width: that is all the stock stands on.
        let shadows = Grip::worst([0, 1].into_iter().map(|of| c.grip(&on[of], |u, d| deep(of, u, d))));
        // Where a shadow is narrow, its own reading has said what the contact is.
        let wide = on.iter().all(|p| scan::sum(p) > ENOUGH);
        Some(if shadows == Grip::Held && wide { region::of_region(&c, [f.0, f.1]) } else { shadows })
    };
    let all: Vec<Grip> = feet.iter().filter_map(foot).collect();
    all.iter().copied().reduce(|a, b| match (a, b) {
        (Grip::Held, _) | (_, Grip::Held) => Grip::Held,
        (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.max(b)),
        (g @ Grip::Small(_), _) | (_, g) => g,
    })
    .unwrap_or(Grip::Held)
}
