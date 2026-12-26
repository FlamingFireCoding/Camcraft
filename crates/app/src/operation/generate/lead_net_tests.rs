//! Pins of the last net under a tangent lead (#8079 round 8), one job for
//! each kind of check that can hold a finished program: the machine's
//! travel, a slide's length, the spindle's C range, a fixture, and carried
//! stock. For the checks each lead is judged by alone, the lead's own gate
//! is blinded here, so that the net alone stands between the job and a
//! refusal that lead-off does not give.
//!
//! The part: a hexagonal bar R 6 from -16 to 16, straight or twisted, one
//! corner the guide of a Rotary Guided operation. Our own fixture.

use super::*;
use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetStock, TagFixture};
use crate::geometry::{Mesh, feature, quat_from_axis_angle};
use crate::machine::{AxisLimits, Machine};
use crate::operation::{FeatureSel, GeoSel, Height};
use crate::schema::Location;

const HALF: f64 = 16.0;
const ARC: RotaryLead = RotaryLead::TangentArc { radius: 1.0 };

fn cube(lo: [f64; 3], hi: [f64; 3]) -> Mesh {
    Mesh::from_facets(crate::geometry::cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.to_vec())
}

/// The bar about X, or about Z when `standing`, its corners turning by
/// `phi` of the station.
fn bar(standing: bool, phi: fn(f64) -> f64) -> Mesh {
    const ROWS: usize = 32;
    const ACROSS: usize = 4;
    let at = |s: f64, a: f64, b: f64| if standing { Point3::new(a, b, s) } else { Point3::new(s, a, b) };
    let p = |i: usize, j: usize| {
        let s = -HALF + 2.0 * HALF * i as f64 / ROWS as f64;
        let corner = |k: usize| (phi(s) + std::f64::consts::TAU * k as f64 / 6.0).sin_cos();
        let (k, u) = ((j / ACROSS) % 6, (j % ACROSS) as f64 / ACROSS as f64);
        let ((sa, ca), (sb, cb)) = (corner(k), corner(k + 1));
        at(s, 6.0 * (ca + (cb - ca) * u), 6.0 * (sa + (sb - sa) * u))
    };
    let mut f = Vec::new();
    for j in 0..6 * ACROSS {
        for i in 0..ROWS {
            f.push(Triangle::new(p(i, j), p(i, j + 1), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i + 1, j)));
        }
        f.push(Triangle::new(at(-HALF, 0.0, 0.0), p(0, j + 1), p(0, j)));
        f.push(Triangle::new(at(HALF, 0.0, 0.0), p(ROWS, j), p(ROWS, j + 1)));
    }
    Mesh::from_facets(f)
}

/// A machine with one rotary `name` that turns the part about `axis`, its
/// X, Y and Z travel `reach`, and X's slide `stroke` long.
fn machine(kind: &str, name: &str, axis: [f64; 3], turn: Option<(f64, f64)>, reach: f64, stroke: Option<f64>) -> Machine {
    let slide = |n: &str| AxisLimits { name: n.into(), travel: Some((-reach, reach)), stroke: stroke.filter(|_| n == "X"), ..Default::default() };
    let rotary = AxisLimits { name: name.into(), rotary: true, axis: Some(axis), turns_part: Some(true), travel: turn, ..Default::default() };
    Machine { model: "Net".into(), kind: Some(kind.into()), axes: vec![slide("X"), slide("Y"), slide("Z"), rotary], ..Default::default() }
}

fn table(reach: f64, stroke: Option<f64>) -> Machine {
    machine("mill", "A", [1.0, 0.0, 0.0], None, reach, stroke)
}

struct Setup {
    machine: Machine,
    standing: bool,
    phi: fn(f64) -> f64,
    chuck: Option<([f64; 3], [f64; 3])>,
}

/// The job of the guided operation with `lead` in the world of `s`.
fn job(s: &Setup, lead: RotaryLead) -> GenJob {
    let world = world(s, lead);
    let op = model::operation_of(&world, &model::find_by_name(&world, "OP").expect("op")).expect("operation");
    collect_run(&world, &op, "OP").unwrap_or_else(|e| panic!("job: {e}"))
}

fn world(s: &Setup, lead: RotaryLead) -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", ball).expect("tool"));
    crate::machine::set(&world, "net.mch", Some(&s.machine));
    let end = if s.standing { [0.0, 0.0, -HALF] } else { [-HALF, 0.0, 0.0] };
    let turn = if s.standing { 0.0 } else { std::f64::consts::FRAC_PI_2 };
    let loc = Location { pos: Point3::new(end[0], end[1], end[2]), rot: quat_from_axis_angle(1, turn) };
    h.execute(&world, SetStock::new(&world, crate::stock::StockShape::Cylinder { diameter: 12.4, height: 2.0 * HALF }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", bar(s.standing, s.phi)));
    if let Some((lo, hi)) = s.chuck {
        h.execute(&world, ImportModel::from_mesh("chuck", cube(lo, hi)));
        h.execute(&world, TagFixture::new(&world, "chuck", None).expect("tag"));
    }
    let f = model::features_of(&world, &model::find_by_name(&world, "bar").expect("bar")).expect("features");
    let on = |q: &[f64; 3]| {
        let (at, a, b) = if s.standing { (q[2], q[0], q[1]) } else { (q[0], q[1], q[2]) };
        let (y, x) = (s.phi)(at).sin_cos();
        (a - 6.0 * x).hypot(b - 6.0 * y) < 1e-6
    };
    let guide: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(on))
        .map(|c| GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!guide.is_empty(), "the corner stands as a chain");
    let params = OpParams::RotaryGuided {
        tolerance: 0.1,
        stepover: Some(if s.standing { 2.0 } else { 4.0 }),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lateral_shift: 0.0,
        axial_window: None,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: lead,
        stated_axis: Some(if s.standing { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Selection(guide), params).expect("create"));
    world
}

/// `job` with its own gate blind in the first `runs` generations.
fn blinded(mut job: GenJob, runs: u8) -> GenJob {
    job.lead_law.as_mut().expect("a tangent lead's laws").blind = runs;
    job
}

fn noted(path: &Toolpath, words: &str) -> usize {
    path.notes.iter().filter(|n| n.contains(words)).count()
}

const NET: &str = "no tangent arc lead is written, the program is the one with the lead off";

/// The job `s`: with the lead off nothing holds it. With every lead
/// unjudged the program is held, as `why` says, and the net gives lead-off's
/// own moves; with the leads judged from the second run on, only the passes
/// that are held fall back, as when each lead is judged at once.
fn caught(s: &Setup, why: &str, alone: &str) {
    let law = job(s, ARC).lead_law.expect("laws");
    let off = run_job(job(s, RotaryLead::None));
    let why_off: Vec<_> = held(&off, &law, None, 3.0).into_iter().map(|h| h.1).collect();
    assert!(why_off.is_empty(), "lead-off is not held: {why_off:?}");
    let off = off.expect("lead-off").0;
    let (none, _) = run_job(blinded(job(s, ARC), 2)).expect("never refused");
    assert_eq!(none.moves, off.moves, "lead-off's own program: {:#?}", none.notes);
    assert!(none.notes.iter().any(|n| n.contains(NET) && n.contains(why)), "{why}: {:#?}", none.notes);
    let some = run_job(blinded(job(s, ARC), 1));
    assert!(held(&some, &law, None, 3.0).is_empty(), "the second run is not held");
    let judged = run_job(job(s, ARC)).expect("judged").0;
    assert_eq!((noted(&judged, NET), some.expect("made").0.moves), (0, judged.moves.clone()), "the offending passes first");
    assert!(noted(&judged, alone) > 0, "{alone}: {:#?}", judged.notes);
}

#[test]
fn a_lead_past_the_machine_s_travel_never_refuses_what_lead_off_posts() {
    let s = Setup { machine: table(25.0001, None), standing: false, phi: |_| 0.0, chuck: None };
    // The clearance R 25 fills Y and Z; X is tightened to the bar's ends.
    let mut s = s;
    s.machine.axes[0].travel = Some((-HALF - 0.001, HALF + 0.001));
    caught(&s, "in X, the stroke is", "would leave the machine's X travel");
}

#[test]
fn a_program_longer_than_a_slide_with_leads_is_generated_within_it() {
    let s = Setup { machine: table(500.0, Some(2.0 * HALF + 0.5)), standing: false, phi: |_| 0.0, chuck: None };
    let off = run_job(job(&s, RotaryLead::None)).expect("lead-off").0;
    let law = job(&s, ARC).lead_law.expect("laws");
    let made = run_job(job(&s, ARC));
    assert!(held(&made, &law, None, 3.0).is_empty(), "it fits the slide");
    let on = made.expect("made").0;
    assert!(noted(&on, "span more than the machine's X slide") > 0 && noted(&on, NET) == 0, "{:#?}", on.notes);
    // On a slide with room the leads stand; so they do, all, on none.
    let roomy = run_job(job(&Setup { machine: table(500.0, Some(60.0)), ..s }, ARC)).expect("made").0;
    assert!(roomy.moves != off.moves && noted(&roomy, "is not written") == 0, "{:#?}", roomy.notes);
}

#[test]
fn a_program_no_c_travel_holds_with_leads_is_lead_off_s() {
    let twist = |s: f64| 0.02 * s;
    let mill_turn = machine("mill-turn", "C", [0.0, 0.0, 1.0], None, 500.0, None);
    let s = Setup { machine: mill_turn, standing: true, phi: twist, chuck: None };
    caught(&s, "C", "the spindle's C cannot hold it");
}

#[test]
fn a_lead_into_a_fixture_never_refuses_what_lead_off_posts() {
    // A chuck's face 3.6 mm past the bar's end: the ball clears it by 0.6
    // on the pass, and not on a lead 1 mm past the end.
    let chuck = Some(([-80.0, -8.0, -8.0], [-HALF - 3.6, 8.0, 8.0]));
    let s = Setup { machine: table(500.0, None), standing: false, phi: |_| 0.0, chuck };
    caught(&s, "fixture", "would strike the workholding");
}

#[test]
fn a_lead_that_is_the_first_to_reach_carried_stock_past_the_declared_falls_back() {
    let s = Setup { machine: table(500.0, None), standing: false, phi: |_| 0.0, chuck: None };
    let p = |x: f64, r: f64| Point3::new(x, r, r);
    let collar = || super::super::carried_stock::Overhang::boxes((p(-HALF, -6.2), p(HALF + 0.5, 6.2)), (p(-HALF, -6.2), p(HALF + 40.0, 6.2)));
    // Lead-off's ball already stands 3 mm past the end: the collar starts
    // 0.5 mm past it and is read with a cutter so thin that only a lead's
    // 1 mm reaches it.
    let run = |lead: RotaryLead| {
        let j = job(&s, lead);
        dispatch(j, Some(&collar()), 1e-3).expect("made").0
    };
    let (off, on) = (run(RotaryLead::None), run(ARC));
    let reached = |path: &Toolpath| collar().engaged_by(path, 1e-3).count();
    assert_eq!(reached(&off), 0, "lead-off keeps off the collar");
    let free = run_job(job(&s, ARC)).expect("made").0;
    assert!(reached(&free) > 0, "a lead unheld reaches it");
    assert_eq!(reached(&on), 0, "{:#?}", on.notes);
    assert!(on.moves != off.moves && noted(&on, "the finished program would be held at it") > 0, "the other end's leads stand: {:#?}", on.notes);
}

/// The slides are judged over the setup, as the post judges them: what its
/// other operations reach counts beside this one's.
#[test]
fn a_slide_is_judged_with_the_set_up_s_other_operations() {
    let s = Setup { machine: table(500.0, Some(60.0)), standing: false, phi: |_| 0.0, chuck: None };
    let world = world(&s, ARC);
    let mut h = History::default();
    h.execute(&world, crate::commands::GenerateOperation::new(&world, "OP").expect("generated"));
    let find = |n: &str| model::find_by_name(&world, n).expect("op");
    let op = model::operation_of(&world, &find("OP")).expect("operation");
    let path = model::toolpath_of(&world, &find("OP")).expect("its path").path;
    let over = || crate::machine::OpLimits::of(&world, &op, "OP").expect("a machine").problems(&path).1;
    assert_eq!(over(), Vec::<String>::new(), "alone it fits the 60 mm slide");
    h.execute(&world, CreateOperation::new(&world, "OTHER", "BN-0600", op.src.clone(), op.params.clone()).expect("create"));
    let mut far = model::toolpath_of(&world, &find("OP")).expect("its path");
    for m in &mut far.path.moves {
        (m.from.x, m.to.x) = (m.from.x + 40.0, m.to.x + 40.0);
    }
    find("OTHER").entity_view(&world).set(far);
    assert_eq!(over().len(), 1, "with one 40 mm away it does not: {:?}", over());
}
