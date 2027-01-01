//! The stock of a run in the program's frame: its box and its form (a box, a round bar along
//! X, Y or Z, or a closed mesh). The stock of a sim job is mapped here too (#2588). The
//! probes read a box and an upright cylinder from below on the rule that material is removed
//! from above only; each other form breaks that rule and is read plane by plane.
//! Provenance: our own mapping over `camcraft_sim::sim_bundle`; the circumscribed polygon
//! of a circle is elementary geometry; the box facets are the outward quad split of our own
//! app's `accessory::mesh::cuboid`.

use std::sync::Arc;

use camcraft_sim::field_view::subdivide;
use camcraft_sim::geometry::{cylinder, Point3, Triangle};
use camcraft_sim::sim_bundle::{AnalyticStock, AnalyticStockShape, LoadedStock};
use camcraft_sim::stock_sim::{Backend, SdfField, Stock, StockError, FIELD_BAND};

/// The sides of the polygon that stands for a round stock.
const SIDES: u32 = 180;
/// Two numbers of one stock that differ by more than this (mm) do not agree.
const AGREE: f64 = 1e-6;
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// The form of the stock inside its box.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Form {
    #[default]
    Box,
    /// A cylinder that fills the box, along X (0), Y (1) or Z (2).
    Round(usize),
    /// A closed mesh in the frame of the program; the box is its bounding box.
    Mesh { file: String, facets: Arc<Vec<Triangle>> },
}

/// A stock: its box `[x0, y0, z0, x1, y1, z1]` in the program's frame and its form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blank {
    pub bbox: [f64; 6],
    pub form: Form,
}

impl Blank {
    /// The mesh stock of `facets`, named `file`: its box is their bounding box.
    #[must_use]
    pub fn mesh(file: String, facets: Vec<Triangle>) -> Self {
        let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                (b[k], b[k + 3]) = (b[k].min(v), b[k + 3].max(v));
            }
        }
        Self { bbox: b, form: Form::Mesh { file, facets: Arc::new(facets) } }
    }

    /// The closed, outward triangles of the stock.
    #[must_use]
    pub fn facets(&self) -> Vec<Triangle> {
        match &self.form {
            Form::Box => cuboid(self.bbox),
            Form::Round(axis) => prism(self.bbox, *axis),
            Form::Mesh { facets, .. } => facets.to_vec(),
        }
    }
}

impl Form {
    /// Whether no material of this stock stands over air along Z, so that upright cuts leave
    /// none either and the upright probe may read one plane of a column.
    #[must_use]
    pub fn read_from_below(&self) -> bool {
        matches!(self, Self::Box | Self::Round(2))
    }

    /// The words of a report before the box.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Box => "box".into(),
            Self::Round(2) => "upright cylinder in".into(),
            Self::Round(axis) => format!("cylinder along {} in", AXES[*axis % 3]),
            Self::Mesh { file, .. } => format!("mesh {file} in"),
        }
    }

    /// The stock field of this form in `bbox`.
    ///
    /// # Errors
    /// The refusal of the stock engine: an open shell, or a limit of its work.
    pub fn build(&self, bbox: [f64; 6], cell: f64) -> Result<Stock, StockError> {
        let [x0, y0, z0, x1, y1, z1] = bbox;
        match self {
            Self::Box => Stock::field_box(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1), cell, FIELD_BAND),
            Self::Round(axis) => round_stock(bbox, *axis, cell),
            // Long facets are split: the engine reads each facet cell by cell.
            Self::Mesh { facets, .. } => Stock::from_facets(Backend::Field { band: FIELD_BAND }, &subdivide(facets, cell), cell),
        }
    }
}

/// The closed, outward box as 12 triangles.
fn cuboid([x0, y0, z0, x1, y1, z1]: [f64; 6]) -> Vec<Triangle> {
    let c = |i: usize| Point3::new(if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { y0 } else { y1 }, if i & 4 == 0 { z0 } else { z1 });
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// A polygon around the circle of the cylinder that fills `bbox` along `axis`, so that no
/// material of the round stock is missing.
fn prism(bbox: [f64; 6], axis: usize) -> Vec<Triangle> {
    let (w, u, v) = (axis % 3, (axis + 1) % 3, (axis + 2) % 3);
    let (lo, hi) = ([bbox[0], bbox[1], bbox[2]], [bbox[3], bbox[4], bbox[5]]);
    let around = (hi[u] - lo[u]) / (std::f64::consts::PI / f64::from(SIDES)).cos();
    // The cylinder stands on Z from 0: its X, Y, Z go to u, v, w, a turn and no mirror.
    let at = |p: Point3| {
        let mut out = [0.0; 3];
        out[u] = p.x + 0.5 * (lo[u] + hi[u]);
        out[v] = p.y + 0.5 * (lo[v] + hi[v]);
        out[w] = if p.z == 0.0 { lo[w] } else { hi[w] };
        Point3::new(out[0], out[1], out[2])
    };
    cylinder(around, hi[w] - lo[w], SIDES).facets.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect()
}

/// The field of the cylinder along `axis` that fills `bbox`.
///
/// # Errors
/// The refusal of the stock engine.
pub fn round_stock(bbox: [f64; 6], axis: usize, cell: f64) -> Result<Stock, StockError> {
    SdfField::from_prism(&prism(bbox, axis), cell, FIELD_BAND).map(Stock::Field)
}

/// The stock box of the job in the program's frame (or why it is not judged), and its form.
pub(super) fn place(stock: &LoadedStock, origin: [f64; 3]) -> (Result<[f64; 6], String>, Form) {
    match stock {
        LoadedStock::Mesh(m) => {
            let shift = |p: Point3| Point3::new(p.x - origin[0], p.y - origin[1], p.z - origin[2]);
            let moved = m.triangles.iter().map(|t| Triangle::new(shift(t.a), shift(t.b), shift(t.c))).collect();
            let blank = Blank::mesh(m.file.clone(), moved);
            (Ok(blank.bbox), blank.form)
        }
        LoadedStock::Analytic(a) => match analytic(a, origin) {
            Ok((bbox, form)) => (Ok(bbox), form),
            Err(why) => (Err(why), Form::Box),
        },
    }
}

/// The axis (0, 1 or 2) that the job's `cyl_axis` runs along, either sense.
fn cyl_axis(a: &AnalyticStock) -> Option<usize> {
    let v: Vec<f64> = a.cyl_axis.as_ref()?.as_array()?.iter().map(|c| c.as_f64()).collect::<Option<_>>()?;
    let [x, y, z] = v[..] else { return None };
    let v = [x, y, z];
    (0..3).find(|&k| v[k].abs() == 1.0 && (0..3).all(|j| j == k || v[j] == 0.0))
}

fn analytic(a: &AnalyticStock, origin: [f64; 3]) -> Result<([f64; 6], Form), String> {
    let e = a.extents_mm.ok_or("the job's analytic_stock states no extents_mm, so its place is not known")?;
    let size = [0, 1, 2].map(|k| e.max[k] - e.min[k]);
    if !size.iter().all(|s| s.is_finite() && *s > 0.0) {
        return Err("the job's stock extents_mm are not a box".into());
    }
    let agree = |x: f64, y: f64| (x - y).abs() <= AGREE;
    let form = match a.shape {
        AnalyticStockShape::Cylindrical => Form::Round(cyl_axis(a).ok_or("the job's cylinder stock does not state a cyl_axis along X, Y or Z")?),
        AnalyticStockShape::Rectangular => Form::Box,
    };
    let mut stated = vec![(a.size_mm[0], size[0]), (a.size_mm[1], size[1])];
    // An upright cylinder may leave size_mm.z out: the loader reads it as 0.
    if form != Form::Round(2) || a.size_mm[2] != 0.0 {
        stated.push((a.size_mm[2], size[2]));
    }
    if let Some(top) = a.top_z_mm {
        stated.push((top, e.max[2]));
    }
    if let Form::Round(axis) = form {
        stated.push((size[(axis + 1) % 3], size[(axis + 2) % 3]));
    }
    if !stated.iter().all(|(x, y)| agree(*x, *y)) {
        return Err("the job's stock size_mm, top_z_mm and extents_mm do not agree".into());
    }
    let bbox = [0, 1, 2, 3, 4, 5].map(|k| if k < 3 { e.min[k] - origin[k] } else { e.max[k - 3] - origin[k - 3] });
    Ok((bbox, form))
}
