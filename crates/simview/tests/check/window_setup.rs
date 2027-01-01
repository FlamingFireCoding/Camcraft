//! The setup of the window in a plain egui context: each pop-up opens, edits,
//! cancels with no change and checks again, and its result is that of
//! `camcraft-sim check` with the same arguments. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window.rs and src/window/setup.
//!
//! Provenance: our own tests over our own fixtures.

use std::time::Duration;

use camcraft_simview::check::args::{Args, StockForm};
use camcraft_simview::viewer::Model;
use camcraft_simview::window::{Window, command};
use egui::{Event, Id, Key, Modifiers, Pos2};

use super::viewer::args;
use super::window_playback::{button, frame, key, words};
use super::window_tools::click;
use super::{TOOLS, check, program, text, tmp};

/// Frames until the pop-up and the window are at rest.
pub(super) fn settle(ctx: &egui::Context, window: &mut Window) {
    for _ in 0..8 {
        frame(ctx, window, Vec::new());
    }
}

/// Frames until the check of `window` has ended.
pub(super) fn ended(ctx: &egui::Context, window: &mut Window) {
    for _ in 0..4000 {
        frame(ctx, window, Vec::new());
        // Exit code 3 with no model is a check that still runs.
        if window.model().is_some() || window.exit_code() != 3 {
            settle(ctx, window);
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the check did not end");
}

/// A run that passes each check: exit code 0.
pub(super) fn passing(name: &str) -> Args {
    let mut a = args(&tmp(name, &program("")), TOOLS);
    a.start = Some([-30.0, 0.0, 100.0]);
    a
}

pub(super) fn started(a: Args) -> (egui::Context, Window) {
    let ctx = egui::Context::default();
    let mut window = Window::with_setup(&ctx, a);
    ended(&ctx, &mut window);
    (ctx, window)
}

/// Open the pop-up with the button `name` of the ribbon.
pub(super) fn open(ctx: &egui::Context, window: &mut Window, name: &str) {
    let at = ctx.read_response(Id::unique(("sim-ribbon", name))).unwrap_or_else(|| panic!("no button {name}")).rect.center();
    click(ctx, window, at);
    settle(ctx, window);
    assert!(is_open(ctx, window), "{name}");
}

pub(super) fn is_open(ctx: &egui::Context, window: &mut Window) -> bool {
    frame(ctx, window, Vec::new()).iter().any(|(t, _)| t.starts_with("Setup: "))
}

/// Replace the text of the field `name` with `value`.
pub(super) fn type_in(ctx: &egui::Context, window: &mut Window, name: &str, value: &str) {
    let id = Id::unique(("sim-field", name));
    let at: Pos2 = ctx.read_response(id).unwrap_or_else(|| panic!("no field {name}")).rect.center();
    click(ctx, window, at);
    let all = Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    frame(ctx, window, vec![all]);
    frame(ctx, window, key(Key::Backspace));
    if !value.is_empty() {
        frame(ctx, window, vec![Event::Text(value.to_owned())]);
    }
    settle(ctx, window);
}

/// Click "Check again" and wait for the result.
pub(super) fn again(ctx: &egui::Context, window: &mut Window) {
    button(ctx, window, "Check again");
    assert!(!is_open(ctx, window), "the pop-up stays: {}", words(ctx, window));
    ended(ctx, window);
}

/// The window shows what `camcraft-sim check` says of its arguments.
pub(super) fn agrees(window: &Window) {
    let words = command::words(window.args().expect("arguments"));
    let o = check(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let out = text(&o);
    assert_eq!(o.status.code(), Some(i32::from(window.exit_code())), "{out}");
    if let Some(model) = window.model() {
        let last = String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or_default().replace("is named above", "is named in the list");
        assert_eq!(model.verdict(), last, "{out}");
        for finding in model.findings() {
            assert!(out.contains(&finding.message), "{:?} is not in {out}", finding.message);
        }
    }
}

/// Click the box `name` of the pop-up: the status bar has some of the names too.
pub(super) fn tick(ctx: &egui::Context, window: &mut Window, name: &str) {
    let painted = frame(ctx, window, Vec::new());
    let head = painted.iter().position(|(t, _)| t.starts_with("Setup: ")).expect("the pop-up");
    let at = painted[head..].iter().find(|(t, _)| t == name).unwrap_or_else(|| panic!("no {name}: {painted:?}")).1.center();
    click(ctx, window, at);
    settle(ctx, window);
}

fn verdict(window: &Window) -> String {
    window.model().map(Model::verdict).unwrap_or_default().to_owned()
}

#[test]
fn each_button_of_the_ribbon_opens_its_pop_up_and_cancel_changes_nothing() {
    let (ctx, mut window) = started(passing("setup-cancel.nc"));
    let before = window.args().cloned();
    for (name, field) in [("Tools", "T1 diameter"), ("Stock", "Stock max X"), ("Fixtures", ""), ("Offsets", "G54 X")] {
        for cancel in [true, false] {
            open(&ctx, &mut window, name);
            assert!(words(&ctx, &mut window).contains(&format!("Setup: {name}")));
            if !field.is_empty() {
                type_in(&ctx, &mut window, field, "77");
            }
            if cancel {
                button(&ctx, &mut window, "Cancel");
            } else {
                frame(&ctx, &mut window, key(Key::Escape));
            }
            settle(&ctx, &mut window);
            assert!(!is_open(&ctx, &mut window), "{name}");
            assert_eq!(window.args().cloned(), before, "{name}");
            assert_eq!(window.exit_code(), 0, "{name}: {}", verdict(&window));
            // The keys go back to the button.
            assert_eq!(ctx.memory(|m| m.focused()), Some(Id::unique(("sim-ribbon", name))), "{name}");
        }
    }
    assert!(!words(&ctx, &mut window).contains("Setup changed"));
}

#[test]
fn a_click_beside_the_pop_up_closes_it_only_while_nothing_is_changed() {
    let (ctx, mut window) = started(passing("setup-beside.nc"));
    open(&ctx, &mut window, "Stock");
    click(&ctx, &mut window, Pos2::new(20.0, 400.0));
    settle(&ctx, &mut window);
    assert!(!is_open(&ctx, &mut window));
    open(&ctx, &mut window, "Stock");
    type_in(&ctx, &mut window, "Stock max X", "45");
    click(&ctx, &mut window, Pos2::new(20.0, 400.0));
    settle(&ctx, &mut window);
    assert!(is_open(&ctx, &mut window), "the work would be lost");
}

#[test]
fn a_tool_that_is_made_too_short_fails_and_passes_again_when_it_is_put_back() {
    let (ctx, mut window) = started(passing("setup-short.nc"));
    assert_eq!(window.exit_code(), 0, "{}", verdict(&window));
    open(&ctx, &mut window, "Tools");
    type_in(&ctx, &mut window, "T1 flute length", "1");
    again(&ctx, &mut window);
    assert_eq!(window.exit_code(), 2, "{}", verdict(&window));
    assert_eq!(window.args().and_then(|a| a.tools[&1].flute), Some(1.0));
    assert!(words(&ctx, &mut window).contains("Setup changed in the window"));
    agrees(&window);
    open(&ctx, &mut window, "Tools");
    type_in(&ctx, &mut window, "T1 flute length", "20");
    again(&ctx, &mut window);
    assert_eq!(window.exit_code(), 0, "{}", verdict(&window));
    agrees(&window);
}

#[test]
fn a_fixture_box_in_the_path_fails_and_passes_again_when_it_is_removed() {
    let (ctx, mut window) = started(passing("setup-box.nc"));
    open(&ctx, &mut window, "Fixtures");
    button(&ctx, &mut window, "Add box");
    settle(&ctx, &mut window);
    for (field, value) in [("min X", "-5"), ("min Y", "-5"), ("min Z", "-9"), ("max X", "5"), ("max Y", "5"), ("max Z", "0")] {
        let (corner, axis) = field.split_once(' ').expect("two words");
        type_in(&ctx, &mut window, &format!("Box 1 {corner} {axis}"), value);
    }
    // A box and the word that nothing stands there are two answers.
    assert!(words(&ctx, &mut window).contains("give one of the two"));
    tick(&ctx, &mut window, "Nothing but the stock stands in the work area");
    again(&ctx, &mut window);
    assert_eq!(window.exit_code(), 2, "{}", verdict(&window));
    assert_eq!(window.args().map(|a| a.fixtures.clone()), Some(vec![[-5.0, -5.0, -9.0, 5.0, 5.0, 0.0]]));
    agrees(&window);
    open(&ctx, &mut window, "Fixtures");
    button(&ctx, &mut window, "Remove box 1");
    settle(&ctx, &mut window);
    again(&ctx, &mut window);
    // No box and no tick is a legal setup: the fixtures are then not judged.
    assert_eq!(window.exit_code(), 3, "{}", verdict(&window));
    agrees(&window);
    open(&ctx, &mut window, "Fixtures");
    tick(&ctx, &mut window, "Nothing but the stock stands in the work area");
    again(&ctx, &mut window);
    assert_eq!(window.exit_code(), 0, "{}", verdict(&window));
}

#[test]
fn the_stock_and_the_offsets_are_checked_again_as_they_were_typed() {
    let (ctx, mut window) = started(passing("setup-stock.nc"));
    open(&ctx, &mut window, "Stock");
    assert!(words(&ctx, &mut window).contains("Size: 80 x 40 x 10 mm"));
    type_in(&ctx, &mut window, "Stock max Z", "5");
    assert!(words(&ctx, &mut window).contains("Size: 80 x 40 x 15 mm"));
    again(&ctx, &mut window);
    assert_eq!(window.args().map(|a| a.stock), Some([-40.0, -20.0, -10.0, 40.0, 20.0, 5.0]));
    agrees(&window);
    open(&ctx, &mut window, "Offsets");
    let painted = words(&ctx, &mut window);
    // G55 to G59 are not stated, and no 0 stands for them.
    assert!(painted.matches("not stated").count() >= 15, "{painted}");
    type_in(&ctx, &mut window, "G54 Z", "-500");
    again(&ctx, &mut window);
    assert_eq!(window.args().and_then(|a| a.wcs.get(&1).copied()), Some([0.0, 0.0, -500.0]));
    assert_ne!(window.exit_code(), 0, "the travel: {}", verdict(&window));
    agrees(&window);
    open(&ctx, &mut window, "Offsets");
    for name in ["G54", "Start"] {
        tick(&ctx, &mut window, name);
    }
    again(&ctx, &mut window);
    let a = window.args().expect("arguments");
    assert!(a.wcs.is_empty() && a.start.is_none(), "{a:?}");
    // The stock still goes up to Z5: the rapid to Z2 runs into it.
    assert_eq!(window.exit_code(), 2, "{}", verdict(&window));
    agrees(&window);
}

#[test]
fn a_value_that_is_not_good_disables_the_button_and_says_why() {
    let (ctx, mut window) = started(passing("setup-bad.nc"));
    for (tab, field, value, why) in [
        ("Tools", "T1 diameter", "", "T1 diameter must be a positive length"),
        ("Tools", "T1 diameter", "6,5", "diameter must be a positive length, not \"6,5\""),
        ("Tools", "T1 flute length", "-2", "flute must be a positive length"),
        ("Tools", "T1 flute length", "20:ball", "flute must be a positive length"),
        ("Tools", "T1 shank diameter", "8", "shank needs a diameter and a length"),
        ("Stock", "Stock max X", "-90", "needs x0 < x1"),
        ("Stock", "Stock min Y", "a", "needs 6 finite numbers"),
        ("Offsets", "G54 X", "", "G54: --wcs needs 3 finite numbers"),
    ] {
        open(&ctx, &mut window, tab);
        type_in(&ctx, &mut window, field, value);
        let painted = words(&ctx, &mut window);
        assert!(painted.contains(why), "{field} {value:?}: {why:?} is not in\n{painted}");
        // The button does nothing.
        button(&ctx, &mut window, "Check again");
        settle(&ctx, &mut window);
        assert!(is_open(&ctx, &mut window), "{field} {value:?}");
        button(&ctx, &mut window, "Cancel");
        settle(&ctx, &mut window);
    }
    assert_eq!(window.exit_code(), 0);
}

#[test]
fn a_tool_is_added_and_removed_and_the_button_of_a_tool_pop_up_edits_it() {
    let (ctx, mut window) = started(passing("setup-add.nc"));
    open(&ctx, &mut window, "Tools");
    button(&ctx, &mut window, "Add tool");
    settle(&ctx, &mut window);
    assert!(words(&ctx, &mut window).contains("T2 diameter must be a positive length"));
    type_in(&ctx, &mut window, "T2 diameter", "6");
    again(&ctx, &mut window);
    assert_eq!(window.args().map(|a| a.tools.len()), Some(2));
    agrees(&window);
    // The row of T2 in the list under the listing, then "Edit" in its pop-up.
    let row = ctx.read_response(Id::unique(("sim-tool", 2_u32))).expect("the row").rect.center();
    click(&ctx, &mut window, row);
    settle(&ctx, &mut window);
    button(&ctx, &mut window, "Edit");
    settle(&ctx, &mut window);
    assert!(words(&ctx, &mut window).contains("Setup: Tools"));
    button(&ctx, &mut window, "Remove T2");
    settle(&ctx, &mut window);
    again(&ctx, &mut window);
    assert_eq!(window.args().map(|a| a.tools.len()), Some(1));
    assert!(ctx.read_response(Id::unique(("sim-tool", 2_u32))).is_none() || !words(&ctx, &mut window).contains("2 stated"));
    agrees(&window);
}

#[test]
fn a_window_made_with_a_job_alone_has_no_edit_controls() {
    let (ctx, mut window) = super::window_tools::listed(super::playback::loaded("setup-none.nc", ""));
    let painted = words(&ctx, &mut window);
    assert!(!painted.contains("Setup") && !painted.contains("Offsets"), "{painted}");
    assert!(window.args().is_none());
}

#[test]
fn the_form_of_the_stock_is_chosen_kept_and_shown_in_the_command() {
    let (ctx, mut window) = started(passing("setup-form.nc"));
    open(&ctx, &mut window, "Stock");
    // The box of this run is 40 mm in Y and 10 mm in Z: a round bar along X does not fit it.
    type_in(&ctx, &mut window, "Stock min Z", "-40");
    button(&ctx, &mut window, "Round along X");
    settle(&ctx, &mut window);
    again(&ctx, &mut window);
    let a = window.args().expect("args").clone();
    assert_eq!((a.form.clone(), a.stock), (StockForm::Round(0), [-40.0, -20.0, -40.0, 40.0, 20.0, 0.0]));
    let line = command::command(&a, command::Shell::Posix);
    assert!(line.contains("--stock '-40,-20,-40,40,20,0,round-x'"), "{line}");
    agrees(&window);
    // The form stays in the pop-up.
    open(&ctx, &mut window, "Stock");
    again(&ctx, &mut window);
    assert_eq!(window.args().map(|a| a.form.clone()), Some(StockForm::Round(0)));
}

#[test]
fn a_mesh_stock_of_the_command_line_is_named_and_kept() {
    let mut a = passing("setup-mesh.nc");
    let mesh = super::stock_forms::overhang("setup-mesh", 0);
    (a.form, a.stock) = (StockForm::Mesh(mesh.clone()), [0.0; 6]);
    let ctx = egui::Context::default();
    let mut window = Window::with_setup(&ctx, a);
    ended(&ctx, &mut window);
    open(&ctx, &mut window, "Stock");
    assert!(words(&ctx, &mut window).contains("setup-mesh.stl"));
    again(&ctx, &mut window);
    assert_eq!(window.args().map(|a| a.form.clone()), Some(StockForm::Mesh(mesh)));
}
