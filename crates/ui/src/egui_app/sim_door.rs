//! The "Simulate" button (#2589): it opens the program that the G-code viewer
//! shows in `camcraft-sim-window`, a separate process. It stands in the
//! viewer's header. No command and no
//! project data: the launch only reads the document
//! (`camcraft_app::sim_launch`); the agent surface is `export_sim_job`.
//! Provenance: our own code over `std::process`, the worker pattern of
//! `browser_open`.

use std::path::{Path, PathBuf};

use camcraft_app::sim_launch::{self, Launch, Origin};
use egui::{Context, Id, Ui};

use super::browser_open;
use crate::post_job::Stamp;
use crate::state::State;

/// The button's text.
const LABEL: &str = "Simulate";
/// Its accessible name: the ribbon has a "Simulate" button too, which plays
/// the paths in the view.
pub(crate) const NAME: &str = "Simulate in camcraft-sim";
const TIP: &str = "Open this program in camcraft-sim, in a window of its own";
/// The area of its row in the Issues card.
const AREA: &str = "Simulate";
/// The state word of a launch that did not happen.
const NOT_STARTED: &str = "simulation not started";
/// The refusal of a program that is older than the document.
pub(crate) const STALE: &str = "the document changed after this program was posted; press Post again";

/// Starts the simulator at a path; the end of the process comes back through
/// the context ([`result_id`]).
type Start = fn(&Path, Launch, &Context) -> Result<(), String>;

/// The button's state: nothing of it is saved.
pub(crate) struct SimDoor {
    /// The folder of the simulator; `None`: the folder of this program.
    pub(crate) folder: Option<PathBuf>,
    pub(crate) start: Start,
    /// What the shown program was posted from, and the document of that post.
    posted: Option<(Stamp, PathBuf, Origin)>,
    /// The button was pressed: [`run`] answers it.
    asked: bool,
}

impl Default for SimDoor {
    fn default() -> Self {
        Self { folder: None, start: process::start, posted: None, asked: false }
    }
}

impl SimDoor {
    pub(crate) fn ask(&mut self) {
        self.asked = true;
    }

    fn locate(&self) -> Result<PathBuf, String> {
        if let Some(folder) = &self.folder {
            return sim_launch::locate(folder);
        }
        let exe = std::env::current_exe().map_err(|e| format!("the folder of CamCraft is not known: {e}"))?;
        sim_launch::locate(exe.parent().unwrap_or(Path::new("")))
    }
}

impl State {
    /// Remember what the program in the viewer was posted from.
    pub(crate) fn bind_simulator(&mut self, origin: Origin) {
        self.sim_door.posted = self.post_view.as_ref().map(|v| (self.post_stamp(), v.path.clone(), origin));
    }

    fn launch_of_shown_program(&self) -> Result<Launch, String> {
        // The gate refused the last post: the viewer still shows the program
        // before it.
        if let Some(refused) = &self.post_refusal {
            return Err(format!("the last post was refused: {}", refused.reason));
        }
        let view = self.post_view.as_ref().ok_or("no posted program is shown")?;
        let origin = match &self.sim_door.posted {
            Some((stamp, path, origin)) if *stamp == self.post_stamp() && *path == view.path => origin,
            _ => return Err(STALE.to_owned()),
        };
        let name = view.path.file_name().and_then(|n| n.to_str()).ok_or("the program has no file name")?;
        sim_launch::prepare(&self.world, &view.program, name, origin, &std::env::temp_dir())
    }
}

/// `None`: no button. `Some(None)`: it works. `Some(why)`: it is greyed.
pub(crate) fn offer(state: &State) -> Option<Option<String>> {
    let shown = !cfg!(target_arch = "wasm32") && !state.browser_build && state.post_view.is_some();
    shown.then(|| state.sim_door.locate().err())
}

/// Draw the button for an [`offer`]; `true` when it was pressed. A press on the greyed button
/// counts: its answer is the reason on the status line.
pub(crate) fn draw(ui: &mut Ui, missing: Option<&str>) -> bool {
    let r = super::fields::small_button_enabled(ui, missing.is_none(), LABEL);
    ui.ctx().accesskit_node_builder(r.id, |b| {
        b.set_label(NAME);
        b.set_description(missing.unwrap_or(TIP));
    });
    let Some(why) = missing else {
        return r.on_hover_text(TIP).clicked();
    };
    let pressed = ui.rect_contains_pointer(r.rect) && ui.input(|i| i.pointer.primary_clicked());
    r.on_disabled_hover_text(why);
    pressed
}

fn result_id() -> Id {
    Id::unique("simulate-process-result")
}

/// Answer a press, and tell how a simulator that failed ended. Runs each frame.
pub(crate) fn run(ctx: &Context, state: &mut State) {
    if let Some(Err(why)) = browser_open::take_result(ctx, result_id()) {
        state.fail(AREA, "the simulator failed", why);
    }
    if !std::mem::take(&mut state.sim_door.asked) || offer(state).is_none() {
        return;
    }
    let exe = match state.sim_door.locate() {
        Ok(exe) => exe,
        Err(why) => {
            *state.status = why;
            return;
        }
    };
    let started = state.launch_of_shown_program().and_then(|mut launch| {
        let no_machine = launch.no_machine.take();
        (state.sim_door.start)(&exe, launch, ctx).map(|()| no_machine)
    });
    match started {
        Ok(no_machine) => {
            state.clear_reason(AREA);
            let without = no_machine.map(|why| format!(" without the machine: {why}")).unwrap_or_default();
            *state.status = format!("opened the program in camcraft-sim{without}");
        }
        Err(why) => state.fail(AREA, NOT_STARTED, why),
    }
}

/// How a simulator that ended with `code` failed. 0, 2 and 3 are the verdicts
/// of its check, which its window showed.
fn failure(code: Option<i32>, stderr: &str) -> Option<String> {
    if matches!(code, Some(0 | 2 | 3)) {
        return None;
    }
    let end = code.map_or_else(|| "it was stopped".to_owned(), |c| format!("exit code {c}"));
    let said = stderr.lines().rev().find_map(|l| l.strip_prefix("camcraft-sim-window: "));
    Some(said.map_or_else(|| end.clone(), |said| format!("{said} ({end})")))
}

#[cfg(not(target_arch = "wasm32"))]
mod process {
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    use camcraft_app::sim_launch::Launch;
    use egui::Context;

    use super::{browser_open, failure, result_id};

    /// Start `exe` on `launch`. A thread waits for its end, because the
    /// simulator reads the files again after its check; the folder goes then.
    /// When CamCraft closes first, the simulator stays open and the folder too.
    pub(super) fn start(exe: &Path, launch: Launch, ctx: &Context) -> Result<(), String> {
        let shown = exe.display().to_string();
        let Launch { folder, args, log, .. } = launch;
        let mut command = Command::new(exe);
        command.args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log);
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: no console window beside the simulator's own.
            std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        }
        let (started, answer) = mpsc::channel();
        let ctx = ctx.clone();
        let wait = move || {
            let child = command.spawn();
            let sent = started.send(child.as_ref().map(|_| ()).map_err(ToString::to_string));
            let (Ok(mut child), Ok(())) = (child, sent) else { return };
            let failed = match child.wait() {
                Ok(status) => failure(status.code(), &folder.error_output()),
                Err(e) => Some(e.to_string()),
            };
            if let Some(why) = failed {
                browser_open::record_result(&ctx, result_id(), Err(why));
            }
            drop(folder);
        };
        std::thread::Builder::new().name("simulate".into()).spawn(wait).map_err(|e| format!("no worker could start: {e}"))?;
        match answer.recv() {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(format!("could not start {shown}: {e}")),
            Err(_) => Err(format!("could not start {shown}: its worker stopped")),
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod process {
    /// The browser build has no button and no processes.
    pub(super) fn start(_: &std::path::Path, _: camcraft_app::sim_launch::Launch, _: &egui::Context) -> Result<(), String> {
        Err("a browser cannot start camcraft-sim".to_owned())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "sim_door_tests.rs"]
mod tests;
