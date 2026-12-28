//! Do the jaws have a flat face of the stock between them (#9743, `seat_check`)? A
//! block that is not square to them touches each jaw on one edge. The two edges push
//! past each other, so the part turns or comes out under the cut.
//!
//! - **The contact decides, not the angle.** On each jaw it is the length along the
//!   jaws where the stock is within the contact of the seat check ([`Held::tol`]).
//! - **A turn must open the jaws.** To turn the stock one way presses the far end of
//!   one contact against the near end of the other. The distance between these ends
//!   is the lever ([`LEVER`]), and each way needs one. Two flat faces have it, and so
//!   does a flat face over a point, and a round: its two lines are opposite each other.
//!   Two edges that are apart along the jaws have it one way only, and two sharp
//!   edges that are opposite each other have none.
//! - **A round from a mesh has flats** that can miss each other. It is a round when
//!   its contacts are opposite within the friction of steel ([`APART`]), and the stock
//!   falls away from them on both sides as slowly as a round does ([`BLUNT`]).
//! - Not judged here: a nest, whose walls hold the part, and a stock that is tipped
//!   about the length of the jaws.
//!
//! Provenance: our own geometry over the faces of `held_stock`. A part that turns to
//! its narrowest width between flat jaws, and two contacts that hold when their line is
//! in both friction cones, are public knowledge of grasp mechanics (Goldberg 1993,
//! Nguyen 1988).

use crate::held_stock::{Held, Plan, Range, TOL};

/// The least lever that keeps the stock from a turn, mm. Two edges of a hexagon bar that
/// are opposite each other have 0.07 mm, a round of 10 mm has 0.9 mm.
const LEVER: f64 = 10.0 * TOL;
/// The most that the two contacts of a round are apart along the jaws, for each mm
/// between the jaws: a friction of 0.16, dry steel on steel. A round with 20 flats or
/// more is under it.
const APART: f64 = 0.16;
/// How far under the contact the shape of a round is read, for each mm between the jaws.
const DEPTH: f64 = 0.02;
/// How far a round goes on along the jaws there, to each side of its contact, for each
/// mm between them. A true round has 0.14, one with 20 flats 0.06 or more, and the edge
/// of an octagon 0.048 or less.
const BLUNT: f64 = 0.06;

/// The face of one jaw: its heights, and its length along the frame of the vise.
#[derive(Clone, Copy)]
pub(super) struct Face {
    pub z: Range,
    pub wide: Range,
}

/// What to say when the stock touches the two jaws `faces` (on the side of -y of `plan`,
/// and of +y) on edges only; `None` when they hold it, or do not both reach it.
///
/// # Errors
/// The exact stock cannot be read.
pub(super) fn on_edges(held: &Held, plan: &Plan, faces: [Face; 2]) -> Result<Option<String>, String> {
    let grid = held.pitch();
    if grid > 0.0 && !held.exact() && held.tol <= TOL {
        return Ok(None); // Faces that are known to a grid cell say nothing at this contact.
    }
    let jaws = [Jaw { held, plan, side: -1.0, face: faces[0] }, Jaw { held, plan, side: 1.0, face: faces[1] }];
    let (Some(low), Some(high)) = (jaws[0].out(faces[0].wide)?, jaws[1].out(faces[1].wide)?) else { return Ok(None) };
    let (a, b) = (jaws[0].along(low - held.tol)?, jaws[1].along(high - held.tol)?);
    // The columns of a cut stock can miss the ends of a contact.
    let lever = if held.exact() { LEVER + 1.5 * grid } else { LEVER };
    if (a.1 - b.0).min(b.1 - a.0) >= lever {
        return Ok(None);
    }
    let (wide, middle) = (low + high, |r: Range| 0.5 * (r.0 + r.1));
    let apart = (middle(a) - middle(b)).abs();
    if apart <= APART * wide {
        let depth = (DEPTH * wide).max(2.0 * held.tol);
        let blunt = |jaw: &Jaw, top: f64, on: Range| -> Result<bool, String> {
            let round = jaw.along(top - depth)?;
            Ok((middle(on) - round.0).min(round.1 - middle(on)) >= BLUNT * wide)
        };
        if blunt(&jaws[0], low, a)? && blunt(&jaws[1], high, b)? {
            return Ok(None);
        }
    }
    Ok(Some(format!("the jaws have no flat face of the stock, only two edges {apart:.3} mm apart along the jaws, so it can turn between them")))
}

/// What the user can do about it.
pub(super) const SQUARE: &str = "turn the part or the vise until a flat face of the stock lies along the jaws";

/// One jaw, on `side` of the frame.
struct Jaw<'a> {
    held: &'a Held,
    plan: &'a Plan,
    side: f64,
    face: Face,
}

impl Jaw<'_> {
    /// How far out the stock comes toward this jaw, over `along`.
    fn out(&self, along: Range) -> Result<Option<f64>, String> {
        let on = self.held.faces(self.plan, self.face.z, along)?;
        Ok(on.map(|on| if self.side < 0.0 { -on.0 } else { on.1 }))
    }

    /// From where to where along the jaw the stock comes out to `limit`.
    fn along(&self, limit: f64) -> Result<Range, String> {
        let (from, to) = self.face.wide;
        // The end that moves away from `fixed` until the stock between them is out there.
        let end = |fixed: f64, far: f64| -> Result<f64, String> {
            let (mut no, mut yes) = (fixed, far);
            while (yes - no).abs() > 0.25 * TOL {
                let mid = 0.5 * (no + yes);
                if self.out((fixed.min(mid), fixed.max(mid)))?.is_some_and(|out| out >= limit) {
                    yes = mid;
                } else {
                    no = mid;
                }
            }
            Ok(yes)
        };
        Ok((end(from, to)?, end(to, from)?))
    }
}
