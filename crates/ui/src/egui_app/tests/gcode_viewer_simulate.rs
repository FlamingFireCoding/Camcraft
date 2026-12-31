//! #2589: the "Simulate" button of the G-code viewer. The start is a stand-in
//! that keeps the command line: no process starts here.
//! Gate map: covers ui::egui_app::sim_door, ui::egui_app::gcode_view,
//! ui::post_job::land, ui::state_per_op.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use camcraft_app::sim_launch::{Launch, BINARY};
use egui::accesskit::Role;

use super::super::post_refusal::make_the_seed_postable;
use super::*;
use crate::egui_app::issues_card::rows;
use crate::egui_app::sim_door::{NAME, STALE};
use crate::unsaved::UnsavedChoice;

type Shell = Harness<'static, ShellUi>;

thread_local! {
    static STARTED: RefCell<Vec<(PathBuf, Launch)>> = const { RefCell::new(Vec::new()) };
}

fn keep(exe: &Path, launch: Launch, _: &egui::Context) -> Result<(), String> {
    STARTED.with_borrow_mut(|s| s.push((exe.to_path_buf(), launch)));
    Ok(())
}

fn refuse(_: &Path, _: Launch, _: &egui::Context) -> Result<(), String> {
    Err("could not start it: permission denied".into())
}

fn starts() -> usize {
    STARTED.with_borrow(Vec::len)
}

/// A folder of its own, removed on drop.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-sim-door-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        Folder(dir)
    }
    fn simulator(&self) -> PathBuf {
        self.0.join(format!("{BINARY}{}", std::env::consts::EXE_SUFFIX))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn post(h: &mut Shell, folder: &Folder) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(folder.0.join("part.nc")));
    h.run_steps(4);
    let st = &h.state().state;
    assert!(st.status.starts_with("posted"), "{}", st.status);
}

/// The seed, posted, with a simulator installed in `folder`.
fn posted(folder: &Folder) -> Shell {
    std::fs::write(folder.simulator(), "").expect("simulator");
    let mut h = shell_harness();
    make_the_seed_postable(&mut h);
    h.state_mut().state.sim_door.folder = Some(folder.0.clone());
    h.state_mut().state.sim_door.start = keep;
    post(&mut h, folder);
    h
}

fn press(h: &mut Shell) {
    h.get_by_role_and_label(Role::Button, NAME).click();
    h.run_steps(4);
}

fn refusal(h: &Shell) -> Option<String> {
    rows::collect(&h.state().state).into_iter().map(|r| r.cause).find(|c| c.starts_with("Simulate: "))
}

/// What the document is, for "nothing of it changed".
fn document(h: &Shell) -> (String, usize, u64, bool) {
    let st = &h.state().state;
    (camcraft_app::project::save_text(&st.world).expect("text"), st.history.done_len(), st.doc_version, st.history.is_dirty())
}

#[test]
fn a_press_starts_the_window_binary_on_the_shown_program_and_changes_no_document() {
    let folder = Folder::new("press");
    let mut h = posted(&folder);
    let before = document(&h);
    assert!(!h.get_by_role_and_label(Role::Button, NAME).accesskit_node().is_disabled());
    assert_eq!(starts(), 0, "nothing starts before the press");
    press(&mut h);
    let (exe, launch) = STARTED.with_borrow_mut(Vec::pop).expect("it started");
    assert_eq!((exe, starts()), (folder.simulator(), 0), "once");
    let program = launch.folder.path().join("nc").join("part.nc");
    let at = |p: &Path| p.to_str().expect("text").to_owned();
    assert_eq!(launch.args[0], "--job");
    assert_eq!(launch.args.last(), Some(&at(&program)));
    let st = &h.state().state;
    let shown = &st.post_view.as_ref().expect("viewer").program;
    assert_eq!(&std::fs::read_to_string(&program).expect("nc"), shown);
    assert_eq!(std::fs::read_to_string(folder.0.join("part.nc")).expect("posted"), *shown);
    assert!(launch.folder.path().join("job/setup.json").is_file(), "the sim job is there");
    assert_eq!(st.status, "opened the program in camcraft-sim");
    assert_eq!(document(&h), before);
}

#[test]
fn without_the_simulator_the_button_is_greyed_and_the_path_is_named() {
    let folder = Folder::new("missing");
    let mut h = posted(&folder);
    std::fs::remove_file(folder.simulator()).expect("gone");
    h.run_steps(2);
    let why = format!("camcraft-sim-window is not installed next to CamCraft ({})", folder.simulator().display());
    let node = h.get_by_role_and_label(Role::Button, NAME);
    assert!(node.accesskit_node().is_disabled(), "greyed");
    assert_eq!(node.accesskit_node().description().as_deref(), Some(why.as_str()));
    node.hover();
    h.run_steps(40);
    assert!(h.query_all_by_label(&why).next().is_some(), "the tooltip names the path");
    assert_ne!(h.state().state.status, why, "a hover writes no status");
    press(&mut h);
    assert_eq!(h.state().state.status, why, "a press says it on the status line");
    assert_eq!(starts(), 0);
    // Installed while CamCraft runs: it works without a restart.
    std::fs::write(folder.simulator(), "").expect("simulator");
    h.run_steps(2);
    press(&mut h);
    assert_eq!(starts(), 1);
    STARTED.with_borrow_mut(Vec::clear);
}

#[test]
fn a_program_older_than_the_document_or_under_a_refused_post_never_starts() {
    let folder = Folder::new("stale");
    let mut h = posted(&folder);
    super::super::pane_fold::make_stale(&mut h);
    press(&mut h);
    assert_eq!(refusal(&h), Some(format!("Simulate: {STALE}.")));
    assert_eq!(h.state().state.status, "simulation not started - see Issues");
    // The gate refuses the edited document; the viewer keeps the old program.
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(folder.0.join("part.nc")));
    h.run_steps(4);
    let why = h.state().state.post_refusal.as_ref().expect("refused").reason.to_string();
    press(&mut h);
    let said = refusal(&h).expect("a row");
    assert!(said.starts_with(&format!("Simulate: the last post was refused: {}", why.trim_end_matches('.'))), "{said}");
    assert_eq!(starts(), 0);
}

#[test]
fn a_job_that_cannot_be_exported_and_a_failed_start_are_named() {
    let folder = Folder::new("named");
    let mut h = posted(&folder);
    // The setup of the program is gone from the record: the export refuses it.
    let origin = camcraft_app::sim_launch::Origin { setups: vec!["Gone".into()], post: camcraft_app::schema::PostRef::Builtin };
    h.state_mut().state.bind_simulator(origin);
    press(&mut h);
    assert_eq!(refusal(&h).as_deref(), Some("Simulate: no setup named 'Gone'."));
    assert_eq!(starts(), 0);
    post(&mut h, &folder);
    h.state_mut().state.sim_door.start = refuse;
    press(&mut h);
    assert_eq!(refusal(&h).as_deref(), Some("Simulate: could not start it: permission denied."));
    // A launch that works takes the row away.
    h.state_mut().state.sim_door.start = keep;
    press(&mut h);
    assert_eq!((refusal(&h), starts()), (None, 1));
    STARTED.with_borrow_mut(Vec::clear);
}

#[test]
fn each_post_route_binds_the_program_it_shows() {
    let folder = Folder::new("per-op");
    let mut h = posted(&folder);
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFolder(folder.0.clone()));
    h.run_steps(4);
    assert!(h.state().state.status.starts_with("posted 1 file(s)"), "{}", h.state().state.status);
    press(&mut h);
    let (_, launch) = STARTED.with_borrow_mut(Vec::pop).expect("the per-operation file starts");
    let name = h.state().state.post_view.as_ref().and_then(|v| v.path.file_name()?.to_str().map(str::to_owned)).expect("name");
    assert_ne!(name, "part.nc");
    assert!(launch.args[4].ends_with(&name), "{:?}", launch.args);
}

#[test]
fn the_browser_build_and_a_document_without_a_program_have_no_button() {
    let folder = Folder::new("none");
    let mut h = posted(&folder);
    h.state_mut().state.browser_build = true;
    h.run_steps(2);
    assert!(h.query_by_label("trace").is_some(), "the viewer is open");
    assert!(h.query_by_role_and_label(Role::Button, NAME).is_none(), "a page starts no program");
    h.state_mut().state.sim_door.ask();
    h.run_steps(2);
    assert_eq!(starts(), 0);
    h.state_mut().state.browser_build = false;
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.state_mut().state.pending.push_back(CommandKind::ResolveUnsaved(UnsavedChoice::DontSave));
    h.run_steps(4);
    h.state_mut().state.sim_door.ask();
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::Button, NAME).is_none());
    assert_eq!(starts(), 0);
}
