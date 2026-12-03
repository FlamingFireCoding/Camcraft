//! #3035: a cancel point inside the generators. With this thread's cancel
//! flag set (`camcraft_motion::cancel::Scope`), the waterline rings and the
//! 3D Pocket ladder stop at their next Z level with `GenError::Cancelled`
//! and emit no path. Without a scope, or with the flag clear, they cut as
//! before.
//!
//! Provenance: our own tests over our own generators; analytic box fixtures.
//!
//! Gate map: covers camcraft_motion::cancel, camcraft_motion::finishing3d, camcraft_motion::machining3d.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use camcraft_motion::cancel::Scope;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::finishing3d::{waterline, Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{pocket3d, Pocket3DParams};

/// A solid axis-aligned box as six quads, outward CCW.
fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let mut t = Vec::with_capacity(12);
    for (a, b, c, d) in [(4, 5, 7, 6), (0, 2, 3, 1), (0, 1, 5, 4), (2, 6, 7, 3), (1, 3, 7, 5), (2, 0, 4, 6)] {
        t.push(Triangle::new(v(a), v(b), v(c)));
        t.push(Triangle::new(v(a), v(c), v(d)));
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 6.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 9.0,
        bottom_z: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

fn pocket() -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -10.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
    }
}

fn flag(set: bool) -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(set))
}

#[test]
fn a_cancelled_waterline_stops_with_no_path() {
    let part = box_facets([-10.0, -10.0, 0.0], [10.0, 10.0, 10.0]);
    assert!(waterline(&part, &finish()).is_ok(), "the fixture cuts without a scope");
    let _scope = Scope::install(flag(true));
    assert_eq!(waterline(&part, &finish()), Err(GenError::Cancelled));
}

#[test]
fn a_cancelled_3d_pocket_stops_with_no_path() {
    let slab = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, -10.0]);
    let region = camcraft_motion::geometry::slice::project(&slab, 64).expect("footprint");
    {
        let _clear = Scope::install(flag(false));
        assert!(pocket3d(&slab, &region, &pocket()).is_ok(), "a clear flag cuts as before");
    }
    let _scope = Scope::install(flag(true));
    assert_eq!(pocket3d(&slab, &region, &pocket()), Err(GenError::Cancelled));
}
