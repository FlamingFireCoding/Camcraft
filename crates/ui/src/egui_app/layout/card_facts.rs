//! What a card says beside its fields: a dim fact inside a number field ("Vc 185"), a
//! result line under one ("= T2 · flat end mill"), the dot of a typed value, and a value
//! that is read only, with a link to where it is edited. Kit gap: the kit has no component
//! for the first three, so they are painted with its tokens.
//! Provenance: our own layout rules over the SolidCraft kit's rows and tokens; no vendor
//! material.

use egui::{Align, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder};

use super::{CTRL_W, consequence_indent, prop_row};

/// `text`, dim, at the right end inside the number field `field`, with `help` on hover.
/// Where the text `own` of the field needs the room, and while the field has the keys, it is
/// in the hover of the row.
pub fn beside(ui: &mut Ui, field: &egui::Response, own: &str, text: &str, help: &str) {
    let t = solidcraft_theme::Tokens::get();
    let at = field.rect;
    let wide = |words: &str, size: f32| ui.painter().layout_no_wrap(words.to_owned(), egui::FontId::proportional(size), t.form_dim).size().x;
    if field.has_focus() || wide(own, t.font_label) + wide(text, t.font_small) + 16.0 > at.width() {
        super::hint(ui, text);
        return;
    }
    let room = Rect::from_min_max(egui::pos2(at.left() + 12.0, at.top()), egui::pos2(at.right() - 6.0, at.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::right_to_left(Align::Center)));
    // Hover only: a click there is one in the field.
    child.add(Label::new(RichText::new(text).size(t.font_small).color(t.form_dim)).selectable(false).sense(Sense::hover())).on_hover_text(help);
}

/// The result line "= text" under the row above, in the field column. It wraps.
pub fn result(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(consequence_indent(ui));
        let t = solidcraft_theme::Tokens::get();
        ui.add(Label::new(RichText::new(format!("= {text}")).size(t.font_small).color(t.form_dim)).wrap());
    });
}

/// The dot of a typed value in the left edge of `field`; `words` say what it means.
pub fn typed_dot(ui: &Ui, field: Rect, words: &str) {
    let t = solidcraft_theme::Tokens::get();
    let r = t.space_2;
    let at = egui::pos2(field.left() + r + 1.0, field.center().y);
    ui.painter().circle_filled(at, r, t.pref_note);
    let hit = Rect::from_center_size(at, egui::vec2(2.0 * r + 4.0, field.height()));
    ui.interact(hit, ui.scope_id().with(("typed-dot", words)), Sense::hover()).on_hover_text(words);
}

/// A read-only value with the link `link` at the right of its row. Was it clicked?
pub fn value_link(ui: &mut Ui, label: &str, value: &str, link: &str) -> bool {
    prop_row(ui, label, |ui| {
        // The link takes its place first: a long value wraps in what is left.
        let width = ui.available_width().max(CTRL_W);
        ui.allocate_ui_with_layout(egui::vec2(width, ui.spacing().interact_size.y), Layout::right_to_left(Align::Center), |ui| {
            let clicked = ui.link(format!("{link} \u{203a}")).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(value).wrap()));
            clicked
        })
        .inner
    })
}
