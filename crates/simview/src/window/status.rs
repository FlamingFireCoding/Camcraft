//! The status bar of the window (#9456): what the picture is and is not and
//! the machine that it shows, in the words of #2587, and at the right the
//! names that the caller stated. It shows no result: the check has it.
//! Provenance: our own layout over egui's panel and frame.

use camcraft_sim::machine_model::BodySource;
use egui::{Align, Color32, Label, Layout, Margin, Rect, RichText, TextStyle, Ui, UiBuilder, pos2};

use super::{Kind, ink, weak};
use crate::playback::Playback;
use crate::viewer::Model;

/// The names at the right, each with what it is: from the left.
fn names(model: &Model, playback: Option<&Playback>) -> Vec<(String, &'static str)> {
    let mut names = Vec::new();
    if let Some(playback) = playback {
        names.push(("mm".to_owned(), "The unit of each length that the window shows"));
        names.extend(playback.offset().map(|offset| (offset.to_owned(), "The work offset of the move at the playhead")));
    }
    let stated = model.stated();
    names.extend(stated.control.iter().map(|control| (control.clone(), "The control: the dialect, or the post that states it")));
    names.extend(stated.machine.iter().map(|machine| (machine.clone(), "The machine file")));
    names
}

pub(super) fn show(ui: &mut Ui, model: &Model) {
    let playback = model.playback().and_then(Result::ok);
    let pills = names(model, playback);
    if playback.is_none() && pills.is_empty() {
        return;
    }
    egui::Panel::bottom("sim-status").show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            for (name, what) in pills.iter().rev() {
                pill(ui, name, what);
            }
            // The sentences take the room that is left, and wrap in it.
            if let Some(playback) = playback {
                // A row is as high as its text, and starts where the text of a
                // name starts. With the height of the bar for a row, egui makes
                // the first row that high, and a bar whose sentences wrap would
                // grow by one row at each frame.
                let room = ui.available_rect_before_wrap();
                let top = room.top() + f32::from(PILL_INSET) + ui.visuals().window_stroke().width;
                let row = Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), top + ui.text_style_height(&TextStyle::Small)));
                let wrapped = Layout::left_to_right(Align::Min).with_main_wrap(true);
                ui.scope_builder(UiBuilder::new().max_rect(row).layout(wrapped), |ui| notes(ui, playback));
            }
        });
    });
}

/// The room over and under the text of a name, inside its frame.
const PILL_INSET: i8 = 1;
/// The most width of the text of a name. A longer name ends in an ellipsis,
/// so that a long file name leaves room for the sentences.
const PILL_MOST: f32 = 180.0;

/// A name in a small frame.
fn pill(ui: &mut Ui, name: &str, what: &str) {
    let visuals = ui.visuals();
    let frame = egui::Frame::new()
        .fill(visuals.faint_bg_color)
        .stroke(visuals.window_stroke())
        .corner_radius(visuals.widgets.noninteractive.corner_radius)
        .inner_margin(Margin::symmetric(6, PILL_INSET));
    frame.show(ui, |ui| {
        ui.set_max_width(PILL_MOST);
        // egui shows a name that it cut in full, under the pointer.
        ui.add(Label::new(RichText::new(name).small()).truncate()).on_hover_text(what);
    });
}

/// What the picture is and is not; a warning first.
fn notes(ui: &mut Ui, playback: &Playback) {
    let (warn, dim) = (ink(ui.visuals(), Kind::NotJudged), weak(ui.visuals()));
    let say = |ui: &mut Ui, colour: Color32, text: &str| {
        ui.label(RichText::new(text).small().color(colour));
    };
    if let Some(note) = playback.note() {
        say(ui, warn, note);
    }
    if playback.at_most_a_cell_thick() {
        say(ui, warn, "The stock is not thicker than a cell: the picture can be empty.");
    }
    let cell = playback.cell();
    let coarse = playback.tool_at(playback.transport.at(), 0.0).is_some_and(|t| t.radius < cell);
    let coarse = if coarse { ", coarser than the tool" } else { "" };
    say(ui, dim, &format!("Material only, not a check. Cells of {cell:.2} mm{coarse}. The tool shows through the stock."));
    let machine = match playback.machine() {
        Ok(rig) => {
            let source = if rig.source() == BodySource::Urdf { "URDF" } else { "generated" };
            format!("Machine {}: its {source} model at the playhead, as edges. The machine model check judges it, not the picture.", rig.name())
        }
        Err(why) => format!("The machine is not drawn: {why}"),
    };
    say(ui, dim, &machine);
}
