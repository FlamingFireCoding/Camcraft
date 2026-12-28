//! Pins of `new_arc_choice` (#8738) for a sketch contour: its closed chains are planned
//! on the part threads, and each follows the rule of the job there too.
//! Provenance: our own fixture, the hole of `new_arc_choice_tests` as sketch outlines.

use std::fmt::Write as _;

use super::super::{collect_job, run_both, run_job};
use super::*;
use super::tests::{CHORDS, Script, between};
use crate::commands::{DxfOptions, History, ImportDxf, ImportModel, SelectPost};
use crate::geometry::{Point3, cube};
use crate::links::Links;
use crate::machining2d::Side;
use crate::schema::Operation;
use crate::{model, sketch, world::new_world};
use camcraft_motion::parallel::batch_map;
use serde_json::json;

/// What the document has beside the sketch.
#[derive(Clone, Copy, Default)]
struct With<'a> {
    /// A plate round each hole. Its bowed wall stands this much (mm) in the hole.
    plates: Option<f64>,
    script: Option<&'a Script>,
    tilt: Option<Tilt>,
}

fn job(tag: &str, n: usize) -> GenJob {
    collected(tag, n, With::default()).expect("a job")
}

/// The job of a contour in `n` holes of a sketch, 100 mm apart, each with a box on its
/// lower side. That side bows out with R40, in 200 lines that are 0.0004 mm deep.
fn collected(tag: &str, n: usize, more: With) -> Result<GenJob, GenError> {
    let y = (40.0f64 * 40.0 - 30.0 * 30.0).sqrt();
    let (a0, a1) = ((-y).atan2(-30.0), (-y).atan2(30.0));
    let mut hole: Vec<[f64; 2]> = (0..=200).map(|k| a0 + (a1 - a0) * f64::from(k) / 200.0).map(|a| [40.0 * a.cos(), y + 40.0 * a.sin()]).collect();
    hole.extend([[30.0, 40.0], [0.0, 40.0], [-30.0, 40.0]]);
    let (world, mut h) = (new_world(), History::default());
    // The corner of the stock is the origin of the sketch.
    h.execute(&world, ImportModel::from_mesh("raw", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0 * n as f64 + 20.0, 100.0, 10.0))));
    let tool = json!({ "name": "t", "definition": { "kind": "end_mill", "diameter": 6.0, "corner_r": 0.0, "flutes": 2, "flute_len": 16.0, "shank_d": 6.0, "shank_len": 30.0,
        "holder_d": 28.0, "holder_len": 20.0, "rpm": 9000.0, "feed": 900.0, "material_group": "aluminum", "tool_material": "carbide" } });
    for (name, args) in [("set_stock", json!({ "from_model": "raw" })), ("set_raw_stock_only", json!({ "on": true })), ("add_tool", tool)] {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply = crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply");
        assert!(reply.contains("\"isError\":false"), "{reply}");
    }
    let mut dxf = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let mut boxes = Vec::new();
    for x0 in (0..n).map(|k| 60.0 + 100.0 * k as f64) {
        write!(dxf, "0\nLWPOLYLINE\n8\nholes\n90\n{}\n70\n1\n", hole.len()).expect("text");
        for [x, y] in &hole {
            write!(dxf, "10\n{:.6}\n20\n{:.6}\n", x + x0, y + 40.0).expect("text");
        }
        boxes.push(ImportModel::from_mesh(&format!("item{x0}"), cube(Point3::new(x0 - 35.0, 23.0, -5.0), Point3::new(x0 + 3.0, 45.0, 20.0))));
    }
    for (k, inset) in (0..n).filter_map(|k| Some((k, more.plates?))) {
        let at = |[x, y]: [f64; 2], s: f64| [60.0 + 100.0 * k as f64 + s * x, 53.0 + s * (y - 13.0)];
        let out: Vec<[f64; 2]> = hole.iter().map(|&[x, y]| at([x, y], 45.0 / x.abs().max((y - 13.0).abs()))).collect();
        let bow = 1.0 - inset / 40.0;
        let inner: Vec<[f64; 2]> = hole.iter().enumerate().map(|(i, &[x, h])| at(if i > 200 { [x, h] } else { [bow * x, y + bow * (h - y)] }, 1.0)).collect();
        let file = std::env::temp_dir().join(format!("camcraft-8738-{}-{tag}-{k}.stl", std::process::id()));
        std::fs::write(&file, between(&out, &inner, (0.0, 10.0), None)).expect("the plate");
        h.execute(&world, ImportModel::new(&file).expect("the plate reads").renamed(&format!("plate{k}")));
        let _ = std::fs::remove_file(&file);
    }
    if let Some(script) = more.script {
        h.execute(&world, SelectPost::new(&world, script.post()).expect("a post"));
    }
    let file = std::env::temp_dir().join(format!("camcraft-8738-{}-{tag}.dxf", std::process::id()));
    std::fs::write(&file, dxf + "0\nENDSEC\n0\nEOF\n").expect("the sketch");
    let import = ImportDxf::new(&world, None, &file, &DxfOptions::default());
    let _ = std::fs::remove_file(&file);
    h.execute(&world, import.expect("the sketch reads"));
    let mut picks = Vec::new();
    for item in boxes {
        h.execute(&world, item);
    }
    for k in 0..n {
        let entity = format!("item{}", 60 + 100 * k);
        let faces = model::features_of(&world, &model::find_by_name(&world, &entity).expect("the item")).expect("faces").faces.clone();
        picks.extend(faces.iter().map(|f| GeoSel { entity: entity.clone(), feature: FeatureSel::Face(f.id) }));
    }
    let name = sketch::sketches(&world).swap_remove(0).0;
    let (_, sk) = sketch::find(&world, &name).expect("the sketch");
    let chains = sk.data.chains();
    let src = chains.all().map(|c| GeoSel { entity: name.clone(), feature: FeatureSel::SketchChain(c.id()) }).collect::<Vec<_>>();
    assert_eq!(src.len(), n);
    let mut params = seed_params(OpType::Contour.ordinal());
    let OpParams::Contour { side, top_z, bottom_z, retract_z, clearance_z, stepdown, tolerance, stock_to_leave, climb, tab_count, lead, entry, links, tilt, .. } = &mut params else { panic!("a contour") };
    (*side, *stepdown, *tolerance, *stock_to_leave, *climb, *tab_count) = (Side::Inside, 5.0, 0.01, 0.0, false, 0);
    *tilt = more.tilt;
    (*lead, *entry, *links) = (machining2d::Lead::None, crate::machining3d::Entry3D::Plunge, Links::PLANAR);
    for (z, at) in [(top_z, 10.0), (bottom_z, 0.0), (retract_z, 12.0), (clearance_z, 35.0)] {
        *z = Height::of(HeightReference::Fixed, at);
    }
    let area = AreaControls { do_not_touch: DoNotTouch { clearance: 1.0, picks }, ..Default::default() };
    let op = Operation { tool: "t".into(), src: SrcRef::Selection(src), params, stamp: None, setup: None, area, coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
    collect_job(&world, &op, "C")
}

fn arcs(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.arc.is_some()).count()
}

fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("a pool")
}

/// What `run` gives of `job` on one part thread, on four, and in a round of two jobs.
fn each_way(job: &GenJob, run: impl Fn(GenJob) -> Made + Sync) -> [Made; 3] {
    let round = pool(4).install(|| batch_map(vec![job.clone(), job.clone()], |_, j| run(j)));
    [pool(1).install(|| run(job.clone())), pool(4).install(|| run(job.clone())), round.into_iter().next().expect("a job")]
}

/// The answer of the job with no new arc, on one thread.
fn lines(job: &GenJob) -> (Toolpath, Vec<Warning>) {
    let mut one = job.clone();
    one.chorded = true;
    pool(1).install(|| run_job(one)).expect("a path")
}

#[test]
fn the_chains_of_a_sketch_have_the_same_path_on_each_number_of_threads() {
    let one = job("same", 4);
    let [serial, threads, round] = each_way(&one, run_job);
    let (new, old) = (arcs(&serial.as_ref().expect("a path").0), arcs(&lines(&one).0));
    assert!(new > old, "control: there are new arcs: {new}, {old}");
    assert!(threads == serial, "four threads give another path");
    assert!(round == serial, "a round of jobs gives another path");
}

#[test]
fn a_sketch_under_a_script_of_chords_has_no_new_arc_on_each_number_of_threads() {
    let script = Script::new("sketch");
    let one = |tag| collected(tag, 4, With { script: Some(&script), ..With::default() }).expect("a job");
    let old = lines(&one("lines"));
    let new = |tag| each_way(&one(tag), run_job).map(|m| m.expect("a path"));
    assert!(new("arcs").iter().all(|(t, _)| arcs(t) > arcs(&old.0)), "control: LinuxCNC's own script has arcs");
    script.write(CHORDS);
    let of = new("chords");
    assert_eq!(of.each_ref().map(|(t, _)| arcs(t)), [arcs(&old.0); 3], "arcs with 1 thread, with 4, in a round");
    assert!(of.iter().all(|m| *m == old), "and the path of the lines");
}

/// The other case with chords, a tilted plane, takes no sketch at all.
#[test]
fn a_sketch_in_a_tilted_plane_is_refused() {
    let tilt = Some(Tilt { basis_version: 1, a_deg: 5.0, b_deg: 0.0, origin: [0.0; 3] });
    let no = collected("tilted", 4, With { tilt, ..With::default() }).err().expect("a refusal").to_string();
    assert!(no.contains("a 3+2 tilted operation is not supported on DXF profile"), "{no}");
}

/// A gouge is a cut more than 0.01 mm deep. The wall stands 0.0088 mm in the hole, and
/// a new arc goes up to 0.0004 mm deeper than its lines: it gouges where they do not.
#[test]
fn a_gouge_of_the_arcs_gives_a_sketch_its_lines_on_each_number_of_threads() {
    let gouges = |found: &[Warning]| found.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count();
    let near = collected("near", 4, With { plates: Some(0.0088), ..With::default() }).expect("a job");
    let (ours, found) = run_both(near.clone()).expect("a path");
    let old = lines(&near);
    assert!(gouges(&found) > gouges(&old.1) && arcs(&ours) > arcs(&old.0), "control: the arcs gouge more: {found:?}, {:?}", old.1);
    for made in each_way(&near, run_job) {
        assert!(made.as_ref() == Ok(&old), "{} arcs, {:?}", made.as_ref().map_or(0, |(t, _)| arcs(t)), made.as_ref().map(|(_, found)| found));
    }
    let fine = collected("fine", 4, With { plates: Some(0.0), ..With::default() }).expect("a job");
    for made in each_way(&fine, run_job) {
        let (path, found) = made.expect("a path");
        assert!(path.moves == ours.moves && gouges(&found) == 0, "{found:?}");
    }
}

#[test]
fn a_finding_of_the_arcs_gives_a_sketch_its_lines_on_each_number_of_threads() {
    let one = job("finding", 4);
    let (old, _) = lines(&one);
    let says = |j| settled(j, |j| {
        let (path, _) = run_both(j)?;
        let found = if arcs(&path) > arcs(&old) { vec![Warning::Gouge { at: 0 }] } else { vec![] };
        Ok((path, found))
    });
    let of = each_way(&one, says).map(|m| m.expect("a path"));
    assert_eq!(of.each_ref().map(|(_, found)| found.len()), [0; 3], "findings with 1 thread, with 4, in a round");
    assert!(of.iter().all(|(t, _)| t.moves == old.moves), "and the path of the lines");
}
