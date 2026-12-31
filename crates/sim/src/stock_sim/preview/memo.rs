//! What the marching eye remembers, so that near rays do not search the
//! tables of the field again: the corners and the bricks read last, for one
//! thread, and the columns of the shell, for all the threads and pictures of
//! one playback. Each holds the values of the field as they are, so the
//! picture is the same with and without them.
//! Provenance: our own tables; a direct-mapped cache is textbook.

use std::sync::{Arc, OnceLock};

use crate::geometry::Triangle;
use crate::stock_sim::field::{brick_of, cell_of, center_of, SdfField};

/// The lattice corners that the rays read last. Rays that are near each
/// other read the same cells, and each read of the field is a search in its
/// tables. A corner has one slot, by its place in a block of 32 x 32 x 16
/// cells, so a block has no two corners in one slot. A slot holds the values
/// of the field as they are: the picture is the same with and without it.
pub(crate) struct Memo(Vec<([i32; 3], (f64, f64))>);

impl Memo {
    pub fn new() -> Self {
        // No cell has this key: a point there is not in any world box.
        Self(vec![([i32::MIN; 3], (f64::NAN, f64::NAN)); 1 << 14])
    }

    fn slot(k: [i32; 3]) -> usize {
        ((k[0] & 31) | (k[1] & 31) << 5 | (k[2] & 15) << 10) as usize
    }

    pub fn get(&self, key: [i32; 3]) -> Option<(f64, f64)> {
        self.0.get(Self::slot(key)).filter(|(have, _)| *have == key).map(|(_, v)| *v)
    }

    pub fn put(&mut self, key: [i32; 3], value: (f64, f64)) {
        if let Some(slot) = self.0.get_mut(Self::slot(key)) {
            *slot = (key, value);
        }
    }
}

type Brick = [f64; crate::stock_sim::field::BRICK3];

/// The bricks of the two layers that were read last, one slot for each place
/// in a block of 8 x 8 x 4 bricks.
pub(crate) struct Bricks<'a>(Vec<([i32; 3], Option<&'a Brick>, Option<&'a Brick>)>);

impl<'a> Bricks<'a> {
    pub fn new() -> Self {
        Self(vec![([i32::MIN; 3], None, None); 1 << 8])
    }

    /// The magnitude and the cut of cell `key`, as `mag_at` and `cut_at` give them.
    pub fn read(&mut self, f: &'a SdfField, key: [i32; 3]) -> (f64, f64) {
        let at = brick_of(key);
        let slot = ((at[0] & 7) | (at[1] & 7) << 3 | (at[2] & 3) << 6) as usize;
        let Some(slot) = self.0.get_mut(slot) else { return (f.mag_at(key), f.cut_at(key)) };
        if slot.0 != at {
            *slot = (at, f.brick_of_mesh(at), f.brick_of_cuts(at));
        }
        (f.mag_in(slot.1, key), SdfField::cut_in(slot.2, key))
    }
}

/// The most columns that are kept: a finer grid scans its columns as before.
const MOST: usize = 1 << 22;

/// The crossings of the shell at each column of cells over the stock, each
/// scanned one time, by the thread that asks first. Cuts do not change the
/// shell, so they serve each picture of a playback.
#[derive(Debug)]
pub struct Columns {
    mesh: Arc<Vec<Triangle>>,
    cell: f64,
    from: [i32; 2],
    size: [usize; 2],
    all: Vec<OnceLock<Option<Vec<f64>>>>,
}

impl Columns {
    #[must_use]
    pub fn new(f: &SdfField) -> Self {
        let (b, cell) = (f.bounds(), f.cell());
        let pad = f.cap() + 3.0 * cell;
        let (from, to) = ([b.min.x, b.min.y].map(|v| cell_of(v - pad, cell)), [b.max.x, b.max.y].map(|v| cell_of(v + pad, cell)));
        let side = |k: usize| usize::try_from(i64::from(to[k]) - i64::from(from[k]) + 1).unwrap_or(0);
        let mut size = [side(0), side(1)];
        if size[0].checked_mul(size[1]).is_none_or(|n| n > MOST) {
            size = [0, 0];
        }
        Self { mesh: Arc::clone(&f.mesh), cell, from, size, all: (0..size[0] * size[1]).map(|_| OnceLock::new()).collect() }
    }

    /// Whether these are the columns of `f`: the same shell on the same grid.
    #[must_use]
    pub fn are_of(&self, f: &SdfField) -> bool {
        Arc::ptr_eq(&self.mesh, &f.mesh) && self.cell == f.cell()
    }

    /// `shell_crossings` at the centre of the column `key` of `f`, the field
    /// that these are of. `None` for a column that is not kept.
    pub(crate) fn crossings(&self, f: &SdfField, key: [i32; 2]) -> Option<&Option<Vec<f64>>> {
        let place = |k: usize| usize::try_from(i64::from(key[k]) - i64::from(self.from[k])).ok().filter(|i| *i < self.size[k]);
        let slot = self.all.get(place(0)? + place(1)? * self.size[0])?;
        Some(slot.get_or_init(|| f.shell_crossings(center_of(key[0], self.cell), center_of(key[1], self.cell))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_is_answered_for_its_own_cell_only() {
        let mut memo = Memo::new();
        let (a, b) = ([3, -4, 5], [3 + 32, -4, 5]);
        assert_eq!(Memo::slot(a), Memo::slot(b), "two cells of one slot");
        assert_eq!(memo.get(a), None);
        memo.put(a, (1.5, -2.0));
        assert_eq!((memo.get(a), memo.get(b)), (Some((1.5, -2.0)), None));
        memo.put(b, (7.0, 8.0));
        assert_eq!((memo.get(a), memo.get(b)), (None, Some((7.0, 8.0))));
        // Each corner of a block of 32 x 32 x 16 cells has a slot of its own, also over a zero.
        let mut all: Vec<usize> = (-7..25).flat_map(|x| (-9..23).flat_map(move |y| (-3..13).map(move |z| Memo::slot([x, y, z])))).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 1 << 14);
    }

    #[test]
    fn the_columns_and_the_bricks_answer_as_the_field_does() {
        use crate::geometry::Point3;
        use crate::stock_sim::Stock;
        let block = |x: f64| Stock::field_box(Point3::new(0.0, 0.0, 0.0), Point3::new(x, 10.0, 5.0), 0.5, 3).expect("builds");
        let (stock, other) = (block(20.0), block(20.0));
        let f = stock.field().expect("a field");
        let columns = Columns::new(f);
        assert!(columns.are_of(f) && !columns.are_of(other.field().expect("a field")), "the shell itself, not one that looks like it");
        let mut bricks = Bricks::new();
        for key in (-9..50).step_by(3).flat_map(|x| (-9..30).step_by(2).flat_map(move |y| (-9..19).map(move |z| [x, y, z]))) {
            assert_eq!(bricks.read(f, key), (f.mag_at(key), f.cut_at(key)), "{key:?}");
            if let Some(have) = columns.crossings(f, [key[0], key[1]]) {
                assert_eq!(*have, f.shell_crossings(center_of(key[0], 0.5), center_of(key[1], 0.5)), "{key:?}");
            }
        }
        assert!(columns.crossings(f, [3, 3]).is_some_and(|c| c.as_ref().is_some_and(|z| z.len() == 2)) && columns.crossings(f, [1000, 0]).is_none());
    }
}
