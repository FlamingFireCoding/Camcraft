//! A number that nobody typed follows the tool, the material of the stock and the machine, up
//! and down, S and F from one source. A typed one never goes up by itself, and any doubt who
//! gave a number counts as typed: no mark, two marks, a mark of a file that somebody changed.
//! What a tool states is held to the machine of each setup that uses it, and the maximum chip
//! load is judged by the feed that runs.
//!
//! Gate map: covers app::operation (landing, numbers, origins_file, chip_limit, feed_hold),
//! app::commands (follow, ChangeTool, SetStockMaterial, SetOperationSetup, PasteOperation,
//! ApplyCutRecipe), app::chip_pair, app::post_preview, app::mcp (edit_tool).
//! Provenance: our own tests; F = fz z n of any machining handbook.

use camcraft_app::commands::{ActivateSetup, AddTool, ApplyCutRecipe, ChangeTool, CreateOperation, CreateSetup, EditOperationLinks, EditOperationParams, History, LoadMachine, PasteOperation, SetOperationSetup, SetSetupMachine, SetStock, SetStockMaterial, remember};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::drilling::CycleChoice;
use camcraft_app::machine::Machine;
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

fn mill(d: f64, z: u32, rpm: f64, feed: f64) -> Tool {
    Tool { diameter: d, flutes: Some(z), rpm, feed, flute_len: 3.0 * d, shank_d: d, cutting: Vec::new(), tool_material: Some(ToolMaterial::Carbide), ..shipped("EM-1000-4FL") }
}

fn row(material: Option<WorkMaterial>, rpm: f64, feed: f64) -> CuttingRow {
    CuttingRow::plain(material, rpm, feed)
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    /// Two setups, S1 active, each with a block.
    fn new(tools: &[(&str, Tool)]) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        for (n, t) in tools {
            d.h.execute(&d.w, AddTool::new(&d.w, n, t.clone()).expect("tool"));
        }
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
        d.stock();
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, Some("Setup1")).expect("setup"));
        d.on("Setup2");
        d.stock();
        d.on("Setup1");
        d
    }

    fn on(&mut self, setup: &str) {
        self.h.execute(&self.w, ActivateSetup::new(&self.w, Some(setup)).expect("active"));
    }

    fn stock(&mut self) {
        self.h.execute(&self.w, SetStock::new(&self.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    }

    fn add(&mut self, kind: &str, tool: &str) {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool(tool));
        self.h.execute(&self.w, CreateOperation::new(&self.w, "Op", tool, SrcRef::Stock, p).expect("operation"));
    }

    fn material(&mut self, m: Option<WorkMaterial>) {
        self.h.execute(&self.w, SetStockMaterial::new(&self.w, m).expect("material"));
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }

    fn edit(&mut self, name: &str, edit: impl FnOnce(&mut Tool)) {
        let mut t = self.tool(name);
        edit(&mut t);
        self.h.execute(&self.w, ChangeTool::new(&self.w, name, t).expect("tool edit"));
    }

    fn tool(&self, name: &str) -> Tool {
        model::find_by_name(&self.w, name).and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn named(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    /// The speed that posts, the feed and the plunge feed.
    fn runs(&self, name: &str) -> (f64, f64, f64) {
        let op = self.named(name);
        let (OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. }) = op.params else { panic!("no feeds: {:?}", op.params) };
        (posting::posted_rpm_in(&self.w, &op, &self.tool(&op.tool)), feed, plunge_feed)
    }

    fn reopened(&self, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Self {
        let mut file: Value = serde_json::from_str(&project::save_text(&self.w).expect("save")).expect("json");
        let op = file["entities"].as_array_mut().expect("entities").iter_mut().find_map(|e| e.get_mut("operation").and_then(Value::as_object_mut)).expect("operation");
        edit(op);
        let w = new_world();
        project::open(&w, &file.to_string()).expect("open");
        Self { w, h: History::default() }
    }
}

fn slow(rpm: f64) -> Machine {
    Machine { model: format!("M{rpm}"), kind: Some("mill".into()), spindle_max: Some(rpm), ..Default::default() }
}

/// Steel, aluminium and steel again: a typed feed is the same in steel each time, also after
/// the file was saved and opened.
#[test]
fn a_typed_feed_keeps_what_it_was_typed_for() {
    let t = Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) };
    let mut d = Doc::new(&[("T", t)]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "feed": 600.0 }));
    for _ in 0..3 {
        d.material(STEEL);
        assert_eq!((d.runs("Op").0, d.runs("Op").1), (1500.0, 155.0));
        d.material(Some(WorkMaterial::Aluminium6061));
        assert_eq!((d.runs("Op").0, d.runs("Op").1), (5800.0, 155.0), "it does not go up");
        d = d.reopened(|_| {});
    }
    // Typed again at S5800: now it is typed for that speed.
    d.patch(json!({ "feed": 155.0 }));
    d.material(STEEL);
    assert_eq!(d.runs("Op").1, 40.0);
    // Somebody changed the feed in the file: the note beside it does not speak of that one.
    d.material(Some(WorkMaterial::Aluminium6061));
    let mut e = d.reopened(|op| op["params"]["pocket"]["feed"] = json!(400.0));
    e.material(STEEL);
    assert_eq!(e.runs("Op").1, 103.0);
}

/// The tool, its row, the material, another tool, a move, a copy and the machine: the speed and
/// the feeds that nobody typed are those of the source of now, up and down.
#[test]
fn what_nobody_typed_follows_up_and_down() {
    let t = Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) };
    let start = || {
        let mut d = Doc::new(&[("T", t.clone()), ("U", mill(10.0, 4, 9000.0, 6000.0))]);
        d.material(STEEL);
        d.add("2D Pocket", "T");
        assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0));
        d
    };
    let mut d = start();
    d.material(Some(WorkMaterial::Aluminium6061));
    assert_eq!((d.runs("Op"), d.named("Op").spindle_rpm), ((5800.0, 3000.0, 750.0), None), "the general values, at their speed");
    assert_eq!(d.h.followed(), ["Op S1500 F120 to S5800 F3000"]);
    d.material(STEEL);
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0));
    d.h.undo(&d.w);
    assert_eq!(d.runs("Op"), (5800.0, 3000.0, 750.0), "one undo step with the material");
    d.h.undo(&d.w);
    assert_eq!(d.runs("Op"), (1500.0, 120.0, 30.0));
    d.h.redo(&d.w);
    assert_eq!(d.runs("Op"), (5800.0, 3000.0, 750.0));
    let mut d = start();
    d.edit("T", |t| t.cutting[0] = row(STEEL, 3000.0, 800.0));
    assert_eq!(d.runs("Op"), (3000.0, 800.0, 200.0), "the row");
    d.edit("T", |t| t.cutting.clear());
    assert_eq!(d.runs("Op"), (5800.0, 3000.0, 750.0), "the row goes");
    let mut d = start();
    d.h.execute(&d.w, EditOperationLinks::new(&d.w, "Op", Some("U"), None).expect("tool"));
    assert_eq!(d.runs("Op"), (9000.0, 5000.0, 1250.0), "another tool; the default machine feeds at 5000");
    let mut d = start();
    let copy = Operation { setup: Some("Setup2".into()), ..remember(&d.w, &d.named("Op")) };
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op", Some("Setup2")).expect("move"));
    assert_eq!(d.runs("Op"), (5800.0, 3000.0, 750.0), "a setup without a material");
    d.on("Setup2");
    d.h.execute(&d.w, PasteOperation::new(&d.w, "Copy", copy, Vec::new()).expect("paste"));
    assert_eq!(d.runs("Copy"), (5800.0, 3000.0, 750.0), "a copy there");
    // The machine: S9000 F6000 at S4500 is F3000, and back.
    let mut d = Doc::new(&[("U", mill(10.0, 4, 9000.0, 6000.0))]);
    d.add("2D Pocket", "U");
    d.h.execute(&d.w, LoadMachine::new(&d.w, "slow.mch".into(), Some(slow(4500.0))).expect("machine"));
    assert_eq!((d.runs("Op").1, d.runs("Op").2), (3000.0, 750.0));
    d.h.execute(&d.w, LoadMachine::new(&d.w, "fast.mch".into(), Some(slow(20_000.0))).expect("machine"));
    assert_eq!((d.runs("Op").1, d.runs("Op").2), (6000.0, 1500.0));
}

/// The path is out of date where a number moved, and only there.
#[test]
fn a_number_that_moves_makes_the_path_out_of_date() {
    let mut d = Doc::new(&[("T", Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) })]);
    d.add("2D Pocket", "T");
    d.patch(json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -3.0 } }));
    let run = |d: &mut Doc| d.h.execute(&d.w, camcraft_app::commands::GenerateOperation::new(&d.w, "Op").expect("path"));
    run(&mut d);
    d.edit("T", |t| t.shank_len += 1.0);
    assert!(d.named("Op").stamp.is_some());
    d.material(STEEL);
    assert_eq!((d.named("Op").stamp, d.runs("Op").1), (None, 120.0));
}

/// Typed numbers keep their surface speed and their feed per tooth, and never go up.
#[test]
fn a_typed_number_never_goes_up() {
    let start = |patch: Value| {
        let mut d = Doc::new(&[("T", Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) }), ("SIX", mill(6.0, 4, 9500.0, 1800.0)), ("BIG", mill(20.0, 4, 2900.0, 1500.0))]);
        d.add("2D Pocket", "T");
        d.patch(patch);
        d
    };
    let to = |d: &mut Doc, tool: &str| d.h.execute(&d.w, EditOperationLinks::new(&d.w, "Op", Some(tool), None).expect("tool"));
    // F2900 at S5800 is 0.125 mm for each tooth: F750 at S1500, and it stays there.
    let mut d = start(json!({ "feed": 2900.0 }));
    d.material(STEEL);
    assert_eq!(d.runs("Op"), (1500.0, 750.0, 30.0));
    d.material(None);
    assert_eq!(d.runs("Op"), (5800.0, 750.0, 187.0), "the speed is that of the tool; the typed feed stays");
    // S4000 on 10 mm is S2000 on 20 mm, and it does not come back.
    let mut d = start(json!({ "spindle_rpm": 4000.0 }));
    to(&mut d, "BIG");
    assert_eq!(d.runs("Op"), (2000.0, 1034.0, 258.0), "the feed per tooth of the new tool");
    to(&mut d, "SIX");
    assert_eq!(d.runs("Op").0, 2000.0);
    d.patch(json!({ "spindle_rpm": 4000.0 }));
    assert_eq!(d.runs("Op"), (4000.0, 757.0, 189.0), "stated: the feeds that nobody typed go with it");
    d.patch(json!({ "spindle_rpm": 8000.0, "feed": 100.0 }));
    d.patch(json!({ "spindle_rpm": 9000.0 }));
    assert_eq!(d.runs("Op").1, 100.0);
    // Another machine leaves what was typed: the post names what is over.
    let mut d = start(json!({ "spindle_rpm": 4000.0, "feed": 2000.0 }));
    for top in [2000.0, 20_000.0] {
        d.h.execute(&d.w, LoadMachine::new(&d.w, format!("{top}.mch"), Some(slow(top))).expect("machine"));
        assert_eq!((d.runs("Op").0, d.runs("Op").1), (4000.0, 2000.0), "S{top}");
    }
}

/// A stored `Unknown` row, and an edit of the running pair to S8000 F100 on two machines:
/// the pair is held for the setup that runs it, and no feed comes from the row of before.
#[test]
fn a_stated_pair_is_held_to_the_machine_of_each_setup() {
    let t = Tool { cutting: vec![row(None, 4000.0, 1600.0)], ..mill(10.0, 4, 4500.0, 1700.0) };
    let mut d = Doc::new(&[("T", t)]);
    for (setup, rpm) in [("Setup1", 6000.0), ("Setup2", 10_000.0)] {
        d.h.execute(&d.w, SetSetupMachine::new(&d.w, setup, Some((format!("{rpm}.mch"), Some(slow(rpm))))).expect("machine"));
    }
    d.add("2D Pocket", "T");
    d.on("Setup2");
    assert_eq!(d.runs("Op").0, 4000.0);
    d.edit("T", |t| (t.rpm, t.feed) = (8000.0, 100.0));
    let (rpm, feed, _) = d.runs("Op");
    assert!(rpm <= 6000.0 && feed <= 100.0, "S{rpm} F{feed}");
    let r = camcraft_app::cutting_rows::row_in(&d.tool("T"), None).expect("row");
    assert_eq!((r.rpm, r.feed), (6000.0, 75.0), "0.003 mm for each tooth, as stated");
}

/// The pair S6004 F1200 is held to S6000 as a pair, also where F1200 is what the feed of
/// before gives at that speed.
#[test]
fn a_held_pair_counts_from_what_was_stated() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 800.0))]);
    d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(slow(6000.0))).expect("machine"));
    d.edit("T", |t| (t.rpm, t.feed) = (6004.0, 1200.0));
    assert_eq!((d.tool("T").rpm, d.tool("T").feed), (6000.0, 1199.0));
}

/// Any doubt who gave a number: it counts as typed. F300 stands in a file beside the mark of the
/// tool, which gives F1200; beside both words, none, and those of an earlier build. A higher
/// one, and a changed plunge feed and speed too.
#[test]
fn a_doubtful_mark_of_a_file_raises_nothing() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    let old = json!({ "typed": 4000.0, "per": 1.0, "top": 9000.0 });
    let all = json!(["feed", "plunge_feed"]);
    for origins in [json!({ "tool": all }), json!({ "tool": all, "typed": all }), json!({}), json!({ "tool": ["feed", "plunge_feed", "speed"], "gave": { "feed": 300.0 }, "intent": { "speed": old, "feed": old } })] {
        for (what, value) in [("feed", 300.0), ("plunge_feed", 40.0)] {
            let mut e = d.reopened(|op| {
                op["params"]["pocket"][what] = json!(value);
                op.insert("origins".into(), origins.clone());
            });
            let of = |e: &Doc| if what == "feed" { e.runs("Op").1 } else { e.runs("Op").2 };
            assert_eq!(of(&e), value, "a file opens as it is: {origins}");
            // Also where the tool gives just that number for a while.
            e.edit("T", |t| t.feed = if what == "feed" { 300.0 } else { 160.0 });
            e.material(STEEL);
            e.edit("T", |t| t.feed = 2000.0);
            e.edit("T", |t| t.diameter = 5.0);
            assert_eq!(of(&e), value, "{what}, {origins}");
        }
    }
    // A speed of its own beside the word `speed`: no source gives it.
    let mut e = d.reopened(|op| {
        op.insert("spindle_rpm".into(), json!(900.0));
        op.insert("origins".into(), json!({ "tool": ["feed", "plunge_feed", "speed"] }));
    });
    e.edit("T", |t| t.rpm = 8000.0);
    e.material(STEEL);
    assert_eq!(e.runs("Op").0, 900.0);
}

/// A file that nobody changed: the marks hold, so the numbers follow after it opens, and
/// opening it changes none.
#[test]
fn a_file_keeps_who_gave_the_numbers() {
    let mut d = Doc::new(&[("T", Tool { cutting: vec![row(STEEL, 1500.0, 120.0)], ..mill(10.0, 4, 5800.0, 3000.0) })]);
    d.material(STEEL);
    d.add("2D Pocket", "T");
    let mut e = d.reopened(|_| {});
    assert_eq!((e.runs("Op"), e.named("Op")), (d.runs("Op"), d.named("Op")));
    e.material(None);
    assert_eq!(e.runs("Op"), (5800.0, 3000.0, 750.0));
}

/// A maximum chip load that cannot be judged gives no more than the start values, and only
/// a lathe tool is exempt, by its kind.
#[test]
fn a_maximum_that_cannot_be_judged_gives_no_higher_feed() {
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), flutes: None, ..mill(10.0, 4, 1000.0, 3000.0) })]);
    d.add("2D Pocket", "T");
    let (_, feed, plunge) = d.runs("Op");
    assert!(feed <= 1200.0 && plunge <= 300.0, "F{feed}, plunge F{plunge}");
    let data = camcraft_app::tools::TurningData { vc: 200.0, feed_per_rev: 0.1, max_rpm: None };
    let mut d = Doc::new(&[("T", Tool { max_chip_load: Some(0.04), turning: Some(data), ..mill(10.0, 4, 10_000.0, 4000.0) })]);
    d.add("2D Pocket", "T");
    assert_eq!(d.runs("Op").1, 1600.0, "0.040 mm for each of four teeth");
    d.patch(json!({ "feed": 4000.0 }));
    assert_eq!(chip_pair::problems(&d.w).len(), 1, "2.5 times the maximum");
}

/// A tap runs its pitch at each turn, also where the cycle is Auto: no feed that the
/// operation states is judged in its place.
#[test]
fn a_tap_is_judged_by_the_feed_that_it_runs() {
    let tap = |most: f64| Tool { pitch: 1.0, flutes: Some(4), rpm: 600.0, max_chip_load: Some(most), cutting: Vec::new(), ..shipped("TAP-M6") };
    for cycle in [CycleChoice::Auto, CycleChoice::Tap] {
        for (most, stated, over) in [(0.25, 1800.0, false), (0.10, 200.0, true)] {
            let mut d = Doc::new(&[("T", tap(most))]);
            let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("kind"));
            if let OpParams::Drill { cycle: c, feed, plunge_feed, .. } = &mut p {
                (*c, *feed, *plunge_feed) = (cycle, stated, stated);
            }
            d.h.execute(&d.w, CreateOperation::new(&d.w, "Op", "T", SrcRef::Stock, p).expect("tap"));
            let found = chip_pair::of_entity(&d.w, &model::find_by_name(&d.w, "Op").expect("op")).map(|f| (f.factor * 100.0).round() / 100.0);
            assert_eq!(found, over.then_some(2.5), "{cycle:?}, maximum {most}, stated F{stated}");
        }
    }
}

/// Each number of a recipe was saved by somebody: it is typed, also where the tool gives the
/// same.
#[test]
fn the_numbers_of_a_recipe_are_typed() {
    let mut d = Doc::new(&[("T", mill(10.0, 4, 4000.0, 1200.0))]);
    d.add("2D Pocket", "T");
    let recipe = CutRecipe::capture(&d.w, "Op", "R").expect("recipe");
    d.h.execute(&d.w, ApplyCutRecipe::new(&d.w, &recipe, "Made", SrcRef::Stock).expect("made"));
    let made = d.named("Made").origins;
    assert_eq!((made.of(Number::Feed), made.of(Number::Plunge), made.of(Number::Stepover)), (Origin::Typed, Origin::Typed, Origin::Typed));
}

struct Client(camcraft_app::mcp::Server, i64);

impl Client {
    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        self.1 += 1;
        let reply = self.0.handle(&json!({ "jsonrpc": "2.0", "id": self.1, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("a response");
        if reply["result"]["isError"] == json!(true) { Err(reply["result"].to_string()) } else { Ok(reply["result"]["structuredContent"].clone()) }
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        self.call(name, args).unwrap_or_else(|why| panic!("{name}: {why}"))
    }
}

/// An agent hears what moved and which operations stay under what the tool gives, gets no feed under
/// 1 mm/min from a speed alone, and reads the warnings of the post in its preview.
#[test]
fn an_agent_gets_the_words_and_the_warnings() {
    let mut c = Client(camcraft_app::mcp::Server::new(), 0);
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 10_000.0, "feed": 1600.0, "max_chip_load": 0.04 } }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    let heights = json!({ "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -5.0 }, "feed": 2400.0 });
    c.ok("add_operation", json!({ "kind": "2D Pocket", "name": "Op", "tool": "EM-1000-4FL", "params": heights }));
    c.ok("generate", json!({ "name": "Op" }));
    let post = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/posts/fanuc.cps");
    let preview = c.ok("preview_post", json!({ "path": post }));
    assert!(preview["warnings"].to_string().contains("x1.50"), "{}", preview["warnings"]);
    let more = c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "feed": 3000.0, "max_chip_load": 0.1 } }));
    assert!(more["kept"].to_string().contains("Op: the tool gives feed 3000"), "{more}");
    c.ok("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 60_000.0, "feed": 5.0 } }));
    let why = c.call("edit_tool", json!({ "name": "EM-1000-4FL", "patch": { "rpm": 3000.0 } })).expect_err("F0.25");
    assert!(why.contains("no feed under 1 mm/min"), "{why}");
}
