//! Provenance: our own numeric commit policy over egui's documented DragValue API.

use std::cell::Cell;
use std::ops::RangeInclusive;

use egui::{DragValue, Id, Response, Ui, Vec2};

/// The text a focused number field showed and the exact value behind it.
/// egui's DragValue parses its text back on focus loss; the shown text is
/// rounded (12.345678901 shows "12.3457"), so a field left without typing
/// would write the rounded value. Text still equal to `text` keeps `value`.
#[derive(Clone)]
struct Shown {
    text: String,
    value: f64,
    /// What typed text last parsed to: a value equal to it is no new source.
    typed: Option<f64>,
    /// The last pass with focus: egui can parse up to two passes later.
    focused: u64,
}

/// A focused numeric buffer can contain a change that is not in the draft yet.
pub(in crate::egui_app) fn editing(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Id>(Id::unique("active_numeric_edit")))
        .is_some_and(|id| ui.memory(|m| m.has_focus(id)))
}

/// A rejected text edit still needs a correction before the form can submit.
pub(super) fn refused(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id.with("numeric_refusal"))).unwrap_or(false)
}

/// Keep text in egui's edit buffer until Enter or focus loss. Invalid text
/// never enters the draft; the operation's existing Apply command owns storage.
/// The field shows egui's own number text.
pub(in crate::egui_app) fn add(ui: &mut Ui, value: DragValue<'_>, size: Option<Vec2>) -> Response {
    let formatter = ui.style().number_formatter.clone();
    add_formatted(ui, value, move |n, decimals| formatter.format(n, decimals), size)
}

/// [`add`] with the field's own number text. `format` replaces a formatter
/// set on `value`: the field must know the text it shows.
pub(in crate::egui_app) fn add_formatted<'a>(
    ui: &mut Ui,
    value: DragValue<'a>,
    format: impl 'a + Fn(f64, RangeInclusive<usize>) -> String,
    size: Option<Vec2>,
) -> Response {
    // Commit on the outside press before later controls read the draft.
    // Earlier toolbar actions defer their draft read until action dispatch.
    let edit_key = ui.next_auto_id().with("numeric_edit");
    if let Some(id) = ui.data(|d| d.get_temp::<Id>(edit_key))
        && ui.memory(|m| m.has_focus(id))
        && let Some(previous) = ui.ctx().read_response(id)
        && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !previous.rect.contains(p)))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    // The DragValue's id of the last pass: its focus decides what was shown.
    let field = ui.data(|d| d.get_temp::<Id>(edit_key));
    let shown_key = edit_key.with("shown");
    let (show_ctx, parse_ctx) = (ui.ctx().clone(), ui.ctx().clone());
    let parsed = Cell::new(None);
    let value = value.update_while_editing(false)
        .custom_formatter(move |n, decimals| {
            let text = format(n, decimals);
            if field.is_some_and(|id| show_ctx.memory(|m| m.has_focus(id))) {
                let pass = show_ctx.cumulative_pass_nr();
                // Record on focus, and when the value changes other than by typing.
                let stale = show_ctx.data(|d| d.get_temp::<Shown>(shown_key)).is_none_or(|s| {
                    pass > s.focused + 1 || (s.value.to_bits() != n.to_bits() && s.typed.map(f64::to_bits) != Some(n.to_bits()))
                });
                if stale {
                    show_ctx.data_mut(|d| d.insert_temp(shown_key, Shown { text: text.clone(), value: n, typed: None, focused: pass }));
                }
            }
            text
        })
        .custom_parser(|text| {
            let shown = parse_ctx.data(|d| d.get_temp::<Shown>(shown_key));
            if let Some(s) = shown.as_ref().filter(|s| s.text.trim() == text.trim()) {
                parsed.set(Some(true));
                return Some(s.value);
            }
            // Match egui's whitespace and Unicode minus handling, and refuse
            // non-finite values before they can reach an operation draft.
            let text: String = text.chars().filter(|c| !c.is_whitespace())
                .map(|c| if c == '−' { '-' } else { c }).collect();
            let number = text.parse::<f64>().ok().filter(|n| n.is_finite());
            parsed.set(Some(number.is_some()));
            if let Some(s) = shown {
                parse_ctx.data_mut(|d| d.insert_temp(shown_key, Shown { typed: number, ..s }));
            }
            number
        });
    let response = match size {
        Some(size) => ui.add_sized(size, value),
        None => ui.add(value),
    };
    ui.data_mut(|d| d.insert_temp(edit_key, response.id));
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(Id::unique("active_numeric_edit"), response.id));
    }
    // Read the focus before the data lock: Response::has_focus locks the context too.
    let (pass, focus) = (ui.ctx().cumulative_pass_nr(), response.has_focus());
    ui.data_mut(|d| {
        let Some(s) = d.get_temp::<Shown>(shown_key) else { return };
        if focus {
            d.insert_temp(shown_key, Shown { focused: pass, ..s });
        } else if pass > s.focused + 2 {
            d.remove::<Shown>(shown_key);
        }
    });
    let key = response.id.with("numeric_refusal");
    if let Some(valid) = parsed.get() {
        ui.data_mut(|d| d.insert_temp(key, !valid));
    } else if response.changed() {
        // A drag or arrow edit also supplies a new number.
        ui.data_mut(|d| d.remove::<bool>(key));
    }
    if refused(ui, response.id) {
        ui.colored_label(ui.visuals().error_fg_color, "Enter a finite number; previous value kept.");
    }
    response
}
