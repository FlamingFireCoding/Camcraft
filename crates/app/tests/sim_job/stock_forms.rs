//! A stock of any form goes into the job: a cylinder along X or Y as an analytic cylinder
//! with its axis, a tilted one as a mesh that holds all of it, and a model stock as its mesh.
//! Provenance: the documents of `../sim_job.rs`, each with another stock.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{History, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_sim::sim_bundle::{AnalyticStockShape, LoadedStock};

use super::{Tmp, document, export, generate};

const H: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn job_stock(world: &World, h: &mut History, shape: StockShape, pos: Point3, rot: [f64; 4], tag: &str) -> LoadedStock {
    h.execute(world, SetStock::new(world, shape, Location { pos, rot }).expect("stock"));
    generate(world, h, "Outline");
    generate(world, h, "Again");
    let tmp = Tmp::new(tag);
    export(world, &tmp.join("job")).stock
}

#[test]
fn a_cylinder_stock_along_x_or_y_is_analytic_with_its_axis_and_its_true_box() {
    // The setup of `document` is flipped over X: the stock turns with the part, Y to -Y and
    // Z from the flipped side. A quarter turn about Y lays the axis along X, about X along Y.
    let shape = StockShape::Cylinder { diameter: 40.0, height: 60.0 };
    for (rot, axis, tag) in [([0.0, H, 0.0, H], 0, "along-x"), ([0.0, -H, 0.0, H], 0, "against-x"), ([H, 0.0, 0.0, H], 1, "along-y")] {
        let (world, mut h) = document();
        let LoadedStock::Analytic(a) = job_stock(&world, &mut h, shape.clone(), Point3::new(-30.0, 5.0, 2.0), rot, tag) else {
            panic!("{tag}: a cylinder along an axis is analytic")
        };
        assert_eq!(a.shape, AnalyticStockShape::Cylindrical, "{tag}");
        let e = a.extents_mm.expect("extents");
        for k in 0..3 {
            let want = if k == axis { 60.0 } else { 40.0 };
            assert!((e.max[k] - e.min[k] - want).abs() < 1e-9 && (a.size_mm[k] - want).abs() < 1e-9, "{tag} {k}: {e:?} {:?}", a.size_mm);
        }
        let stated: Vec<f64> = a.cyl_axis.as_ref().and_then(|v| v.as_array()).expect("axis").iter().filter_map(|c| c.as_f64()).collect();
        assert_eq!(stated, [0, 1, 2].map(|k| if k == axis { 1.0 } else { 0.0 }), "{tag}");
        // The box is that of the solid: its facets lie inside it, and reach it.
        let entity = camcraft_app::model::find_by_name(&world, "Stock").expect("stock");
        let tris = camcraft_app::model::world_facets(&world, &entity).expect("facets");
        let (lo, hi) = super::bounds(&tris);
        for k in 0..3 {
            assert!((lo[k] - e.min[k]).abs() < 0.01 && (hi[k] - e.max[k]).abs() < 0.01, "{tag} {k}: {lo:?} {hi:?} {e:?}");
            assert!(lo[k] >= e.min[k] - 1e-9 && hi[k] <= e.max[k] + 1e-9, "{tag}");
        }
    }
}

#[test]
fn a_tilted_cylinder_stock_is_a_mesh_that_holds_all_of_it() {
    let (world, mut h) = document();
    let rot = [0.15f64.sin(), 0.0, 0.0, 0.15f64.cos()];
    let shape = StockShape::Cylinder { diameter: 90.0, height: 30.0 };
    let LoadedStock::Mesh(mesh) = job_stock(&world, &mut h, shape, Point3::new(0.0, 0.0, -2.0), rot, "tilted") else {
        panic!("a tilted cylinder goes out as a mesh")
    };
    assert!(mesh.closed, "{:?}", mesh.mesh_error);
    let entity = camcraft_app::model::find_by_name(&world, "Stock").expect("stock");
    let at = camcraft_app::model::transform_of(&world, &entity).expect("placed");
    // Each written corner off the axis is at the polygon's radius, so that the middle of each
    // side is on the circle: nothing of the round stock is left out.
    let axis = camcraft_app::geometry::quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
    let n = 180.0_f64;
    let mut rim = 0;
    for p in mesh.triangles.iter().flat_map(|t| [t.a, t.b, t.c]) {
        let d = [p.x - at.pos.x, p.y - at.pos.y, p.z - at.pos.z];
        let w = d[0] * axis.x + d[1] * axis.y + d[2] * axis.z;
        let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - w * w).max(0.0).sqrt();
        if r > 1.0 {
            rim += 1;
            assert!((r * (std::f64::consts::PI / n).cos() - 45.0).abs() < 1e-4, "radius {r}");
        }
    }
    assert!(rim > 0);
}

#[test]
fn a_model_stock_is_written_as_its_mesh() {
    let (world, mut h) = document();
    let shape = StockShape::FromModel { source: "part".to_owned() };
    let LoadedStock::Mesh(mesh) = job_stock(&world, &mut h, shape, Point3::new(0.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0], "model") else {
        panic!("a model stock goes out as a mesh")
    };
    assert!(mesh.closed && !mesh.triangles.is_empty());
}
