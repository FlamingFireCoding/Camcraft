//! The one spindle speed of the operation page (#225, #5172): the operation's own number,
//! with an rpm / surface speed switch in its menu. `spindle_doors` has the ways that a number
//! goes in and out. Provenance: our own page law.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

#[path = "spindle_row_kept.rs"]
mod kept;
#[path = "spindle_doors.rs"]
mod doors;
#[path = "tool_card.rs"]
mod card;

const SPINDLE: &str = "Spindle speed";

fn open_tool(h: &mut Harness<'static, ShellUi>) {
    let st = &h.state().state;
    if !st.op_groups.is_open(st.op_ui.params.kind(), super::super::op_tabs::SEC_FEEDS) {
        h.get_by_label("Tool group").click();
        h.run_steps(3);
    }
}

fn live_op(h: &Harness<'static, ShellUi>, name: &str) -> camcraft_app::schema::Operation {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("live op")
}

fn live_tool(h: &Harness<'static, ShellUi>, tool: &str) -> camcraft_app::tools::Tool {
    let w = &h.state().state.world;
    model::find_by_name(w, tool).and_then(|e| model::tool_of(w, &e)).expect("tool")
}

/// Type `text` in the speed field, with Enter.
fn type_speed(h: &mut Harness<'static, ShellUi>, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, SPINDLE).scroll_to_me();
    h.run_steps(2);
    let f = h.get_by_role_and_label(Role::SpinButton, SPINDLE);
    f.focus();
    f.type_text(text);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// Apply of the operation page (flow slice 19: the speed is an edit of it).
fn apply(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
}

/// Take `item` of the menu of the speed field (a right click).
fn field_menu(h: &mut Harness<'static, ShellUi>, item: &str) {
    h.get_by_role_and_label(Role::SpinButton, SPINDLE).scroll_to_me();
    h.run_steps(3);
    let p = h.get_by_role_and_label(Role::SpinButton, SPINDLE).rect().left_center() + Vec2::new(20.0, 0.0);
    super::button_at(h, egui::PointerButton::Secondary, p, true);
    super::button_at(h, egui::PointerButton::Secondary, p, false);
    h.run_steps(2);
    h.get_by_label(item).click();
    h.run_steps(3);
}

/// One row for one concept: the unit switch is in the menu of the field.
#[test]
fn the_page_offers_one_spindle_speed_and_its_unit_switch() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    assert_eq!(h.query_all_by_role_and_label(Role::SpinButton, SPINDLE).count(), 1);
    assert!(h.query_by_label("Operation spindle speed").is_none());
    assert!(!h.state().state.spindle_as_vc);
    field_menu(&mut h, super::super::spindle_row::SHOW_VC);
    assert!(h.state().state.spindle_as_vc, "the menu shows surface speed");
    let v = h.get_by_role_and_label(Role::SpinButton, SPINDLE).value().unwrap_or_default();
    assert!(v.ends_with("m/min"), "{v}");
    field_menu(&mut h, super::super::spindle_row::SHOW_RPM);
    assert!(!h.state().state.spindle_as_vc);
}

/// A typed speed is the operation's own; the tool keeps its speed for its other operations.
/// "Back to automatic" gives the speed of the tool back.
#[test]
fn a_typed_speed_is_the_operations_own_and_back_to_automatic_clears_it() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    let name = h.state().state.op_ui.name.clone();
    let before = live_op(&h, &name);
    assert_eq!(before.spindle_rpm, None, "the tool's speed by default");
    let tool = live_tool(&h, &before.tool);
    type_speed(&mut h, "4800");
    apply(&mut h);
    let after = live_op(&h, &name);
    assert_eq!(after.spindle_rpm, Some(4800.0));
    assert_eq!(live_tool(&h, &after.tool), tool, "the tool stays as it was");
    field_menu(&mut h, super::super::spindle_row::BACK);
    apply(&mut h);
    assert_eq!(live_op(&h, &name).spindle_rpm, None, "the tool's speed again");
}

#[test]
fn a_speed_left_untouched_sends_no_command() {
    for own in [None, Some(4800.0)] {
        for as_vc in [false, true] {
            let mut h = shell_harness();
            h.run();
            let name = h.state().state.op_ui.name.clone();
            if let Some(r) = own {
                let s = &mut h.state_mut().state;
                let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &name, Some(r)).expect("seed");
                s.history.execute(&s.world, cmd);
            }
            h.state_mut().state.spindle_as_vc = as_vc;
            // The feeds went with the speed: the page gets its band before the click.
            h.run_steps(3);
            open_tool(&mut h);
            for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
                let before = h.state().state.history.done_len();
                h.get_by_role_and_label(Role::SpinButton, SPINDLE).scroll_to_me();
                h.run_steps(2);
                h.get_by_role_and_label(Role::SpinButton, SPINDLE).focus();
                h.run();
                match key {
                    Some(k) => h.key_press(k),
                    None => h.get_by_label("Tool group").focus(),
                }
                h.run_steps(3);
                assert_eq!(h.state().state.history.done_len(), before, "no command for {own:?} vc={as_vc} key={key:?}");
                assert!(!h.state().state.has_page_edits(), "{own:?} vc={as_vc} key={key:?}");
                assert_eq!(live_op(&h, &name).spindle_rpm.map(f64::to_bits), own.map(f64::to_bits));
            }
        }
    }
}

/// A text that is no number, and a zero, make no speed of the operation.
#[test]
fn a_refused_text_is_no_speed_of_the_operation() {
    for (text, words) in [("abc", "Enter a finite number"), ("0", "above zero")] {
        let mut h = shell_harness();
        h.run();
        open_tool(&mut h);
        type_speed(&mut h, text);
        assert_eq!(h.state().state.op_ui.spindle_rpm, None, "{text}");
        assert!(h.query_by_label_contains(words).is_some() || h.state().state.status.contains(words), "{text}: {}", *h.state().state.status);
    }
}

#[test]
fn a_typed_speed_over_the_machine_maximum_is_held_and_said() {
    let mut h = shell_harness();
    h.run();
    let name = h.state().state.op_ui.name.clone();
    let machine = camcraft_app::machine::Machine { model: "ClampMill".into(), vendor: "Test".into(), spindle_min: Some(500.0), spindle_max: Some(6000.0), ..Default::default() };
    {
        let s = &mut h.state_mut().state;
        let cmd = camcraft_app::commands::LoadMachine::new(&s.world, "clamp.mch".into(), Some(machine)).expect("machine");
        s.history.execute(&s.world, cmd);
        // The tool has S9500: the feed that nobody typed goes down to the S6000 of the machine.
        assert_eq!(s.history.followed().len(), 1, "{:?}", s.history.followed());
        s.doc_version += 1;
    }
    // The path is out of date now, so the page draws anew before the click.
    h.run_steps(3);
    open_tool(&mut h);
    let done = h.state().state.history.done_len();
    type_speed(&mut h, "9000");
    let held = "held to the machine's maximum 6000";
    assert!(h.state().state.status.contains(held), "said at the edit: {}", h.state().state.status);
    apply(&mut h);
    assert_eq!(h.state().state.history.done_len(), done + 1, "one command for the edit");
    // The feed and the plunge feed go with the speed.
    let status = h.state().state.status.to_string();
    assert!(status.contains("3 edits applied") && status.contains(held), "the note stays with the apply: {status}");
    assert_eq!(live_op(&h, &name).spindle_rpm, Some(6000.0));
    // Another one that is held to the same 6000 is no step to undo, and it is said too.
    type_speed(&mut h, "9500");
    assert_eq!(h.state().state.history.done_len(), done + 1);
    assert!(h.state().state.status.contains(held) && !h.state().state.has_page_edits(), "{}", h.state().state.status);
}

/// The surface speed beside the field and the feed per tooth read the speed that the
/// operation runs, not that of its tool; without a number of flutes the latter is off.
#[test]
fn the_surface_speed_and_the_chip_load_read_the_speed_of_the_operation() {
    let mut h = shell_harness();
    h.run();
    open_tool(&mut h);
    let used = h.state().state.op_ui.tool.clone();
    let tool = live_tool(&h, &used);
    let vc = |rpm: f64| format!("Vc {:.0}", rpm * std::f64::consts::PI * tool.diameter / 1000.0);
    assert!(h.query_by_label(&vc(tool.rpm)).is_some(), "{}", vc(tool.rpm));
    type_speed(&mut h, "2345");
    assert!(h.query_by_label(&vc(2345.0)).is_some() && h.query_by_label(&vc(tool.rpm)).is_none(), "{}", vc(2345.0));
    assert!(h.query_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").is_some());
    assert!(h.query_by_role_and_label(Role::SpinButton, "Plunge fz").is_some());
    let s = &mut h.state_mut().state;
    let bare = camcraft_app::commands::ChangeTool::new(&s.world, &used, camcraft_app::tools::Tool { flutes: None, ..tool.clone() }).expect("change tool");
    s.history.execute(&s.world, bare);
    h.run();
    assert!(h.get_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").accesskit_node().is_disabled());
}
