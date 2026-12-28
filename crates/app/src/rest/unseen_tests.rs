//! Pins of #9373 on the pieces of a facet that no column has. The jobs are in
//! `tests/drill_prior/carried_rib_9373.rs`. Provenance: our own synthetic fixtures.

use super::*;

fn grid() -> Dexel {
    Dexel::block(0.0, 0.0, 10.0, 10.0, 5.0, 1.0).expect("grid")
}

/// A strip between two rows of centres is given back whole, and it keeps its slope.
#[test]
fn a_facet_between_the_centres_is_given_in_full() {
    let slope = |x: f64, y: f64| Point3::new(x, y, 5.0 + 0.1 * x);
    let facet = [slope(1.0, 2.6), slope(9.0, 2.6), slope(9.0, 3.4)];
    let all = pieces(facet, &grid(), false);
    assert!((all.iter().map(|p| extent(p)).sum::<f64>() - 3.2).abs() < 1e-9, "{all:?}");
    assert!(all.iter().flatten().all(|p| (p.z - 5.0 - 0.1 * p.x).abs() < 1e-9));
}

/// A cell whose centre the facet covers has a column with the facet: it is not asked.
#[test]
fn a_cell_with_a_covered_centre_is_not_asked() {
    let all = pieces([Point3::new(0.0, 0.0, 5.0), Point3::new(10.0, 0.0, 5.0), Point3::new(0.0, 10.0, 5.0)], &grid(), false);
    // Only the ten cells on the long side: the line goes through their centres.
    assert_eq!(all.len(), 10, "{all:?}");
    let each = pieces([Point3::new(0.0, 0.0, 5.0), Point3::new(10.0, 0.0, 5.0), Point3::new(0.0, 10.0, 5.0)], &grid(), true);
    assert_eq!(each.len(), 55, "each cell that it touches");
}

/// A wall has no piece, and a facet outside the grid does not stop the read.
#[test]
fn a_wall_has_no_piece() {
    assert!(pieces([Point3::new(1.2, 0.0, 0.0), Point3::new(1.2, 9.0, 0.0), Point3::new(1.2, 9.0, 5.0)], &grid(), false).is_empty());
    assert!(pieces([Point3::new(20.0, 20.0, 0.0), Point3::new(21.0, 20.0, 0.0), Point3::new(21.0, 21.0, 5.0)], &grid(), false).is_empty());
}

#[test]
fn a_turn_is_taken_back() {
    let turn = crate::stock_sim::TiltTurn::from_matrix([[0.8, -0.6, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]], [3.0, -2.0, 7.0]).map(CarryTurn::Tilted).expect("turn");
    let p = unapply(&turn, turn.apply(Point3::new(1.0, 2.0, 3.0)));
    assert!((p.x - 1.0).abs() < 1e-12 && (p.y - 2.0).abs() < 1e-12 && (p.z - 3.0).abs() < 1e-12, "{p:?}");
}
