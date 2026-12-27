//! The findings of the window (#2587, #9456): the result of the check, one
//! row of two lines for each finding (kind, check and NC lines, then the
//! message), and the selected message. Only the visible rows are laid out.
//! Provenance: our own list over egui's virtual scroll area.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Align, Id, Layout, RichText, Role, ScrollArea, Sense, TextFormat, TextStyle, Ui, Visuals, WidgetInfo, pos2, vec2};

use super::{Kind, View, cut, ink, on_row, result_kind, scrolled, weak};
use crate::check::report::{Finding, NcLines};
use crate::viewer::Model;

/// The most characters of a message in a row, and below the list.
const IN_ROW: usize = 200;
const BELOW: usize = 4000;
/// In the card over the 3D view: the most rows of the list, and the height
/// of the selected message.
const ROWS: usize = 5;
const SELECTED: f32 = 96.0;

/// The NC lines of a finding in words, a long list shortened.
fn lines_of(f: &Finding) -> String {
    match &f.lines {
        None => "no line".to_owned(),
        Some(NcLines::One(l)) => format!("line {l}"),
        Some(NcLines::Block(a, b)) => format!("lines {a}-{b}"),
        Some(NcLines::List(v)) => {
            let shown: Vec<String> = v.iter().take(6).map(ToString::to_string).collect();
            let more = v.len().saturating_sub(shown.len());
            let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
            format!("lines {}{tail}", shown.join(", "))
        }
    }
}

fn title(f: &Finding) -> String {
    let kind = f.kind.label().trim_end();
    match &f.check {
        Some(check) => format!("{kind}  {check}  ({})", lines_of(f)),
        None => kind.to_owned(),
    }
}

/// The check's own result line, the counts, and each check with findings
/// that are not listed: from the top down.
fn head(visuals: &Visuals, path: &str, model: &Model) -> Vec<RichText> {
    let fail = ink(visuals, Kind::Fail);
    let mut lines = vec![
        RichText::new(model.verdict()).heading().color(ink(visuals, result_kind(model))),
        RichText::new(format!("{path} - {} FAIL, {} NOT JUDGED", model.fail_count(), model.not_judged_count())),
    ];
    let more = |(check, n): &(String, usize)| format!("FAIL  {check}: {n} more findings are not listed, and their lines are not marked");
    lines.extend(model.withheld().iter().map(|held| RichText::new(more(held)).color(fail)));
    lines
}

/// The selected finding in full, or how to select one.
fn selected(ui: &mut Ui, model: &Model) {
    match model.selected().and_then(|i| model.findings().get(i)) {
        Some(f) => {
            ui.colored_label(ink(ui.visuals(), f.kind), title(f));
            ui.label(cut(&f.message, BELOW).as_ref());
        }
        None => {
            ui.colored_label(weak(ui.visuals()), "Select a finding or a marked line.");
        }
    }
}

/// The height of one row of the list.
fn row_height(ui: &Ui) -> f32 {
    2.0 * ui.text_style_height(&TextStyle::Body) + 4.0
}

/// The findings in all of `ui`: for a program with no 3D playback.
pub(super) fn show(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    egui::Panel::bottom("sim-selected").default_size(120.0).resizable(true).show(ui, |ui| {
        ScrollArea::vertical().id_salt("sim-selected").auto_shrink([false, false]).show(ui, |ui| selected(ui, model));
    });
    for line in head(ui.visuals(), path, model) {
        ui.label(line);
    }
    ui.separator();
    list(ui, model, view);
}

/// `add` in a block `height` high at the lower edge of what is left of
/// `ui`, laid out from its top.
fn block(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.set_min_size(size);
        add(ui);
    });
}

/// The findings in a card that fills from its lower edge, so the lowest
/// part is the first: as high as its rows, to `ROWS` of them.
pub(super) fn card(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    if model.selected().is_some() {
        block(ui, SELECTED, |ui| {
            ScrollArea::vertical().id_salt("sim-selected").auto_shrink([false, false]).show(ui, |ui| selected(ui, model));
        });
    } else {
        selected(ui, model);
    }
    ui.separator();
    // What a head of three lines leaves for the rows.
    let left = ui.available_height() - 3.0 * ui.text_style_height(&TextStyle::Heading);
    let rows = model.findings().len().clamp(1, ROWS) as f32 * row_height(ui);
    block(ui, rows.min(left).max(row_height(ui)), |ui| list(ui, model, view));
    ui.separator();
    for line in head(ui.visuals(), path, model).into_iter().rev() {
        ui.label(line);
    }
}

/// The rows of the findings, in all of `ui`.
fn list(ui: &mut Ui, model: &mut Model, view: &mut View) {
    let font = TextStyle::Body.resolve(ui.style());
    let line_h = ui.text_style_height(&TextStyle::Body);
    let row_h = row_height(ui);
    let rows = model.findings().len();
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = ScrollArea::vertical().id_salt("sim-list").auto_shrink([false, false]);
    if let Some(finding) = view.to_finding.take() {
        area = scrolled(area, ui, finding, rows, row_h);
    }
    area.show_rows(ui, row_h, rows, |ui, range| {
        let visuals = ui.visuals().clone();
        view.findings = range.clone();
        for i in range {
            let Some(f) = model.findings().get(i) else { break };
            let selected = model.selected() == Some(i);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
            let response = ui.interact(rect, Id::unique(("sim-finding", i)), Sense::click());
            let (head, message) = (title(f), cut(&f.message, IN_ROW));
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, format!("{head} {message}")));
            let painter = ui.painter_at(rect);
            if selected {
                painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
            }
            // One row each, ending in an ellipsis where the list is too narrow.
            let paint = |y: f32, text: &str, colour| {
                let format = TextFormat::simple(font.clone(), on_row(&visuals, selected, colour));
                let mut job = LayoutJob::single_section(text.to_owned(), format);
                job.wrap = TextWrapping::truncate_at_width(rect.width());
                let galley = painter.layout_job(job);
                painter.galley(pos2(rect.left(), rect.top() + y), galley, visuals.text_color());
            };
            paint(0.0, &head, ink(&visuals, f.kind));
            paint(line_h, &message, visuals.text_color());
            if response.clicked() {
                view.to_line = model.select_finding(i);
                ui.ctx().request_repaint();
            }
        }
    });
}
