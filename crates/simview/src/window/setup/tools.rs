//! The tab of the tools: a row for each T number at the left, and the sizes of
//! the row that is selected at the right.
//! Provenance: our own layout over egui's grid and widgets.

use egui::{Button, ComboBox, Label, ScrollArea, Ui};

use super::draft::{Draft, End, Tool};
use super::fields::{field, ring};
use crate::check::tmap::HoleTool;
use crate::window::weak;

/// The width of the list of the tools.
const LIST: f32 = 170.0;
/// The width of each choice of the form.
const COMBO: f32 = 110.0;
const KINDS: [HoleTool; 5] = [HoleTool::Tap, HoleTool::Reamer, HoleTool::Bore, HoleTool::Counterbore, HoleTool::ThreadMill];

/// The row of a tool in the list: its number and what it is so far.
fn summary(tool: &Tool) -> String {
    let n = if tool.number.trim().is_empty() { "?" } else { tool.number.trim() };
    let diameter = tool.diameter.trim();
    if diameter.is_empty() {
        return format!("T{n}  not stated");
    }
    let end = match tool.end {
        _ if tool.probe => " probe",
        End::NotStated => "",
        End::Flat => " flat",
        End::Ball => " ball",
        End::Bull => " bull",
        End::Drill => " drill",
    };
    format!("T{n}  {diameter} mm{end}")
}

fn choice(c: Option<bool>) -> &'static str {
    match c {
        Some(true) => "yes",
        Some(false) => "no",
        None => "not stated",
    }
}

fn form(ui: &mut Ui, tool: &mut Tool) {
    let n = tool.number.trim().to_owned();
    let name = |what: &str| format!("T{n} {what}");
    egui::Grid::new("sim-setup-tool").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("T number");
        if tool.added {
            field(ui, "T number", &mut tool.number, true);
        } else {
            ui.strong(format!("T{n}"));
        }
        ui.end_row();
        ui.label("Diameter");
        field(ui, &name("diameter"), &mut tool.diameter, true);
        ui.end_row();
        ui.label("End");
        ui.horizontal(|ui| {
            let shown = ComboBox::from_id_salt("sim-end").width(COMBO).selected_text(tool.end.name()).show_ui(ui, |ui| {
                for end in End::ALL {
                    ui.selectable_value(&mut tool.end, end, end.name());
                }
            });
            ring(ui, &shown.response);
            if matches!(tool.end, End::Bull | End::Drill) {
                let what = if tool.end == End::Bull { "corner radius" } else { "point angle (degrees)" };
                ui.label(what);
                let what = if tool.end == End::Bull { "corner radius" } else { "point angle" };
                field(ui, &name(what), &mut tool.end_value, true);
            }
        });
        ui.end_row();
        ui.label("Flute length");
        field(ui, &name("flute length"), &mut tool.flute, true);
        ui.end_row();
        for (what, band) in [("Shank", &mut tool.shank), ("Holder", &mut tool.holder)] {
            ui.label(what);
            ui.horizontal(|ui| {
                let [d, l] = band;
                ui.label("diameter");
                field(ui, &name(&format!("{} diameter", what.to_lowercase())), d, true);
                ui.label("length");
                field(ui, &name(&format!("{} length", what.to_lowercase())), l, true);
            });
            ui.end_row();
        }
        ui.label("Follows a hole");
        let kind = tool.hole.map_or("no", HoleTool::word);
        let shown = ComboBox::from_id_salt("sim-hole").width(COMBO).selected_text(kind).show_ui(ui, |ui| {
            ui.selectable_value(&mut tool.hole, None, "no");
            for kind in KINDS {
                ui.selectable_value(&mut tool.hole, Some(kind), kind.word());
            }
        });
        ring(ui, &shown.response);
        ui.end_row();
        ui.label("Centre cutting");
        if tool.hole.is_some() && tool.center.is_none() {
            ui.label("no: a tool that follows a hole has no edge there");
        } else if tool.end.cuts_at_centre() && tool.center.is_none() {
            ui.label(format!("yes: a {} end has an edge there", tool.end.name()));
        } else {
            let shown = ComboBox::from_id_salt("sim-centre").width(COMBO).selected_text(choice(tool.center)).show_ui(ui, |ui| {
                for value in [None, Some(true), Some(false)] {
                    ui.selectable_value(&mut tool.center, value, choice(value));
                }
            });
            ring(ui, &shown.response);
        }
        ui.end_row();
        ui.label("Probe");
        let probe = ui.checkbox(&mut tool.probe, "a touch probe: it cuts nothing");
        ring(ui, &probe);
        ui.end_row();
    });
}

pub(super) fn show(ui: &mut Ui, draft: &mut Draft, job_tools: &[(u32, String)]) {
    if draft.job {
        for (n, what) in job_tools {
            ui.label(format!("T{n}  {what}"));
        }
        ui.add_enabled(false, Button::new("Add tool"));
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST);
            let height = (ui.available_height() - 30.0).max(60.0);
            ScrollArea::vertical().id_salt("sim-setup-tools").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
                for (i, tool) in draft.tools.iter().enumerate() {
                    let row = ui.add(Button::selectable(draft.selected == i, summary(tool)).min_size(egui::vec2(LIST - 8.0, 0.0)));
                    ring(ui, &row);
                    if row.clicked() {
                        draft.selected = i;
                    }
                }
            });
            let add = ui.button("Add tool");
            ring(ui, &add);
            if add.clicked() {
                let most = draft.tools.iter().filter_map(|t| t.number.trim().parse::<u32>().ok()).max().unwrap_or(0);
                draft.tools.push(Tool { number: most.saturating_add(1).to_string(), added: true, ..Tool::default() });
                draft.selected = draft.tools.len() - 1;
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            let selected = draft.selected.min(draft.tools.len().saturating_sub(1));
            let Some(tool) = draft.tools.get_mut(selected) else {
                ui.label("No tool is stated. Add one.");
                return;
            };
            if tool.offered {
                let note = "The program names this tool, and no size of it is stated.";
                ui.add(Label::new(egui::RichText::new(note).color(weak(ui.visuals()))).wrap());
            }
            ui.push_id(selected, |ui| form(ui, tool));
            ui.add_space(8.0);
            let remove = ui.button(format!("Remove T{}", tool.number.trim()));
            ring(ui, &remove);
            if remove.clicked() {
                draft.tools.remove(selected);
                draft.selected = selected.saturating_sub(1);
            }
        });
    });
}
