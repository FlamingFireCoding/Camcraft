//! #9295: the Drill page's "Chip-break retract" group: drawn for the Peck cycle and for Auto (or
//! while a retract is stated), off by default, its header switch writes the hop that the path
//! has always shown into the page draft, and turning the switch off writes none back. The value
//! then edits through the operation command, which refuses by name what makes no chain.
use super::*;
use camcraft_app::drilling::CycleChoice;

const TITLE: &str = super::super::holes_page::chip_break::TITLE;
const ROW: &str = super::super::holes_page::chip_break::ROW;

fn page() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &["DR-0400"]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "Drill").unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Drill".into(),
        tool: "DR-0400".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation("Drill".into()));
    st.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    h
}

fn set_cycle(h: &mut Harness<'static, ShellUi>, c: CycleChoice) {
    if let OpParams::Drill { cycle, .. } = &mut h.state_mut().state.op_ui.params {
        *cycle = c;
    }
    h.run_steps(3);
}

/// With `CAMCRAFT_9295_EVIDENCE_DIR` set, the page is also rendered to `<dir>/<name>.png`.
fn shot(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_9295_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("evidence dir");
        h.render().expect("render").save(dir.join(format!("{name}.png"))).expect("save image");
    }
}

fn retract(h: &Harness<'static, ShellUi>) -> Option<f64> {
    match &h.state().state.op_ui.params {
        OpParams::Drill { chip_break, .. } => chip_break.retract,
        _ => panic!("a Drill page"),
    }
}

#[test]
fn the_group_shows_for_peck_and_auto_only_and_states_nothing_by_default() {
    let _g = snapshot_guard();
    let mut h = page();
    assert!(h.query_by_label(TITLE).is_some(), "Auto: the group; {:?}", structural::painted(&h));
    assert_eq!(retract(&h), None, "none stated by default");
    assert!(h.query_by_label(ROW).is_none(), "no field while none is stated");
    for c in [CycleChoice::Drill, CycleChoice::Deep, CycleChoice::Tap] {
        set_cycle(&mut h, c);
        assert!(h.query_by_label(TITLE).is_none(), "{c:?}: no group");
    }
    set_cycle(&mut h, CycleChoice::Peck);
    assert!(h.query_by_label(TITLE).is_some(), "Peck: the group; {:?}", structural::painted(&h));
    shot(&mut h, "peck-none-stated");
}

#[test]
fn the_header_switch_states_the_shown_hop_and_off_states_none() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Peck);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).click();
    h.run_steps(3);
    assert_eq!(retract(&h), Some(camcraft_app::cl::CHIP_BREAK_DEFAULT_RETRACT), "on: the hop that the path has always shown");
    assert!(h.query_by_label(ROW).is_some(), "the field; {:?}", structural::painted(&h));
    shot(&mut h, "peck-retract-stated");
    // The group stays drawn while a retract is stated, even if the cycle is moved off Peck.
    set_cycle(&mut h, CycleChoice::Drill);
    assert!(h.query_by_label(TITLE).is_some(), "stated: it can still be cleared");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).click();
    h.run_steps(3);
    assert_eq!(retract(&h), None, "off: none is kept");
}

/// The body of a switched group is not drawn while its switch is off, so what "off" means is
/// said by the switch itself: its tip (pre-review of #9508).
#[test]
fn the_switch_says_what_off_and_on_mean() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Peck);
    let tip = super::super::holes_page::chip_break::SWITCH_TIP;
    assert!(tip.starts_with("off: the control's own chip-break cycle") && tip.contains("on: the hole is posted as plain moves"), "{tip}");
    assert!(h.query_by_label(tip).is_none(), "no tip before the pointer is on the switch");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).hover();
    h.run_steps(90);
    assert!(h.query_by_label(tip).is_some(), "the switch's tip; {:?}", structural::painted(&h));
}

/// Auto can drill a hole in one plunge right before a pecked one on its axis; with a stated
/// retract that hole makes no dwell and the generator refuses the operation. The page says so in
/// a visible line while a dwell is stated, and in the hover text of the row while none is.
#[test]
fn a_dwell_beside_a_stated_retract_says_what_the_generator_refuses() {
    let _g = snapshot_guard();
    let text = super::super::holes_page::chip_break::AXIS_HINT;
    assert!(text.contains("on the same axis") && text.contains("no dwell") && text.contains("set its dwell to 0") && text.contains("an operation of its own"), "{text}");
    let mut h = page();
    let state = |h: &mut Harness<'static, ShellUi>, cycle: CycleChoice, seconds: f64, stated: Option<f64>| {
        if let OpParams::Drill { dwell, chip_break, .. } = &mut h.state_mut().state.op_ui.params {
            (*dwell, chip_break.retract) = (seconds, stated);
        }
        set_cycle(h, cycle);
        h.query_by_label_contains(text).is_some()
    };
    assert!(!state(&mut h, CycleChoice::Auto, 0.5, None), "no retract: nothing is lost");
    assert!(!state(&mut h, CycleChoice::Peck, 0.5, Some(0.2)), "Peck: every hole is pecked");
    assert!(!state(&mut h, CycleChoice::Auto, 0.0, Some(0.2)), "no dwell: no line on the page");
    h.get_by_role_and_label(egui::accesskit::Role::Label, ROW).hover();
    h.run_steps(90);
    assert!(h.query_by_label_contains(text).is_some(), "no dwell: the row's hover text; {:?}", structural::painted(&h));
    h.remove_cursor();
    h.run_steps(30);
    assert!(state(&mut h, CycleChoice::Auto, 0.5, Some(0.2)), "a dwell: the line stands on the page; {:?}", structural::painted(&h));
    shot(&mut h, "auto-retract-stated-dwell");
}

/// An inch document: the stated hop is shown in inches (the 1 mm seed is 0.0394 in).
#[test]
fn an_inch_document_shows_the_retract_in_inches() {
    let _g = snapshot_guard();
    let mut h = page();
    h.state_mut().state.run(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    set_cycle(&mut h, CycleChoice::Peck);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &format!("Use {TITLE}")).click();
    h.run_steps(3);
    assert_eq!(retract(&h), Some(camcraft_app::cl::CHIP_BREAK_DEFAULT_RETRACT), "the stored value stays millimetres");
    let field = h.get_by_label(ROW);
    assert_eq!(field.value().as_deref(), Some("0.0394 in"), "the field reads in the document's unit");
    shot(&mut h, "peck-retract-stated-inch");
}
