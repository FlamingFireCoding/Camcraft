//! #2587: the machine in the 3D pane of the window, in a plain egui
//! context: drawn in the picture at the playhead, turned off and on, fitted, and
//! named when it cannot be drawn. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/scene.rs.
//!
//! Provenance: our own tests over our own fixtures.

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::viewer::load;
use camcraft_simview::playback::{Side, Steel};
use camcraft_simview::window::Window;

use super::indexed_play::TWO_SLOTS;
use super::playback::loaded;
use super::viewer::args;
use super::window_playback::{button, drawn, frame, open, playback, words};
use super::{at, program, tmp, tree_mch, STOCK, TOOLS};

/// How many pixels of the picture show the spindle side, the work side and
/// the holder, and how many of all have the stock behind them.
fn steel(window: &Window) -> [usize; 4] {
    let all: Vec<Steel> = window.picture().into_iter().flat_map(|p| p.steel.iter().flatten()).filter(|s| s.side.of_machine()).copied().collect();
    let of = |side| all.iter().filter(|s| s.side == side).count();
    [of(Side::Head), of(Side::Work), of(Side::Tool), all.iter().filter(|s| s.before_stock).count()]
}

/// Press "Fit machine" or "Fit view" and wait for the full picture from the
/// new eye: until then the pane shows the picture of the old one.
fn fit(ctx: &egui::Context, window: &mut Window, label: &str) {
    button(ctx, window, label);
    for _ in 0..3000 {
        frame(ctx, window, Vec::new());
        if window.picture().is_some_and(|p| Some(p.camera) == window.camera() && !p.quick) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no picture after {label}");
}

/// Frames until a settled picture with (or without) the machine is shown.
fn settled(ctx: &egui::Context, window: &mut Window, machine: bool) {
    for _ in 0..3000 {
        frame(ctx, window, Vec::new());
        if window.picture().is_some_and(|p| p.machine == machine && !p.quick) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no picture with machine = {machine}");
}

#[test]
fn the_machine_is_in_the_picture_and_moves_with_the_playhead() {
    let (ctx, mut window) = open(loaded("machine-pane.nc", ""));
    drawn(&ctx, &mut window, 0);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Machine vmc-tree.mch: its generated model at the playhead, as solid faces."), "{painted}");
    assert!(painted.contains("The machine model check judges it, not the picture."), "{painted}");
    // Fitted to the stock, the spindle 70 mm over the tip is out of the frame.
    let [_, work, tool, _] = steel(&window);
    assert!(work > 0 && tool > 0, "the table and the holder are drawn: {:?}", steel(&window));
    fit(&ctx, &mut window, "Fit machine");
    let [head, work, tool, _] = steel(&window);
    assert!(head > 0 && work > 0 && tool > 0, "each side is drawn: {:?}", steel(&window));
    let first = window.picture().expect("a picture").steel.clone();
    // The fourth move is the slot along X: past it, the spindle stands 60 mm over.
    for _ in 0..4 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 4);
    assert_ne!(first, window.picture().expect("a picture").steel, "the spindle moved with the playhead");
}

#[test]
fn the_machine_can_be_turned_off_and_on() {
    let (ctx, mut window) = open(loaded("machine-off.nc", ""));
    let (_, with) = drawn(&ctx, &mut window, 0);
    assert!(steel(&window)[1] > 0);
    button(&ctx, &mut window, "Machine");
    settled(&ctx, &mut window, false);
    assert_eq!(steel(&window), [0; 4], "turned off");
    let cutter = |window: &Window| window.picture().into_iter().flat_map(|p| p.steel.iter().flatten()).filter(|s| s.side == Side::Cutter).count();
    assert!(cutter(&window) > 0, "the part of the tool that cuts stays");
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("at the playhead, switched off.") && !painted.contains("solid faces"), "{painted}");
    let (_, without) = drawn(&ctx, &mut window, 0);
    assert_eq!(with, without, "the picture of the stock is the same with and without the machine");
    button(&ctx, &mut window, "Machine");
    settled(&ctx, &mut window, true);
    assert!(steel(&window)[1] > 0, "on again");
}

#[test]
fn the_view_can_be_fitted_to_the_machine_and_back_to_the_stock() {
    let (ctx, mut window) = open(loaded("machine-fit.nc", ""));
    drawn(&ctx, &mut window, 0);
    let near = window.camera().expect("an eye");
    fit(&ctx, &mut window, "Fit machine");
    let far = window.camera().expect("an eye");
    assert!(far.distance > 3.0 * near.distance, "{near:?} {far:?}");
    // All of the machine is in the frame.
    let p = window.picture().expect("a picture");
    assert_eq!(p.camera, far);
    let faces = playback(&window).machine_at(0, 0.0).expect("poses");
    let (w, h) = (f64::from(p.w), f64::from(p.h));
    for c in faces.iter().flat_map(|f| f.corners) {
        let (x, y) = p.eye().project(c, w, h).expect("in front of the eye");
        assert!((0.0..=w).contains(&x) && (0.0..=h).contains(&y), "{c:?} is at {x}, {y} of {w} x {h}");
    }
    fit(&ctx, &mut window, "Fit view");
    assert_eq!(window.camera(), Some(near), "the stock again");
}

/// Whether the button `label` is off, as a screen reader is told.
fn off(ctx: &egui::Context, window: &mut Window, label: &str) -> bool {
    ctx.enable_accesskit();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 750.0));
    let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| window.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("the tree for a screen reader");
    let (_, node) = update.nodes.iter().find(|(_, n)| n.label() == Some(label)).unwrap_or_else(|| panic!("no {label:?}"));
    node.is_disabled()
}

/// The words of the pane with the shipped machines at hand, and a picture that
/// has the table in it.
fn pane(name: &str, machine: Option<String>) -> String {
    let mut a = args(&tmp(name, &program("")), TOOLS);
    (a.machine, a.wcs) = (machine, Default::default());
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    fit(&ctx, &mut window, "Fit machine");
    let [head, work, ..] = steel(&window);
    assert!(head > 0 && work > 0, "{name}: both sides are drawn: {:?}", steel(&window));
    words(&ctx, &mut window)
}

#[test]
fn a_machine_or_a_place_that_is_not_stated_is_drawn_and_said() {
    let boxes = pane("pane-boxes.nc", Some(tree_mch()));
    assert!(boxes.contains("Yours is not drawn: vmc-tree.mch states no 3D model (urdf)."), "{boxes}");
    let own = pane("pane-own.nc", Some(at("assets/machines/generic-vmc.mch")));
    assert!(own.contains("Machine generic-vmc.mch: its URDF model, as solid faces. No machine position is stated, so the stock is shown on the middle of its table, and no check reads that place."), "{own}");
    assert!(own.contains("NOT JUDGED"), "{own}");
    let none = pane("pane-none.nc", None);
    assert!(none.contains("A generic 3-axis machine, as solid faces, with the stock on the middle of its table. Nothing is judged on it. Yours is not drawn: no machine file is given (--machine)."), "{none}");
}

#[test]
fn each_step_poses_the_machine_one_time() {
    let (ctx, mut window) = open(loaded("machine-poses.nc", ""));
    drawn(&ctx, &mut window, 0);
    let first = playback(&window).machine_poses();
    // While the stock is being cut, the playhead and the picture are at two places.
    for at in 1..=4 {
        button(&ctx, &mut window, "Step forward");
        drawn(&ctx, &mut window, at);
        assert_eq!(playback(&window).machine_poses() - first, at as u32, "after step {at}");
    }
}

#[test]
fn a_tool_with_no_stated_length_has_no_machine_to_fit() {
    let (nc, post, mch) = (tmp("machine-no-length.nc", &program("")), at("assets/posts/fanuc.cps"), tree_mch());
    let raw: Vec<String> = [nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", "T1=10", "--wcs", "G54=0,0,50"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    let eye = window.camera();
    button(&ctx, &mut window, "Fit machine");
    assert_eq!(window.camera(), eye, "the view stays");
    assert!(off(&ctx, &mut window, "Fit machine") && !off(&ctx, &mut window, "Fit view"));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("The machine does not pose here: the whole length of this tool is not stated"), "{painted}");
}

#[test]
fn a_part_at_an_a_index_is_named_and_the_machine_is_not_drawn_there() {
    let mut a = args(&tmp("machine-turned.nc", &program(TWO_SLOTS)), TOOLS);
    a.indexed_a = Some(camcraft_gcode::IndexedA { reversed: false });
    let (ctx, mut window) = open(load(&a).expect("the inputs are good"));
    drawn(&ctx, &mut window, 0);
    assert!(steel(&window)[1] > 0 && !words(&ctx, &mut window).contains("the part turned to"));
    for _ in 0..5 {
        button(&ctx, &mut window, "Step forward");
    }
    drawn(&ctx, &mut window, 5);
    settled(&ctx, &mut window, false);
    let painted = words(&ctx, &mut window);
    for want in ["Move 6 of 11, line 14, the part turned to A90", "The machine does not pose here: the part is at A90, and the model has no A axis that turns it", "at the playhead, not drawn here."] {
        assert!(painted.contains(want), "{want:?}:\n{painted}");
    }
    assert_eq!(steel(&window), [0; 4]);
}

/// The columns of the picture that show the stock: the first and the last.
fn stock_columns(window: &Window) -> (usize, usize) {
    let p = window.picture().expect("a picture");
    let w = p.w as usize;
    let on = |x: &usize| p.shade.iter().skip(*x).step_by(w).any(|s| *s > 0);
    ((0..w).find(on).expect("stock"), (0..w).rfind(on).expect("stock"))
}

#[test]
fn the_machine_stands_still_and_hold_part_holds_the_part() {
    let (ctx, mut window) = open(loaded("machine-still.nc", ""));
    button(&ctx, &mut window, "Front");
    let to = |ctx: &egui::Context, window: &mut Window, at: usize| {
        button(ctx, window, "Step forward");
        drawn(ctx, window, at);
    };
    for at in 1..=3 {
        to(&ctx, &mut window, at);
    }
    // The fourth move is the slot, 60 mm along X: the table carries the part.
    let before = stock_columns(&window);
    to(&ctx, &mut window, 4);
    let after = stock_columns(&window);
    assert!(before.0.abs_diff(after.0) > 40, "the part goes with the table: {before:?} {after:?}");
    let eye = window.picture().expect("a picture").eye();
    button(&ctx, &mut window, "Hold part");
    settled(&ctx, &mut window, true);
    drawn(&ctx, &mut window, 4);
    let held = window.picture().expect("a picture").eye().target - eye.target;
    assert!(held.x.abs() < 1e-9 && held.y.abs() < 1e-9 && held.z.abs() < 1e-9, "the view does not jump: {held:?}");
    let before = stock_columns(&window);
    button(&ctx, &mut window, "Step back");
    drawn(&ctx, &mut window, 3);
    let after = stock_columns(&window);
    assert!(before.0.abs_diff(after.0) <= 2 && before.1.abs_diff(after.1) <= 2, "the part stands still: {before:?} {after:?}");
}

#[test]
fn a_picture_at_rest_has_each_pixel_of_the_view() {
    let (ctx, mut window) = open(loaded("machine-pixels.nc", ""));
    drawn(&ctx, &mut window, 0);
    let (rect, p) = (super::window_layout::view(&ctx), window.picture().expect("a picture"));
    // Two each way for each pixel of the screen, so that an edge is smooth.
    assert!((rect.width() - 0.5 * p.w as f32).abs() < 1.0 && (rect.height() - 0.5 * p.h as f32).abs() < 1.0, "{rect:?}: {} x {}", p.w, p.h);
}
