//! #9295 (third pre-review of #9508): how the tool gets to the first hole of an operation whose
//! holes are posted as plain moves. With the clearance plane at the R plane or under it, the
//! generator's rapid to R had no length and was dropped, so the first block of the operation was
//! the feed of the first peck. A post that writes only the end of a move then fed the tool
//! slantwise through the part, out of the hole before or out of the tool change place: the
//! Centroid mill post, a user's own post, and five lathe posts. The other mill posts were right
//! because each writes a rapid to the start of the first cut itself.
//!
//! The rule that is pinned: in every program each hole is entered from a rapid over it, at its
//! own XY, on R ([`super::hole_reader`]): with the clearance plane over, at and under R, for two
//! operations with one tool, after a tool change, for the copies of a pattern in both orders, and
//! for a canned hole that stands first, on the axis of a pecked one or beside it. The last one
//! also with the Centroid mill post's G98: the control goes back to the initial level, and that
//! was the tool change height, so the pecked hole was fed from there (the round 4 sweep).
//!
//! Provenance: our own fixtures (common::solid_part) and our own small post. No vendor material.

use super::common::solid_part::{circle, plate_cell, rect, walls};
use super::grid::{params, post, posts, world_on, Job};
use super::hole_reader::{each_hole_is_cut, Hole as Read};
use super::holes_of;
use camcraft_app::cl::{ChipBreak, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, LoadMachine};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::options::OptionValue;
use camcraft_app::posting::post_script_with_script_options;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::tools::catalog;
use camcraft_app::{machine, model};
use flecs_ecs::prelude::World;
use std::collections::BTreeMap;

const THICK: f64 = 20.0;
const R: f64 = THICK + 2.0;
const PITCH: f64 = 20.0;
/// The clearance plane over R, at R and under R (and still over the stock, 0.5 mm thicker).
const PLANES: [f64; 3] = [R + 5.0, R, R - 1.0];

/// The smallest post: it writes where a move ends and nothing else, as a user's own post may.
const OWN: &str = r#"description = "Own small post"; extension = "nc";
function xyz(p) { return " X" + p.X.toFixed(3) + " Y" + p.Y.toFixed(3) + " Z" + p.Z.toFixed(3); }
function onOpen() { writeln("G21 G90"); }
function onSection() { writeln("T1 M6"); writeln("S1000 M3"); }
function onRapid() { writeln("G0" + xyz(properties)); }
function onLinear() { writeln("G1" + xyz(properties) + " F" + properties.FeedRate.toFixed(0)); }
function onClose() { writeln("M30"); }
"#;

/// A Drill operation over holes `(x, depth)`, its clearance plane at `clearance`.
fn drill(j: &Job, at: &[(f64, f64)], clearance: f64, retract: Option<f64>) -> OpParams {
    let mut p = params(j);
    if let OpParams::Drill { bottom_z, clearance_z, holes, chip_break, .. } = &mut p {
        (*bottom_z, *clearance_z, *chip_break) = (None, Height::fixed(clearance), ChipBreak { retract });
        *holes = at.iter().map(|&(x, d)| Hole { xy: Point2::new(x, 0.0), radius: 4.0, entry_z: THICK, floor_z: THICK - d, through: false, stepped: false }).collect();
    }
    p
}

fn job(cycle: CycleChoice) -> Job {
    Job { tool: "DR-0600", dia: 6.0, thick: THICK, r_over: R - THICK, bottom: 0.0, cycle, peck: 4.0, inch: false }
}

/// The part: a plate with three through holes in a row, and the first operation over it.
fn first(p: OpParams, picomax: bool) -> World {
    let edge = [-1.5 * PITCH, -0.5 * PITCH, 0.5 * PITCH, 1.5 * PITCH];
    let outer: Vec<_> = edge.iter().map(|x| (*x, -30.0)).chain(edge.iter().rev().map(|x| (*x, 30.0))).collect();
    let mut f = Vec::new();
    walls(&outer, 0.0, THICK, true, &mut f);
    for x in [-PITCH, 0.0, PITCH] {
        plate_cell(&rect(x - 0.5 * PITCH, -30.0, x + 0.5 * PITCH, 30.0), Some((&circle((x, 0.0), 4.0, 48), 0.0)), 0.0, THICK, &mut f);
    }
    world_on(&job(CycleChoice::Peck), p, picomax, f, 3.0 * PITCH, Some(45.0)).unwrap_or_else(|e| panic!("{e}"))
}

fn also(world: &World, name: &str, tool: &str, p: OpParams) {
    let mut h = History::default();
    if tool != "DR-0600" {
        let mut t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        t.flute_len = 45.0;
        h.execute(world, AddTool::new(world, tool, t).expect("tool"));
    }
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("plate".into()), p).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

fn path(world: &World, name: &str) -> Toolpath {
    model::toolpath_of(world, &model::find_by_name(world, name).expect("op")).unwrap_or_else(|| panic!("{name} has no path")).path.clone()
}

/// The second operation's tool, or the copies of the first operation.
#[derive(Clone, Copy, Debug)]
enum Then {
    SameTool,
    OtherTool,
    Copies(PatternOrder),
    /// The first operation starts with a canned hole on the axis of a pecked one, or beside it.
    CannedFirst,
    CannedBeside,
}

/// The document and its holes in program order.
fn document(then: Then, clearance: f64, retract: Option<f64>, picomax: bool) -> (World, Vec<Read>) {
    let (peck, auto) = (job(CycleChoice::Peck), job(CycleChoice::Auto));
    let one = match then {
        Then::CannedFirst => drill(&auto, &[(-PITCH, 4.0), (-PITCH, 12.0)], clearance, retract),
        Then::CannedBeside => drill(&auto, &[(-PITCH, 4.0), (0.0, 12.0)], clearance, retract),
        _ => drill(&peck, &[(-PITCH, 12.0)], clearance, retract),
    };
    let world = first(one, picomax);
    let mut holes = holes_of(&path(&world, "D1"));
    match then {
        Then::Copies(order) => {
            let mut h = History::default();
            let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: PITCH };
            h.execute(&world, CreatePatternFolder::new(&world, &row, order, &["D1".to_owned()]).expect("folder"));
            h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
            let one = holes[0].clone();
            holes.extend([PITCH, 2.0 * PITCH].map(|d| Read { xy: [one.xy[0] + d, one.xy[1]], ..one.clone() }));
        }
        _ => {
            let tool = if matches!(then, Then::OtherTool) { "DR-0500" } else { "DR-0600" };
            also(&world, "D2", tool, drill(&peck, &[(PITCH, 12.0)], clearance, retract));
            holes.extend(holes_of(&path(&world, "D2")));
        }
    }
    (world, holes)
}

const LAYOUTS: [Then; 6] = [Then::SameTool, Then::OtherTool, Then::Copies(PatternOrder::ByTool), Then::Copies(PatternOrder::ByPart), Then::CannedFirst, Then::CannedBeside];

/// The Centroid mill post with its option for the initial level.
const G98: &str = "centroid-mill with G98";

fn write(world: &World, stem: &str, cps: &str, tag: &str) -> Result<String, String> {
    if stem != G98 {
        return post(world, cps, tag);
    }
    let nc = std::env::temp_dir().join(format!("camcraft-9295-{tag}-{}.nc", std::process::id()));
    let options = BTreeMap::from([("cycleRetract".to_owned(), OptionValue::Str("G98".into()))]);
    let r = post_script_with_script_options(world, &nc, cps, Some(&options)).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    r
}

#[test]
fn each_hole_of_every_program_is_entered_from_a_rapid_over_it_at_every_clearance_plane() {
    let mut all = posts();
    let centroid = all.iter().find(|(s, _)| s == "centroid-mill").expect("shipped").1.clone();
    all.extend([("own".into(), OWN.into()), (G98.into(), centroid)]);
    std::thread::scope(|s| {
        for (i, then) in LAYOUTS.into_iter().enumerate() {
            let all = &all;
            s.spawn(move || {
                for clearance in PLANES {
                    let docs = [document(then, clearance, Some(0.2), false), document(then, clearance, Some(0.2), true)];
                    let (mut wrote, mut refused) = (0, Vec::new());
                    for (stem, cps) in all {
                        let (world, holes) = &docs[usize::from(stem.starts_with("heidenhain"))];
                        let program = match write(world, stem, cps, &format!("entry-{i}-{clearance}-{}", stem.replace(' ', "-"))) {
                            Ok(p) => p,
                            Err(e) => {
                                refused.push(format!("{stem}: {e}"));
                                continue;
                            }
                        };
                        each_hole_is_cut(&program, holes).unwrap_or_else(|e| panic!("{stem}, {then:?}, clearance Z{clearance}, R Z{R}: {e}\n{program}"));
                        let canned = matches!(then, Then::CannedBeside);
                        assert!(stem != G98 || program.contains("G98") == canned, "the option is read where a hole is canned:\n{program}");
                        wrote += 1;
                    }
                    // RichAuto writes a program for one tool and refuses the second one by name.
                    let want = if matches!(then, Then::OtherTool) { 20 } else { 21 };
                    assert_eq!(wrote, want, "{then:?}, clearance Z{clearance}: the 19 shipped mill posts, the small one and G98; refused: {refused:#?}");
                }
            });
        }
    });
}

/// The path itself: with a retract stated it opens with a rapid that ends over the first hole, at
/// the clearance plane or at R if that is higher. With none stated it is the path of `main`,
/// which begins with the first cut when the clearance plane is not over R.
#[test]
fn a_path_with_a_stated_retract_opens_with_a_rapid_over_the_first_hole() {
    for clearance in PLANES {
        for then in [Then::SameTool, Then::CannedFirst, Then::CannedBeside] {
            let (world, holes) = document(then, clearance, Some(0.2), false);
            let t = path(&world, "D1");
            let m = t.moves[0];
            assert_eq!((m.kind, m.from.z, m.to.z), (MoveKind::Rapid, clearance.max(R), R), "{then:?}, clearance Z{clearance}");
            assert_eq!([m.from.x, m.from.y, m.to.x, m.to.y], [holes[0].xy[0], holes[0].xy[1], holes[0].xy[0], holes[0].xy[1]]);
            assert_eq!(t.cycles.iter().map(|c| c.first_move).min(), Some(1), "the first hole's chain begins after the rapid");
            assert_eq!(t.moves[1].kind, MoveKind::Plunge);
            let (plain, _) = document(then, clearance, None, false);
            let p = path(&plain, "D1");
            assert_eq!(p.moves[0].kind == MoveKind::Rapid, clearance > R, "none stated, {then:?}, clearance Z{clearance}");
        }
    }
}

/// The approach that a lathe post writes: its blocks up to the first feed.
fn approach(program: &str) -> Vec<&str> {
    let feed = |l: &&str| !l.split_whitespace().any(|w| w == "G01" || w == "G1");
    program.lines().take_while(feed).collect()
}

/// A mill-turn machine, the hole on the centre line, each shipped lathe post. `main` refuses the
/// canned cycle there when the clearance plane is not over R (on four posts because it is the
/// section's first motion), since the post does not know where the tool stands. The path now says
/// it: the program's approach is, block for block, the one that the same operation has with its
/// clearance plane over R, and no feed comes before it.
#[test]
fn a_lathe_post_approaches_the_hole_as_it_does_from_a_clearance_plane_over_r() {
    let options = |stem: &str| -> Option<BTreeMap<String, OptionValue>> {
        let said: &[(&str, &str)] = match stem {
            "sinumerik-lathe" => &[("toolChangeMode", "direct"), ("toolChangeFixedPoint", "fp1")],
            "doosan-puma-lathe" => &[
                ("gcodeSystem", "A"),
                ("machineUnits", "mm"),
                ("dpiMode", "1"),
                ("leastInputIncrement", "0.001mm"),
                ("tWordDigits", "4"),
                ("spindlePWord", "none"),
                ("extendedOffsets", "0"),
                ("g76Format", "two-block"),
            ],
            _ => return None,
        };
        Some(said.iter().map(|(k, v)| ((*k).to_owned(), OptionValue::Str((*v).to_owned()))).collect())
    };
    let run = |clearance: f64, stem: &str, cps: &str| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], clearance, Some(0.2)), false);
        let mut h = History::default();
        let mch = machine::parse_mch(include_str!("../../../../assets/machines/millturn.mch")).expect("the mill-turn");
        h.execute(&world, LoadMachine::new(&world, "millturn.mch".into(), Some(mch)).expect("machine"));
        h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate"));
        let nc = std::env::temp_dir().join(format!("camcraft-9295-entry-{stem}-{clearance}-{}.nc", std::process::id()));
        let r = post_script_with_script_options(&world, &nc, cps, options(stem).as_ref()).map(|p| p.program);
        let _ = std::fs::remove_file(&nc);
        r.unwrap_or_else(|e| panic!("{stem}, clearance Z{clearance}: refused: {e}"))
    };
    let lathes: Vec<_> = posts().into_iter().filter(|(s, _)| s.ends_with("-lathe")).collect();
    assert_eq!(lathes.len(), 6, "the shipped lathe posts");
    for (stem, cps) in &lathes {
        let [over, at, under] = PLANES.map(|z| run(z, stem, cps));
        let want = approach(&over);
        assert!(want.len() < over.lines().count() && want.last().is_some_and(|l| l.contains("G0")), "{stem}: a rapid is the last block before the first feed:\n{over}");
        for (program, plane) in [(&at, "at R"), (&under, "under R")] {
            assert_eq!(approach(program), want, "{stem}, clearance plane {plane}:\n{program}");
        }
    }
}
