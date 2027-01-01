//! The fields of the setup pop-up, and its tabs of the stock, the fixtures and
//! the work offsets. A value that the user did not state is shown as not
//! stated, never as 0.
//! Provenance: our own layout over egui's grid and text field.

use egui::{Id, Label, Response, RichText, Stroke, StrokeKind, TextEdit, Ui, vec2};

use super::draft::{Draft, Point};
use crate::check::args::StockForm;
use crate::window::{rounded, weak};

/// The width of a field of a number.
pub(super) const FIELD: f32 = 84.0;
const NOT_STATED: &str = "not stated";
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// The frame that shows where the keys are, as on the ribbon.
pub(super) fn ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect, 2.0, Stroke::new(2.0, ui.visuals().text_color()), StrokeKind::Outside);
    }
}

/// A field of one value, under the name that a screen reader gets.
pub(super) fn field(ui: &mut Ui, name: &str, value: &mut String, enabled: bool) -> Response {
    let dim = weak(ui.visuals());
    let response = ui.scope(|ui| {
        // The hint of egui is fainter than the look's weak text, which reads on a field.
        ui.visuals_mut().weak_text_color = Some(dim);
        let edit = TextEdit::singleline(value).id(Id::unique(("sim-field", name))).desired_width(FIELD).min_size(vec2(FIELD + 8.0, 0.0)).hint_text(RichText::new(NOT_STATED).color(dim));
        // The least size: a grid would give each column a width of its own.
        ui.add_enabled(enabled, edit)
    }).inner;
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(enabled, value.as_str(), value.as_str(), NOT_STATED);
        info.label = Some(name.to_owned());
        info
    });
    response
}

/// A field that the sim job answers: nothing can be typed in it.
fn from_job(ui: &mut Ui, name: &str) {
    let mut text = "from the job".to_owned();
    field(ui, name, &mut text, false);
}

fn value_field(ui: &mut Ui, job: bool, name: &str, value: &mut String) {
    if job {
        from_job(ui, name);
    } else {
        field(ui, name, value, true);
    }
}

fn head(ui: &mut Ui, first: &str) {
    ui.label(first);
    for axis in AXES {
        ui.label(axis);
    }
    ui.end_row();
}

/// The two corners of a box, `values` as x0, y0, z0, x1, y1, z1.
fn corners(ui: &mut Ui, job: bool, name: &str, values: &mut [String; 6]) {
    egui::Grid::new(("sim-box", name)).num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
        head(ui, "");
        for (row, corner) in values.chunks_mut(3).zip(["Min", "Max"]) {
            ui.label(corner);
            for (value, axis) in row.iter_mut().zip(AXES) {
                value_field(ui, job, &format!("{name} {} {axis}", corner.to_lowercase()), value);
            }
            ui.end_row();
        }
    });
}

/// The size of the stock in words, where both corners are numbers.
fn size(values: &[String; 6]) -> Option<String> {
    let v: Vec<f64> = values.iter().filter_map(|v| v.trim().parse().ok().filter(|v: &f64| v.is_finite())).collect();
    let [x0, y0, z0, x1, y1, z1] = v[..] else { return None };
    (x1 > x0 && y1 > y0 && z1 > z0).then(|| format!("{} x {} x {} mm", rounded(x1 - x0), rounded(y1 - y0), rounded(z1 - z0)))
}

/// The choice of the stock's form: the box, or a round bar that fills it.
fn forms(ui: &mut Ui, form: &mut StockForm) {
    ui.horizontal(|ui| {
        let choices = [(StockForm::Box, "Box"), (StockForm::Round(0), "Round along X"), (StockForm::Round(1), "Round along Y"), (StockForm::Round(2), "Round along Z")];
        for (value, name) in choices {
            let choice = ui.radio_value(form, value, name);
            ring(ui, &choice);
        }
    });
}

pub(super) fn stock(ui: &mut Ui, draft: &mut Draft) {
    if let StockForm::Mesh(file) = &draft.form {
        ui.add(Label::new(format!("The stock is the mesh of the file {file}, given on the command line, in the frame of the program's first work offset.")).wrap());
        return;
    }
    // The form of a job's stock is not in the draft, so the pop-up does not show one.
    if !draft.job {
        ui.add(Label::new("The stock is a box, or a round bar that fills the box, in the frame of the program's first work offset.").wrap());
        ui.add_space(6.0);
        forms(ui, &mut draft.form);
    }
    ui.add_space(6.0);
    corners(ui, draft.job, "Stock", &mut draft.stock);
    ui.add_space(6.0);
    let size = if draft.job { "from the job".to_owned() } else { size(&draft.stock).unwrap_or_else(|| "not known".to_owned()) };
    ui.label(format!("Size: {size}"));
}

pub(super) fn fixtures(ui: &mut Ui, draft: &mut Draft) {
    ui.add(Label::new("A box is a vise, a clamp or the table, in the frame of the stock. With no box and no tick, the check names the fixtures as not judged.").wrap());
    ui.add_space(6.0);
    let tick = ui.add_enabled(!draft.job, egui::Checkbox::new(&mut draft.no_fixture, "Nothing but the stock stands in the work area"));
    ring(ui, &tick);
    let mut removed = None;
    for (i, values) in draft.fixtures.iter_mut().enumerate() {
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(format!("Box {}", i + 1));
            let remove = ui.button(format!("Remove box {}", i + 1));
            ring(ui, &remove);
            if remove.clicked() {
                removed = Some(i);
            }
        });
        corners(ui, draft.job, &format!("Box {}", i + 1), values);
    }
    if let Some(i) = removed {
        draft.fixtures.remove(i);
    }
    ui.add_space(6.0);
    let add = ui.add_enabled(!draft.job, egui::Button::new("Add box"));
    ring(ui, &add);
    if add.clicked() {
        draft.fixtures.push(Default::default());
    }
}

/// A row of a point that the user states or not.
fn point(ui: &mut Ui, name: &str, point: &mut Point) {
    let tick = ui.checkbox(&mut point.stated, name);
    ring(ui, &tick);
    for (value, axis) in point.at.iter_mut().zip(AXES) {
        if point.stated {
            field(ui, &format!("{name} {axis}"), value, true);
        } else {
            let dim = weak(ui.visuals());
            let height = ui.spacing().interact_size.y;
            // As wide as a field with its margin, so that the columns stay.
            ui.allocate_ui_with_layout(vec2(FIELD + 8.0, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(FIELD + 8.0);
                ui.colored_label(dim, NOT_STATED);
            });
        }
    }
    ui.end_row();
}

pub(super) fn offsets(ui: &mut Ui, draft: &mut Draft) {
    let about = "A work offset is its machine position: where the spindle nose is when it is at the zero of the offset. \
                 The check adds the whole length of each tool (flute, shank and holder) in Z.";
    ui.add(Label::new(about).wrap());
    ui.add_space(6.0);
    egui::Grid::new("sim-offsets").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
        head(ui, "Stated");
        for (i, value) in draft.wcs.iter_mut().enumerate() {
            point(ui, &format!("G{}", 54 + i), value);
        }
    });
    ui.separator();
    ui.add(Label::new("Start: the tool tip before the first move, in the frame of its work offset.").wrap());
    egui::Grid::new("sim-start").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
        head(ui, "Stated");
        point(ui, "Start", &mut draft.start);
    });
}
