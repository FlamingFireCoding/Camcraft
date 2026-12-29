//! The top bar of the window (#9456): the name of the program, and the file
//! that the window shows, on the ground of an app bar of the look. It shows
//! no result: the check has it.
//! Provenance: our own layout over egui's panel and frame.

use egui::{Align, Color32, Label, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};

use super::setup::{Changed, Setup};
use super::{file_of, look};

/// The height of the bar, in points.
pub(super) const HEIGHT: f32 = 36.0;

pub(super) fn show(ui: &mut Ui, path: &str, setup: Option<&mut Setup>) {
    let (ground, ink, rule) = look::bar(ui.visuals());
    let frame = egui::Frame::new().fill(ground).inner_margin(Margin::symmetric(12, 0));
    egui::Panel::top("sim-top").exact_size(HEIGHT).frame(frame).show_separator_line(false).show(ui, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new("CamCraft Simulator").strong().color(ink));
            let (between, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
            ui.painter().vline(between.center().x, between.y_range(), Stroke::new(1.0, rule));
            // What was changed in the window stands at the right, so that nobody
            // takes the result for the one of the command line.
            if let Some(setup) = setup.filter(|setup| setup.changed != Changed::No) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    changed(ui, setup, ink, rule);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| file(ui, path, ink));
                });
                return;
            }
            file(ui, path, ink);
        });
    });
}

/// The line of a changed run, from the right: its button and what it says.
fn changed(ui: &mut Ui, setup: &mut Setup, ink: Color32, rule: Color32) {
    // The bar has a ground of its own: the button has the text of the bar.
    let button = egui::Button::new(RichText::new("Copy command").color(ink)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, rule));
    let copy = ui.add(button).on_hover_text("Copy the camcraft-sim check command of what the window shows");
    if copy.has_focus() {
        ui.painter().rect_stroke(copy.rect, 2.0, Stroke::new(2.0, ink), egui::StrokeKind::Outside);
    }
    if copy.clicked() {
        ui.ctx().copy_text(setup.command());
        setup.copied = true;
    }
    let what = match setup.changed {
        _ if setup.copied => "Command copied",
        Changed::Program => "Program dropped on the window",
        _ => "Setup changed in the window",
    };
    ui.label(RichText::new(what).color(ink));
}

/// The name of the file, in the room that is left.
fn file(ui: &mut Ui, path: &str, ink: Color32) {
            // The file takes the room that is left. egui has a text of its
            // own for a name that it cut, the name in full. It comes before
            // each other text, and a screen reader then gets it in the place
            // of the path. The path has the name, so that text is off.
            ui.add(Label::new(RichText::new(file_of(path)).color(ink)).truncate().show_tooltip_when_elided(false)).on_hover_text(path);
}
