//! The plate that a copy of a pattern folder stands on with the first place (#9212), and what the blocks of the other copies fill
//! past its edge (#9270).
//!
//! A copy that is as far away as the stock is wide has a block of its own. A nearer copy stands on the plate of the first place, for
//! two blocks beside each other are at least one block apart along an axis. After an earlier setup that proves nothing, and the reader
//! asks `rest::one_part` too (#9319). Past the edge of the plate a copy meets nothing, but for the block of another copy: a copy
//! between two blocks that touch stands on the two of them.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use super::copies::{V, sub};

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// x0, x1, y0, y1.
pub(super) type Rect = [f64; 4];

/// One plate holds the first place and the copy at `at`.
#[derive(Clone)]
pub(super) struct Plate {
    at: V,
    block: Rect,
    /// Where stock can stand as this copy sees it: its part of the plate of the first place, and the blocks beside it.
    parts: Vec<Rect>,
    bottom: f64,
}

/// The shift is shorter than the block along each axis.
pub(super) fn in_one_block(at: V, block: Rect) -> bool {
    at[0].abs() < block[1] - block[0] - SAME && at[1].abs() < block[3] - block[2] - SAME
}

/// The part of `block` that `block` moved by `v` fills.
fn met(block: Rect, v: V) -> Option<Rect> {
    let [x0, x1, y0, y1] = block;
    let m = [x0.max(x0 + v[0]), x1.min(x1 + v[0]), y0.max(y0 + v[1]), y1.min(y1 + v[1])];
    (m[1] - m[0] > SAME && m[3] - m[2] > SAME).then_some(m)
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that can have a block of its own. `others`: the places of the program so far
    /// that have a block of their own.
    pub(super) fn of(at: V, others: &[V], block: Rect, bottom: f64) -> Option<Self> {
        // The first place is at `-at` as this copy sees it.
        let mut parts = vec![met(block, sub([0.0; 3], at)).filter(|_| in_one_block(at, block))?];
        for r in others.iter().filter_map(|c| met(block, sub(*c, at))) {
            if !parts.iter().any(|b| holds(*b, r)) {
                parts.push(r);
            }
        }
        Some(Self { at, block, parts, bottom })
    }

    pub(super) fn parts(&self) -> &[Rect] {
        &self.parts
    }

    /// The box round all of [`Self::parts`].
    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let none = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        let [x0, x1, y0, y1] = self.parts.iter().fold(none, |b, p| [b[0].min(p[0]), b[1].max(p[1]), b[2].min(p[2]), b[3].max(p[3])]);
        (x0, x1, y0, y1)
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> impl Iterator<Item = f64> {
        self.at.into_iter().chain(self.block).chain([self.bottom, self.parts.len() as f64]).chain(self.parts.iter().flatten().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Rect = [-50.0, 50.0, -20.0, 20.0];

    fn plate(at: f64, others: &[f64]) -> Option<Plate> {
        let others: Vec<V> = others.iter().map(|y| [0.0, *y, 0.0]).collect();
        Plate::of([0.0, at, 0.0], &others, BLOCK, 0.0)
    }

    #[test]
    fn a_copy_sees_the_first_plate_and_each_block_that_reaches_it() {
        let parts = |at, others: &[f64]| plate(at, others).expect("on the plate").parts().to_vec();
        assert_eq!(parts(-20.0, &[]), [[-50.0, 50.0, 0.0, 20.0]], "one plate: air past its edge");
        assert_eq!(parts(-20.0, &[-40.0]), [[-50.0, 50.0, 0.0, 20.0], [-50.0, 50.0, -20.0, 0.0]], "two blocks that touch");
        assert_eq!(parts(-30.0, &[-60.0]), [[-50.0, 50.0, 10.0, 20.0], [-50.0, 50.0, -20.0, -10.0]], "20 mm of air between them");
        assert_eq!(parts(0.0, &[-40.0]), [BLOCK], "the first place sees its own block");
        assert!(plate(-40.0, &[-40.0]).is_none(), "a block of its own");
    }

    #[test]
    fn the_box_round_the_parts_holds_the_block_beside() {
        assert_eq!(plate(-20.0, &[-40.0]).expect("plate").bounds(), (-50.0, 50.0, -20.0, 20.0));
        assert_eq!(plate(-20.0, &[]).expect("plate").bounds(), (-50.0, 50.0, 0.0, 20.0));
    }

    #[test]
    fn a_block_beside_is_in_the_key() {
        let key = |others: &[f64]| plate(-20.0, others).expect("plate").numbers().collect::<Vec<_>>();
        assert_ne!(key(&[]), key(&[-40.0]));
    }
}
