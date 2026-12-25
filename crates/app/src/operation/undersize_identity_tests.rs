//! #8172 N19: a STEP model whose mesh carries no solid ranges (a file with
//! a sheet, or a solid that meshes open) still names each facet's solid by
//! its face's body in the B-rep table, so two bodies never read as one.
//! Provenance: our own test over our own identity rule.

use std::sync::Arc;

use camcraft_geometry::face_ranges::FacetRange;

use super::*;
use crate::commands::{History, ImportModel};
use crate::geometry::brep_faces::{BodyKind, BodySpan, BrepFace, BrepFaces, FaceSurface};
use crate::geometry::{cube, Mesh, Point3};
use crate::operation::GeoSel;

/// Two cubes as one soup mesh (no solid ranges), each one face of its own
/// body in the table.
fn two_bodies() -> (World, usize) {
    let a = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
    let b = cube(Point3::new(20.0, 0.0, 0.0), Point3::new(30.0, 10.0, 10.0));
    let (na, nb) = (a.facets.len(), b.facets.len());
    let facets: Vec<_> = a.facets.iter().chain(b.facets.iter()).copied().collect();
    let face = |body: u32| BrepFace { surface: FaceSurface::Other, forward: true, edges: Vec::new(), body };
    let span = |facets: std::ops::Range<usize>, f: usize| BodySpan { kind: BodyKind::Sheet, facets, faces: f..f + 1, edges: 0..0 };
    let table = BrepFaces {
        ranges: vec![FacetRange { start: 0, end: na, face: 0 }, FacetRange { start: na, end: na + nb, face: 1 }],
        faces: vec![face(0), face(1)],
        edges: Vec::new(),
        bodies: vec![span(0..na, 0), span(na..na + nb, 1)],
        chord_mm: 0.01,
    };
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)).with_brep_faces(Some(Arc::new(table))));
    (world, na + nb)
}

#[test]
fn two_bodies_of_a_step_table_without_solid_ranges_are_two_solids() {
    let (world, n) = two_bodies();
    let e = model::find_by_name(&world, "part").expect("part");
    assert!(crate::mesh_solids::of(&world, &e).is_empty(), "the mesh carries no solid ranges");
    assert!(crate::brep_faces::of(&world, &e).is_some(), "the table is kept");
    let mut p = crate::operation::seed_params(1);
    let OpParams::Contour { stock_to_leave, .. } = &mut p else { panic!("seed 1 is a Contour") };
    *stock_to_leave = -0.3;
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Vertex(0) }]);
    let id = pick_identity(&world, &src, &p, n);
    let (a, b) = (id.face[0].expect("a has a face"), id.face[n - 1].expect("b has a face"));
    assert_eq!((a.1, b.1), (0, 1), "faces of the table");
    assert_ne!(a.0, b.0, "two bodies are two solids: {id:?}");
}
