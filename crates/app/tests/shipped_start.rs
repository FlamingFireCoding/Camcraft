//! A shipped tool that has no values for the material and states its own material: a new
//! operation starts with the suggestion, into the operation and never into the tool. The
//! user's own tools keep their general values.
//!
//! Gate map: covers app::operation (shipped_start, numbers, feed_hold), app::commands
//! (CreateOperation, ApplyCutRecipe), app::mcp (add_operation).
//! Provenance: our own tests. The numbers by hand: stainless for carbide has Vc 60 to 120
//! and 0.03 to 0.06 mm for each tooth, so a 10 mm mill with four runs 90000 / (pi x 10) =
//! S2865 and 0.045 x 4 x 2865 = F516, and a quarter of it down.

use camcraft_app::commands::{AddTool, ApplyCutRecipe, ApplyCuttingData, ChangeTool, CreateOperation, EditOperationParams, History, LoadMachine, SetStock, SetStockMaterial};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::cutting::feed_of;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, recipe, seed_for_tool, seed_params};
use camcraft_app::plunge_feed::plunge_or_drill_feed;
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STAINLESS: Option<WorkMaterial> = Some(WorkMaterial::Stainless304);
const WORDS: &str = "suggested values";
const GENERAL: (Option<f64>, f64, f64) = (None, 2320.0, 580.0);
const SUGGESTED: (Option<f64>, f64, f64) = (Some(2865.0), 516.0, 129.0);

fn shipped(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

struct Doc {
    w: World,
    h: History,
}

impl Doc {
    fn new(tool: Tool, material: Option<WorkMaterial>) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        d.h.execute(&d.w, AddTool::new(&d.w, "T", tool).expect("tool"));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if material.is_some() {
            d.h.execute(&d.w, SetStockMaterial::new(&d.w, material).expect("material"));
        }
        d
    }

    fn machine(&mut self, min: Option<f64>, max: Option<f64>, feed: Option<f64>) {
        let axis = |n: &str| AxisLimits { name: n.into(), feed, ..Default::default() };
        let m = Machine { model: "M".into(), kind: Some("mill".into()), spindle_min: min, spindle_max: max, axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
        self.h.execute(&self.w, LoadMachine::new(&self.w, "m.mch".into(), Some(m)).expect("machine"));
    }

    fn add(&mut self, kind: &str, patch: Option<Value>) -> Result<(), String> {
        let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
        seed_for_tool(&self.w, &mut p, &self.tool());
        let made = CreateOperation::with_params_patch(&self.w, "Op", "T", SrcRef::Stock, p, patch.as_ref()).map_err(|e| e.to_string())?;
        self.h.execute(&self.w, made);
        Ok(())
    }

    fn pocket(tool: Tool, material: Option<WorkMaterial>) -> Self {
        let mut d = Self::new(tool, material);
        d.add("2D Pocket", None).expect("a pocket");
        d
    }

    fn tool(&self) -> Tool {
        model::find_by_name(&self.w, "T").and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    fn named(&self, name: &str) -> Operation {
        model::find_by_name(&self.w, name).and_then(|e| model::operation_of(&self.w, &e)).expect("operation")
    }

    fn op(&self) -> Operation {
        self.named("Op")
    }

    fn runs(&self) -> (Option<f64>, f64, f64) {
        numbers(&self.op())
    }

    fn words(&self) -> String {
        recipe::line(&self.w, &self.op(), &self.tool()).unwrap_or_default()
    }

    fn patch(&mut self, patch: Value) {
        self.h.execute(&self.w, EditOperationParams::with_params_patch(&self.w, "Op", &patch).expect("patch"));
    }
}

fn numbers(op: &Operation) -> (Option<f64>, f64, f64) {
    let feed = if let OpParams::Drill { feed, .. } = op.params { Some(feed) } else { feed_of(&op.params) };
    (op.spindle_rpm, feed.expect("a feed"), plunge_or_drill_feed(&op.params).expect("a plunge feed"))
}

#[test]
fn a_new_operation_of_a_shipped_tool_starts_with_the_suggestion() {
    let mut d = Doc::pocket(shipped("EM-1000-4FL"), STAINLESS);
    assert_eq!(d.runs(), SUGGESTED);
    assert_eq!(d.words(), "Stainless 304 · suggested values");
    assert_eq!(d.tool(), shipped("EM-1000-4FL"), "nothing goes into the tool");
    assert_eq!(posting::posted_rpm_in(&d.w, &d.op(), &d.tool()), 2865.0);
    let o = d.op().origins;
    assert_eq!((o.of(Number::Feed), o.of(Number::Plunge)), (Origin::Given, Origin::Given), "nobody typed them");
    let missing = recipe::missing(&d.w, &d.op(), &d.tool()).expect("a warning");
    assert_eq!((missing.text().as_str(), missing.remedy), ("T has no values for stainless 304. The suggestion runs: S2865 F516.", recipe::Remedy::SaveInTool));
    // "Save in the tool": the same numbers, from its row now.
    d.h.execute(&d.w, ApplyCuttingData::in_tool(&d.w, "Op").expect("saved"));
    assert_eq!((d.runs(), posting::posted_rpm_in(&d.w, &d.op(), &d.tool()), d.words().as_str()), ((None, 516.0, 129.0), 2865.0, "Stainless 304 · values from the tool"));
    d.h.undo(&d.w);
    assert_eq!((d.runs(), d.tool()), (SUGGESTED, shipped("EM-1000-4FL")));
    // The file keeps them, and whose they are; one undo step takes the operation away.
    let w = new_world();
    project::open(&w, &project::save_text(&d.w).expect("save")).expect("open");
    let again = model::find_by_name(&w, "Op").and_then(|e| model::operation_of(&w, &e)).expect("operation");
    assert_eq!((numbers(&again), again.origins), (SUGGESTED, d.op().origins));
    d.h.undo(&d.w);
    assert!(model::find_by_name(&d.w, "Op").is_none());
    d.h.redo(&d.w);
    assert_eq!(d.runs(), SUGGESTED);
    // A speed that is given after it keeps the feed per tooth of the suggestion.
    d.patch(json!({ "spindle_rpm": 2000.0 }));
    assert_eq!(d.runs(), (Some(2000.0), 360.0, 90.0));
    assert!(!d.words().contains(WORDS), "{}", d.words());
}

/// The general values stay, without the words: the user's own tools, a tool that states no
/// material, a tool with a row for it, and a stock without a material.
#[test]
fn another_tool_or_no_material_keeps_the_general_values() {
    let em = || shipped("EM-1000-4FL");
    let mine = [Tool { feed: 2300.0, ..em() }, Tool { flute_len: em().flute_len + 5.0, ..em() }, Tool { tool_material: Some(ToolMaterial::Hss), ..em() }, Tool { flutes: Some(3), ..em() }];
    for t in mine {
        let (rpm, feed) = (None, t.feed);
        let d = Doc::pocket(t, STAINLESS);
        assert_eq!((d.runs().0, d.runs().1), (rpm, feed));
        assert!(!d.words().contains(WORDS), "{}", d.words());
    }
    assert_eq!(Doc::pocket(em(), None).runs(), GENERAL);
    let d = Doc::pocket(Tool { cutting: vec![CuttingRow::plain(STAINLESS, 2000.0, 300.0)], ..em() }, STAINLESS);
    assert_eq!((d.runs(), d.words().contains(WORDS)), ((None, 300.0, 75.0), false));
    // A row for another material does not make the tool the user's own.
    let d = Doc::pocket(Tool { cutting: vec![CuttingRow::plain(Some(WorkMaterial::Brass), 5000.0, 900.0)], ..em() }, STAINLESS);
    assert_eq!(d.runs(), SUGGESTED);
    let mut d = Doc::new(shipped("DR-0600"), STAINLESS);
    d.add("Drill", None).expect("a drill");
    assert_eq!(d.runs(), (None, 620.0, 620.0), "the shipped drill states no material");
    let missing = recipe::missing(&d.w, &d.op(), &d.tool()).expect("a warning");
    assert_eq!((missing.text().as_str(), missing.remedy), ("T has no values for stainless 304, and there is no suggestion: the tool does not say HSS or carbide. It runs its general values: S7500 F620.", recipe::Remedy::OpenTool));
}

/// The machine holds the speed and the feeds, and its lowest speed raises the speed.
#[test]
fn the_suggestion_is_inside_the_limits_of_the_machine() {
    for (min, max, feed, want) in [
        (None, Some(1000.0), None, (Some(1000.0), 180.0, 45.0)),
        (None, None, Some(400.0), (Some(2865.0), 400.0, 100.0)),
        (Some(4000.0), None, None, (Some(4000.0), 720.0, 180.0)),
    ] {
        let mut d = Doc::new(shipped("EM-1000-4FL"), STAINLESS);
        d.machine(min, max, feed);
        d.add("2D Pocket", None).expect("a pocket");
        assert_eq!(d.runs(), want);
    }
}

/// What the maker of the operation states stands. A stated feed was meant for the speed of
/// the tool, so that one stays too; a stated speed takes the feed per tooth of the suggestion.
#[test]
fn a_stated_number_stands() {
    for (patch, want) in [
        (json!({ "feed": 700.0 }), (None, 700.0, 175.0)),
        (json!({ "feed": 2320.0 }), GENERAL),
        (json!({ "plunge_feed": 60.0 }), (Some(2865.0), 516.0, 60.0)),
        (json!({ "plunge_feed": 580.0 }), (Some(2865.0), 516.0, 580.0)),
        (json!({ "spindle_rpm": 1000.0 }), (Some(1000.0), 180.0, 45.0)),
        (json!({ "spindle_rpm": 1000.0, "feed": 100.0 }), (Some(1000.0), 100.0, 25.0)),
        (json!({ "stepover": 2.0 }), SUGGESTED),
    ] {
        let mut d = Doc::new(shipped("EM-1000-4FL"), STAINLESS);
        d.add("2D Pocket", Some(patch.clone())).expect("a pocket");
        assert_eq!(d.runs(), want, "{patch}");
    }
    // A recipe brings the numbers that were saved.
    let mut d = Doc::new(shipped("EM-1000-4FL"), STAINLESS);
    d.add("2D Pocket", Some(json!({ "feed": 2320.0 }))).expect("a pocket");
    let recipe = CutRecipe::capture(&d.w, "Op", "R").expect("recipe");
    d.h.execute(&d.w, ApplyCutRecipe::new(&d.w, &recipe, "Made", SrcRef::Stock).expect("made"));
    assert_eq!(numbers(&d.named("Made")), GENERAL);
}

/// Each kind with each shipped tool that cuts it, in each material: a start from the
/// suggestion is never over the chip table, and no feed is over its share.
#[test]
fn no_start_from_the_suggestion_is_over_the_chip_table() {
    let mut seen = std::collections::BTreeSet::new();
    for material in [WorkMaterial::MildSteel, WorkMaterial::Stainless304, WorkMaterial::Aluminium6061, WorkMaterial::Copper] {
        for name in ["EM-1000-4FL", "BN-0600", "BB-0600-R1", "CM-0600-90"] {
            for kind in KindInfo::ALL.iter().map(|k| k.label) {
                let mut d = Doc::new(shipped(name), Some(material));
                if d.add(kind, None).is_err() || !d.words().contains(WORDS) {
                    continue;
                }
                let (rpm, feed, plunge) = d.runs();
                assert_eq!(chip_pair::problem(&d.w, "Op", &d.op(), &d.tool(), rpm.expect("a speed")), None, "{kind}, {name}, {material:?}");
                assert!(kind == "Drill" || plunge <= feed * 0.25, "{kind}, {name}: F{feed}, down {plunge}");
                seen.insert(kind);
            }
        }
    }
    assert!(seen.len() >= 15, "{seen:?}");
}

/// The words end with the numbers that they speak of.
#[test]
fn the_words_go_with_the_numbers() {
    let mut d = Doc::pocket(shipped("EM-1000-4FL"), STAINLESS);
    d.patch(json!({ "feed": 300.0 }));
    assert_eq!(d.words(), "Stainless 304 · feed typed by you");
    let mut d = Doc::pocket(shipped("EM-1000-4FL"), STAINLESS);
    let own = Tool { cutting: vec![CuttingRow::plain(STAINLESS, 3000.0, 600.0)], ..d.tool() };
    d.h.execute(&d.w, ChangeTool::new(&d.w, "T", own).expect("a row"));
    assert!(!d.words().contains(WORDS), "{}", d.words());
}

/// An agent hears where the numbers come from.
#[test]
fn an_agent_hears_where_the_numbers_come_from() {
    let mut s = camcraft_app::mcp::Server::new();
    let mut call = |name: &str, args: Value| s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).expect("a response")["result"]["structuredContent"].clone();
    call("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    call("set_stock_material", json!({ "material": "stainless_304" }));
    let made = call("add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL" }));
    assert_eq!((&made["spindle_rpm"], &made["values_from"]), (&json!(2865.0), &json!("Stainless 304 · suggested values")), "{made}");
}

/// The one feed of a drill stands in two numbers of the file: where somebody changed the one
/// that posts, neither goes up.
#[test]
fn a_doubtful_feed_of_a_drill_is_both_of_its_numbers() {
    let mut d = Doc::new(shipped("DR-0600"), None);
    d.add("Drill", None).expect("a drill");
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let op = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == json!("Op")).expect("the drill");
    op["operation"]["params"]["drill"]["plunge_feed"] = json!(160.0);
    let w = new_world();
    project::open(&w, &file.to_string()).expect("open");
    let mut d = Doc { w, h: History::default() };
    let faster = Tool { feed: 900.0, ..d.tool() };
    d.h.execute(&d.w, ChangeTool::new(&d.w, "T", faster).expect("edit"));
    assert_eq!(d.runs(), (None, 620.0, 160.0));
}
