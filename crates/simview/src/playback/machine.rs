//! The machine of the 3D playback (#2587): the model that `check` judges
//! on, posed with the spindle nose one tool length over the tip at the
//! playhead (#9060) and drawn as its faces (`solid`) in
//! the stock's frame; and how far its table has carried the stock, for an
//! eye that stands in the machine. It shows the machine; it judges nothing (the
//! `machine model` check does).
//! Provenance: our own mapping over `check::model` (the work position
//! plus the origin is the machine position, NISTIR 6556 G54..G59).

use camcraft_sim::cl::MoveKind;
use camcraft_sim::geometry::Point3;
use camcraft_sim::machine_model::{Body, BodyKind, BodySource, MachineModel};

use crate::check::inputs::MachineFile;
use crate::check::model::{Posable, posable};

use super::solid::{Face, Side};
use super::Playback;

/// The most faces of a machine that the window draws.
pub const MAX_FACES: usize = 100_000;

/// Where the machine of the picture and its place come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The machine and the machine position of the stock that the user stated.
    Stated,
    /// The stated machine, with the stock on the middle of its table or against
    /// its A axis: no position is stated, and no check reads this one.
    Assumed,
    /// The generic mill, with the stock placed as for [`Place::Assumed`], and why
    /// it is not the machine of the user. No check reads it.
    Generic(String),
}

/// The machine of the picture, placed in the stock's frame: what the window
/// poses at the playhead.
#[derive(Clone, Debug)]
pub struct Rig {
    name: String,
    model: Posable<'static>,
    /// The machine position of the stock frame's origin.
    origin: [f64; 3],
    /// The part that carries the work: the table link of a URDF model, else
    /// the work-side part with the most parents, drawn or not. In the stock's
    /// frame it stands still, and the rest of the machine moves.
    carrier: Option<usize>,
    /// The joints at the pose with the spindle nose at the stock's origin.
    at_rest: Vec<(String, f64)>,
    /// The spindle nose (machine frame) of that pose.
    nose: Point3,
    place: Place,
    /// The stock was put against the platter of the A axis ([`Rig::on_rotary`]).
    on_axis: bool,
}

/// The number of parents of `part`, at most `n`.
fn depth(model: &MachineModel, part: usize, n: usize) -> usize {
    let (mut at, mut d) = (part, 0);
    while let Some(p) = model.part_parent(at).filter(|_| d < n) {
        (at, d) = (p, d + 1);
    }
    d
}

/// Whether a body is drawn: the steel, not the room of the tool.
fn drawn(b: &Body) -> bool {
    b.kind != BodyKind::ToolEnvelope
}

/// The centre of the lowest corners of `bodies`: the nose of a spindle
/// that points down -Z, as on the 3-axis mills that `check` judges.
fn lowest(bodies: &[&Body]) -> Option<Point3> {
    let corners: Vec<Point3> = bodies.iter().flat_map(|b| b.triangles.iter().flat_map(|t| [t.a, t.b, t.c])).collect();
    let z = corners.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let low: Vec<&Point3> = corners.iter().filter(|p| p.z - z <= 1e-6).collect();
    let n = low.len() as f64;
    (n > 0.0 && z.is_finite()).then(|| low.iter().fold(Point3::ZERO, |s, p| Point3::new(s.x + p.x / n, s.y + p.y / n, z)))
}

impl Rig {
    /// The rig of machine `m` with the stock frame at machine position
    /// `origin`, or why there is none.
    ///
    /// # Errors
    /// No machine file, no machine position of the stock's work offset,
    /// no model to pose (the words of the check), no spindle body, a pose
    /// refused at the stock's origin, or more faces than [`MAX_FACES`].
    pub fn new(m: Option<&MachineFile>, origin: Option<[f64; 3]>) -> Result<Self, String> {
        let m = m.ok_or("no machine file is given (--machine)")?;
        let origin = origin.ok_or("the machine position of the stock's work offset is not given (--wcs)")?;
        let model = posable(m)?.into_owned();
        let count: usize = model.model.bodies.iter().filter(|b| drawn(b)).map(|b| b.triangles.len()).sum();
        if count > MAX_FACES {
            return Err(format!("{}: the model has {count} faces, more than the {MAX_FACES} that are drawn", m.name));
        }
        if count == 0 {
            return Err(format!("{}: the model has no body to draw (see the notes of the check)", m.name));
        }
        if model.inverted() {
            return Err(format!("{}: a program axis moves its part against the program (direction -1); the picture would draw the spindle away from the tool", m.name));
        }
        let posed = model.pose(origin)?;
        let head = |b: &Body| model.head.get(b.part).copied().unwrap_or(false);
        // The spindle body of a generated model; the tool link of a URDF one.
        let tool = model.model.tool_part();
        let spindle: Vec<&Body> = posed.iter().filter(|b| b.kind == BodyKind::Spindle || (tool == Some(b.part) && head(b) && drawn(b))).collect();
        let nose = lowest(&spindle).ok_or_else(|| format!("{}: the model has no spindle body: the machine is not placed at the tool", m.name))?;
        // The table link of a URDF model, else the work-side part with the most
        // parents, among all the parts: one with no body still moves what it
        // carries, and to hold still another part would slide the table.
        let parts = model.model.part_ids().count();
        let rank = |part: usize| (model.model.table_part() == Some(part), depth(&model.model, part, parts));
        let carrier = (0..parts).filter(|part| !model.head.get(*part).copied().unwrap_or(true)).max_by_key(|part| (rank(*part), std::cmp::Reverse(*part)));
        let at_rest: Vec<(String, f64)> = model.values(origin).into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        Ok(Self { name: m.name.clone(), model, origin, carrier, nose, at_rest, place: Place::Stated, on_axis: false })
    }

    /// The rig of machine `m` with the bottom of the box `stock`
    /// (`x0,y0,z0,x1,y1,z1`) on the middle of its table ([`Place::Assumed`]).
    ///
    /// # Errors
    /// The refusals of [`Rig::new`], and a machine whose table has no body.
    pub fn on_table(m: &MachineFile, stock: [f64; 6]) -> Result<Self, String> {
        let rig = Self::new(Some(m), Some([0.0; 3]))?;
        let posed = rig.model.pose([0.0; 3])?;
        let table = posed.iter().filter(|b| Some(b.part) == rig.carrier && drawn(b));
        let corners = table.flat_map(|b| &b.triangles).flat_map(|t| [t.a, t.b, t.c]);
        let none = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2], f64::NEG_INFINITY);
        let ([x0, y0], [x1, y1], top) =
            corners.fold(none, |(lo, hi, top), p| ([lo[0].min(p.x), lo[1].min(p.y)], [hi[0].max(p.x), hi[1].max(p.y)], top.max(p.z)));
        if !top.is_finite() {
            return Err(format!("{}: the table has no body to put the stock on", m.name));
        }
        // The slides are straight: one mm of the origin takes the nose one mm
        // away from the table, whichever of the two moves.
        let mid = |a: f64, b: f64| 0.5 * (a + b);
        let origin = [
            mid(x0, x1) - rig.nose.x - mid(stock[0], stock[3]),
            mid(y0, y1) - rig.nose.y - mid(stock[1], stock[4]),
            top - rig.nose.z - stock[2],
        ];
        Ok(Self { place: Place::Assumed, ..Self::new(Some(m), Some(origin))? })
    }

    /// The rig of machine `m` with the X axis of the stock's frame on the line
    /// of its A axis, and the box `stock` against the platter
    /// ([`Place::Assumed`]).
    ///
    /// # Errors
    /// The refusals of [`Rig::new`], and a model with no A axis about X that
    /// carries the work.
    pub fn on_rotary(m: &MachineFile, stock: [f64; 6]) -> Result<Self, String> {
        let rig = Self::new(Some(m), Some([0.0; 3]))?;
        let none = || format!("{}: its 3D model has no A axis that turns the part", m.name);
        // Half a turn: the middle of the way of each corner is on the line of the axis.
        let (rest, half) = (rig.pose([0.0; 3], 0.0)?, rig.pose([0.0; 3], 180.0).map_err(|_| none())?);
        let work = |b: &Body| drawn(b) && !rig.model.head.get(b.part).copied().unwrap_or(true);
        let ends = |bodies: &mut dyn Iterator<Item = Point3>| bodies.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let corners = |b: &Body| b.triangles.iter().flat_map(|t| [t.a, t.b, t.c]).collect::<Vec<_>>();
        let (mut platter, mut table, mut line) = (Vec::new(), Vec::new(), None);
        for (a, b) in rest.iter().zip(&half).filter(|(a, _)| work(a)) {
            let (a, b) = (corners(a), corners(b));
            let far = a.iter().zip(&b).map(|(p, q)| (q.x - p.x).hypot(q.y - p.y).hypot(q.z - p.z)).fold(0.0, f64::max);
            if far <= 1e-6 {
                table.extend(a);
                continue;
            }
            if a.iter().zip(&b).any(|(p, q)| (p.x - q.x).abs() > 1e-6) {
                return Err(none());
            }
            line = line.or(a.first().zip(b.first()).map(|(p, q)| (0.5 * (p.y + q.y), 0.5 * (p.z + q.z))));
            platter.extend(a);
        }
        let (y, z) = line.ok_or_else(none)?;
        // The stock is on the side of the platter where the rest of the table is.
        let ((a, b), (c, d)) = (ends(&mut platter.into_iter()), ends(&mut table.into_iter()));
        let x = if a + b > c + d { a - stock[3] } else { b - stock[0] };
        let origin = [x - rig.nose.x, y - rig.nose.y, z - rig.nose.z];
        Ok(Self { place: Place::Assumed, on_axis: true, ..Self::new(Some(m), Some(origin))? })
    }

    /// Whether the stock was put against the platter of the A axis.
    #[must_use]
    pub fn on_axis(&self) -> bool {
        self.on_axis
    }

    /// The bodies with the nose at machine position `at` and the A axis at the
    /// word `a` (degrees) of the program.
    fn pose(&self, at: [f64; 3], a: f64) -> Result<Vec<Body>, String> {
        let mut values = self.model.values(at);
        if a != 0.0 {
            // The parts of a generated model are not named by their axis.
            let own = values.iter_mut().find(|(k, _)| *k == "A" && self.model.source == BodySource::Urdf);
            // Whole turns do not change the picture, and a model can have stops.
            own.ok_or_else(|| format!("the part is at A{a}, and the model has no A axis that turns it"))?.1 = a % 360.0;
        }
        self.model.model.pose(&values)
    }

    /// This rig as the generic one, for the reason `why`.
    #[must_use]
    pub fn instead_of(self, why: String) -> Self {
        Self { place: Place::Generic(why), ..self }
    }

    /// The machine position of the origin of the stock's work offset, stated
    /// or as the picture has it.
    #[must_use]
    pub fn origin(&self) -> [f64; 3] {
        self.origin
    }

    /// Where the machine and its place come from.
    #[must_use]
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// The name of the machine file.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the bodies come from: a URDF file or the generated model.
    #[must_use]
    pub fn source(&self) -> BodySource {
        self.model.source
    }

    /// How far the part that carries the work has moved since the pose with
    /// the spindle nose at the stock's origin, with the nose now at `at`.
    ///
    /// # Errors
    /// The refusal of the pose, such as a position that is not finite.
    pub fn travel(&self, at: Point3) -> Result<Point3, String> {
        let Some(part) = self.carrier else { return Ok(Point3::ZERO) };
        let o = self.origin;
        let model = &self.model.model;
        let now = model.part_origin(part, &self.model.values([at.x + o[0], at.y + o[1], at.z + o[2]])).map_err(|e| e.to_owned())?;
        let rest: Vec<(&str, f64)> = self.at_rest.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let rest = model.part_origin(part, &rest).map_err(|e| e.to_owned())?;
        let moved = Point3::new(now[0] - rest[0], now[1] - rest[1], now[2] - rest[2]);
        if moved.is_finite() { Ok(moved) } else { Err("the machine position is not finite".to_owned()) }
    }

    /// [`Rig::faces_turned`] with the part at A0.
    ///
    /// # Errors
    /// As [`Rig::faces_turned`].
    pub fn faces_at(&self, at: Point3) -> Result<Vec<Face>, String> {
        self.faces_turned(at, 0.0)
    }

    /// The faces of the machine with the spindle nose at `at` and the A axis at
    /// `a` degrees, in the stock's
    /// frame: posed at the machine position `at + origin`, then moved so
    /// that the body that carries the work stands still.
    ///
    /// # Errors
    /// The refusal of the pose, such as a position that is not finite, or a
    /// turned part on a model with no A axis.
    pub fn faces_turned(&self, at: Point3, a: f64) -> Result<Vec<Face>, String> {
        let o = self.origin;
        let bodies = self.pose([at.x + o[0], at.y + o[1], at.z + o[2]], a)?;
        let moved = self.travel(at)?;
        let (n, d) = (self.nose, moved);
        let back = |p: Point3| Point3::new(p.x - d.x - n.x, p.y - d.y - n.y, p.z - d.z - n.z);
        let side = |b: &Body| if self.model.head.get(b.part).copied().unwrap_or(false) { Side::Head } else { Side::Work };
        Ok(bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| drawn(b))
            .flat_map(|(i, b)| b.triangles.iter().map(move |t| Face { corners: [back(t.a), back(t.b), back(t.c)], side: side(b), body: i }))
            .collect())
    }
}

impl Playback {
    /// How far the table has carried the stock with the tool `frac` of the way
    /// along move `at`: a picture from an eye that stands in the machine shows
    /// the stock there. Zero with no machine, or one whose table does not move.
    #[must_use]
    pub fn travel_at(&self, at: usize, frac: f64) -> Point3 {
        let (Ok(rig), Some(tool)) = (&self.machine, self.tool_at(at, frac)) else { return Point3::ZERO };
        // A tool with no stated length: the machine is not drawn, and only a table that moves in Z is off.
        rig.travel(tool.nose().unwrap_or(tool.tip)).unwrap_or(Point3::ZERO)
    }

    /// The box around the stock at each place where the table carries it while
    /// the program feeds: what an eye that stands in the machine must hold.
    #[must_use]
    pub fn still_bounds(&self) -> (Point3, Point3) {
        let (lo, hi) = self.view_bounds();
        let Ok(rig) = &self.machine else { return (lo, hi) };
        let feeds = self.moves.iter().zip(&self.lengths).filter(|((mv, ..), _)| mv.kind != MoveKind::Rapid);
        let mut noses = feeds.flat_map(|((mv, ..), length)| [mv.from, mv.to].map(|p| Point3::new(p.x, p.y, p.z + length.unwrap_or(0.0))));
        let Some(first) = noses.next() else { return (lo, hi) };
        let low = |a: Point3, b: Point3| Point3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let high = |a: Point3, b: Point3| Point3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        let (a, b) = noses.fold((first, first), |(a, b), p| (low(a, p), high(b, p)));
        // The slides are straight: the farthest places of the table are at the corners of the box of the noses.
        let corners = (0..8).map(|i| Point3::new(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z }));
        let mut travels = corners.filter_map(|p| rig.travel(p).ok());
        let Some(first) = travels.next() else { return (lo, hi) };
        let (a, b) = travels.fold((first, first), |(a, b), t| (low(a, t), high(b, t)));
        (Point3::new(lo.x + a.x, lo.y + a.y, lo.z + a.z), Point3::new(hi.x + b.x, hi.y + b.y, hi.z + b.z))
    }
}
