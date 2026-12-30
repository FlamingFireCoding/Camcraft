// Provenance: our own fixtures (a wedge, a slab, a turned bar) for issue #9658; the heights are plane geometry.
use super::*;
use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::geometry::{Point3, Triangle, cube, cylinder};
use crate::verify::types::{ToolGeom, VerifyContext};
use crate::verify::{Mode, RoundBar};

/// A block on X -12 to 12, Y -12 to 12, from Z0 to a top that rises from Z5 to Z10 along X.
fn wedge() -> Vec<Triangle> {
    let block = cube(Point3::new(-12.0, -12.0, 0.0), Point3::new(12.0, 12.0, 1.0)).facets;
    let up = |p: Point3| Point3::new(p.x, p.y, if p.z > 0.5 { 7.5 + p.x * 2.5 / 12.0 } else { p.z });
    block.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect()
}

fn square(half: f64) -> Region {
    let ring = [(-half, -half), (half, -half), (half, half), (-half, half)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region")
}

struct Case<'a> {
    stock: &'a [Triangle],
    model: Option<&'a [Triangle]>,
    analytic: bool,
    excess: f64,
    exact: bool,
}

impl Case<'_> {
    /// The top over a point, and the highest of it within `r` of the point.
    fn read(&self, q: (f64, f64), r: f64) -> (f64, f64) {
        let region = square(40.0);
        let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 20.0 };
        let cx = VerifyContext {
            region: &region,
            model: self.model,
            tool: &tool,
            mode: Mode::Area,
            stock_top_z: 10.0,
            gouge_tol: 0.01,
            analytic_stock: self.analytic,
            round_bar: if self.analytic { RoundBar::of(self.stock) } else { None },
            model_excess: self.excess,
            stock_facets: Some(self.stock),
            stock_mesh_exact: self.exact,
            ..Default::default()
        };
        let path = Toolpath::default();
        let rest = Rest::new(&path, &cx, 0.01, &[]);
        let q = Point2::new(q.0, q.1);
        (rest.raw_top(q), rest.raw_near(q, r))
    }
}

#[test]
fn a_stock_with_a_slope_has_the_height_of_the_slope() {
    let stock = wedge();
    let case = Case { stock: &stock, model: None, analytic: false, excess: 0.0, exact: true };
    for x in [-12.0, -7.3, 0.0, 4.4, 12.0] {
        let want = 7.5 + x * 2.5 / 12.0;
        for y in [-12.0, -3.1, 0.0, 12.0] {
            let (top, near) = case.read((x, y), 1.0);
            assert!((top - want).abs() < 1e-9, "X{x} Y{y}: {top}, not {want}");
            assert!(near >= (want + 2.5 / 12.0).min(10.0) - 1e-9 && near <= 10.0, "X{x} Y{y}: {near} within 1 mm");
        }
    }
    assert_eq!(case.read((14.0, 0.0), 1.0), (f64::NEG_INFINITY, f64::NEG_INFINITY), "beside the stock is air");
    assert!(case.read((12.5, 0.0), 1.0).1 >= 10.0 - 1e-9, "the stock comes into the disc");
}

/// Where the top is not sure, it is the one top of the context, as before #9658.
#[test]
fn a_top_that_is_not_sure_is_the_one_top_of_the_context() {
    let stock = wedge();
    let q = (-9.0, 2.0);
    let flat = (10.0, 10.0);
    for (name, excess) in [("coarse", 0.004), ("no number", f64::NAN)] {
        assert_eq!(Case { stock: &stock, model: None, analytic: false, excess, exact: true }.read(q, 1.0), flat, "{name}");
    }
    assert_eq!(Case { stock: &stock, model: None, analytic: true, excess: 0.0, exact: true }.read(q, 1.0), flat, "a declared shape that is no bar");
    assert_eq!(Case { stock: &stock, model: None, analytic: false, excess: 0.0, exact: false }.read(q, 1.0), flat, "a stock model that is coarse, or gone");
    for k in 0..stock.len() {
        let mut open = stock.clone();
        open.remove(k);
        assert_eq!(Case { stock: &open, model: None, analytic: false, excess: 0.0, exact: true }.read(q, 1.0), flat, "facet {k} is missing");
    }
}

/// A part that stands out of the stock is metal too.
#[test]
fn the_top_is_never_under_the_part() {
    let stock = wedge();
    let part = cube(Point3::new(-10.0, -4.0, 0.0), Point3::new(-6.0, 4.0, 9.0)).facets.to_vec();
    let case = |model| Case { stock: &stock, model: Some(model), analytic: false, excess: 0.0, exact: true };
    assert_eq!(case(&part[..]).read((-8.0, 1.0), 0.5), (9.0, 9.0));
    assert!((case(&part[..]).read((-8.0, 8.0), 0.5).0 - (7.5 - 8.0 * 2.5 / 12.0)).abs() < 1e-9, "beside the part");
    assert_eq!(case(&part[1..]).read((-8.0, 8.0), 0.5), (10.0, 10.0), "an open part has no sure top");
}

#[test]
fn a_bar_that_lies_has_the_height_of_its_round() {
    let bar: Vec<Triangle> = cylinder(20.0, 30.0, 64).facets.iter().map(|t| {
        let turn = |p: Point3| Point3::new(p.z - 15.0, p.y, -p.x);
        Triangle::new(turn(t.a), turn(t.b), turn(t.c))
    }).collect();
    let case = Case { stock: &bar, model: None, analytic: true, excess: 0.0, exact: true };
    for y in [0.0, 3.0, -6.0, 8.0] {
        let (top, near) = case.read((2.0, y), 0.5);
        let at = |y: f64| (100.0 - y * y).sqrt();
        assert!((top - at(y)).abs() < 1e-9, "Y{y}: {top}");
        assert!(near >= at((y.abs() - 0.5).max(0.0)) - 1e-9, "Y{y}: {near} within 0.5 mm");
    }
    assert_eq!(case.read((2.0, 11.0), 0.5).0, f64::NEG_INFINITY, "beside the bar");
}
