//! What a screen reader gets of the setup of the window, the contrast of each
//! of its texts in both themes, and its place in the least window. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/setup, src/window/top.rs and
//! src/window/ribbon.rs.
//!
//! Provenance: relative luminance and contrast ratio as W3C WCAG 2.1 defines
//! them (success criterion 1.4.3); our own fixtures.

use camcraft_simview::window::{LEAST_SIZE, Window, look};
use egui::{Id, Pos2, RawInput, Rect, Role, Theme};

use super::window_contrast::{ratio, read};
use super::window_path::shapes;
use super::window_playback::{button, frame_in};
use super::window_setup::{again, ended, open, passing, settle, started, type_in};
use super::{program, tmp};

/// The role and the name of each control.
fn nodes(ctx: &egui::Context, window: &mut Window) -> Vec<(Role, String)> {
    ctx.enable_accesskit();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0))), ..Default::default() };
    let mut full = ctx.run_ui(input, |ui| window.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("a tree");
    update.nodes.iter().map(|(_, n)| (n.role(), n.label().or(n.value()).unwrap_or_default().to_owned())).collect()
}

#[test]
fn each_control_of_the_pop_ups_has_a_role_and_a_name() {
    let (ctx, mut window) = started(passing("setup-names.nc"));
    let all = nodes(&ctx, &mut window);
    for name in ["Tools", "Stock", "Fixtures", "Offsets"] {
        assert!(all.contains(&(Role::Button, name.to_owned())), "{name}: {all:#?}");
    }
    let fields = |names: &[&str]| names.iter().map(|n| (Role::TextInput, (*n).to_owned())).collect::<Vec<_>>();
    let cases = [
        ("Tools", fields(&["T1 diameter", "T1 flute length", "T1 shank diameter", "T1 shank length", "T1 holder diameter", "T1 holder length"])),
        ("Stock", fields(&["Stock min X", "Stock min Y", "Stock min Z", "Stock max X", "Stock max Y", "Stock max Z"])),
        ("Fixtures", vec![(Role::CheckBox, "Nothing but the stock stands in the work area".to_owned()), (Role::Button, "Add box".to_owned())]),
        ("Offsets", fields(&["G54 X", "G54 Y", "G54 Z", "Start X", "Start Y", "Start Z"])),
    ];
    for (tab, mut want) in cases {
        open(&ctx, &mut window, tab);
        let all = nodes(&ctx, &mut window);
        want.extend([(Role::Button, "Check again".to_owned()), (Role::Button, "Cancel".to_owned())]);
        for node in want {
            assert!(all.contains(&node), "{tab}: {node:?} is not in {all:#?}");
        }
        button(&ctx, &mut window, "Cancel");
        settle(&ctx, &mut window);
    }
}

/// Each text of `window` but the disabled ones reads at 4.5:1 or more.
fn reads(ctx: &egui::Context, window: &mut Window, theme: Theme, what: &str, exempt: &[&str]) {
    settle(ctx, window);
    let style = ctx.global_style();
    assert_eq!(style.visuals.dark_mode, theme == Theme::Dark);
    let all = read(&shapes(ctx, window), style.visuals.panel_fill);
    // A pop-up is over a backdrop, on its own ground: read what it painted.
    let from = all.iter().position(|p| p.text.starts_with("Setup: ")).unwrap_or(0);
    for p in all.iter().skip(from).filter(|p| !p.text.trim().is_empty() && !exempt.contains(&p.text.as_str())) {
        let got = ratio(p.ink, p.ground);
        assert!(got >= 4.5, "{theme:?} {what}: {:?} reads {got:.2}:1 ({:?} on {:?})", p.text, p.ink, p.ground);
    }
}

#[test]
fn each_text_of_the_setup_reads_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let (ctx, mut window) = started(passing("setup-ink.nc"));
        look::install(&ctx);
        ctx.set_theme(theme);
        for tab in ["Tools", "Stock", "Fixtures", "Offsets"] {
            open(&ctx, &mut window, tab);
            reads(&ctx, &mut window, theme, tab, &[]);
            button(&ctx, &mut window, "Cancel");
            settle(&ctx, &mut window);
        }
        // A reason, under the fields. The button is then disabled: WCAG exempts it.
        open(&ctx, &mut window, "Tools");
        type_in(&ctx, &mut window, "T1 diameter", "");
        reads(&ctx, &mut window, theme, "a bad value", &["Check again"]);
        button(&ctx, &mut window, "Cancel");
        settle(&ctx, &mut window);
        // The top bar of a changed run.
        open(&ctx, &mut window, "Stock");
        type_in(&ctx, &mut window, "Stock max Z", "1");
        again(&ctx, &mut window);
        reads(&ctx, &mut window, theme, "changed", &[]);
        // The way back of a failed run.
        let mut a = passing("setup-ink-failed.nc");
        a.program = tmp("setup-ink-t2.nc", &program("G0 Z10.\nT2 M6\n"));
        let mut failed = Window::with_setup(&ctx, a);
        ctx.set_theme(theme);
        ended(&ctx, &mut failed);
        reads(&ctx, &mut failed, theme, "failed", &[]);
    }
}

#[test]
fn the_ribbon_and_each_pop_up_fit_in_the_least_window() {
    let size = egui::Vec2::from(LEAST_SIZE);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let (ctx, mut window) = started(passing("setup-least.nc"));
    let small = |window: &mut Window, events: Vec<egui::Event>| {
        for event in events {
            frame_in(&ctx, window, size, vec![event]);
        }
        for _ in 0..6 {
            frame_in(&ctx, window, size, Vec::new());
        }
        frame_in(&ctx, window, size, Vec::new())
    };
    small(&mut window, Vec::new());
    let buttons: Vec<Rect> = ["Toolpath", "Machine", "Findings", "Fit view", "Tools", "Stock", "Fixtures", "Offsets"]
        .iter()
        .map(|name| ctx.read_response(Id::unique(("sim-ribbon", *name))).unwrap_or_else(|| panic!("no {name}")).rect)
        .collect();
    for (i, a) in buttons.iter().enumerate() {
        assert!(screen.contains_rect(*a), "{a:?}");
        assert!(buttons[i + 1..].iter().all(|b| !a.intersects(*b)), "{buttons:?}");
    }
    let click = |pos| {
        let at = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        vec![egui::Event::PointerMoved(pos), at(true), at(false), egui::Event::PointerGone]
    };
    for name in ["Tools", "Stock", "Fixtures", "Offsets"] {
        let at = ctx.read_response(Id::unique(("sim-ribbon", name))).expect("the button").rect.center();
        let painted = small(&mut window, click(at));
        let head = painted.iter().position(|(t, _)| t == &format!("Setup: {name}")).unwrap_or_else(|| panic!("no pop-up of {name}"));
        for want in ["Check again", "Cancel"] {
            let at = painted.iter().find(|(t, _)| t == want).unwrap_or_else(|| panic!("{name}: no {want}")).1;
            assert!(screen.contains_rect(at), "{name}: {want} at {at:?}");
        }
        assert!(screen.contains_rect(painted[head].1), "{name}");
        small(&mut window, vec![super::window_playback::key(egui::Key::Escape).remove(0)]);
    }
}
