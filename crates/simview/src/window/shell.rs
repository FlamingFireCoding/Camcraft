//! The program window of `camcraft-sim` (#2587): the setup page and the
//! result page, and the check that leads from one to the other.
//! Provenance: our own layout over egui's panels.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Button, RichText, Ui};

use super::{Window, ink, setup};
use crate::EXIT_NOT_JUDGED;
use crate::check::report::Kind;
use crate::setup::{Files, ProjectRead, Setup};
use crate::viewer::{Job, load};

/// What a file dialog is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Program,
    Machine,
    Post,
    Project,
}

impl Pick {
    /// The title of the dialog, and the name and extensions of its files.
    /// No extension: each file.
    #[must_use]
    pub fn words(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Self::Program => ("Choose the G-code file", "G-code", &["nc", "ngc", "tap", "cnc", "gcode", "gc", "txt", "eia", "mpf"]),
            Self::Machine => ("Choose the machine file", "Machine", &["mch"]),
            Self::Post => ("Choose the post", "Post", &["cps"]),
            Self::Project => ("Choose the CamCraft project", "CamCraft project", &["cc", "camproj"]),
        }
    }
}

/// Asks the user for a file; `None` when cancelled. The program gives the
/// system's dialog, a test its own answer.
pub type Picker = Box<dyn FnMut(Pick) -> Option<PathBuf>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Setup,
    Result,
}

/// How often the window looks at the files of a checked setup.
const LOOK: Duration = Duration::from_millis(500);

/// A check that was started: its window, and the setup and the files it was
/// started with.
struct Checked {
    setup: Setup,
    files: Files,
    /// The last look at the files, and whether one was written again.
    look: (Instant, bool),
    /// How often it looked; tests read it.
    looks: u32,
    window: Window,
}

impl Checked {
    /// Look at the files when the last look is old, or `now`. A frame must
    /// not read them: programs are often on a network drive.
    fn look(&mut self, now: bool) {
        if now || self.look.0.elapsed() >= LOOK {
            self.look = (Instant::now(), Files::of(&self.setup) != self.files);
            self.looks += 1;
        }
    }
}

pub struct Shell {
    setup: Setup,
    page: Page,
    checked: Option<Checked>,
    /// Why the last press of "Check" started nothing.
    problems: Vec<String>,
    /// The last read of the project, with the path and setup it was read for.
    project: Option<(String, String, ProjectRead)>,
    picker: Picker,
}

impl Shell {
    /// The window on its setup page.
    #[must_use]
    pub fn new(setup: Setup, picker: Picker) -> Self {
        Self { setup, page: Page::Setup, checked: None, problems: Vec::new(), project: None, picker }
    }

    #[must_use]
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// The result page, when a check was started.
    #[must_use]
    pub fn window(&self) -> Option<&Window> {
        self.checked.as_ref().map(|c| &c.window)
    }

    /// Whether the setup, or a file it names at the last look, is another one
    /// than the last check was started with.
    #[must_use]
    pub fn stale(&self) -> bool {
        self.checked.as_ref().is_some_and(|c| c.setup != self.setup || c.look.1)
    }

    /// How often the window looked at the files of the last check.
    #[must_use]
    pub fn looks(&self) -> u32 {
        self.checked.as_ref().map_or(0, |c| c.looks)
    }

    /// The exit code when the window closes: the check's, and "not judged"
    /// with no check, or when the setup or one of its files changed after it.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match &self.checked {
            Some(c) if !self.stale() => c.window.exit_code(),
            _ => EXIT_NOT_JUDGED,
        }
    }

    /// Start the check of the setup and show its result page, or keep the
    /// setup page and name what is missing.
    pub fn check(&mut self) {
        match self.setup.args() {
            Ok(a) => {
                self.problems.clear();
                // Before the check reads them: a write during the check makes its result old.
                let files = Files::of(&self.setup);
                let window = Window::new(a.program.clone(), Job::spawn(move || load(&a)));
                self.checked = Some(Checked { setup: self.setup.clone(), files, look: (Instant::now(), false), looks: 0, window });
                self.page = Page::Result;
            }
            Err(problems) => {
                self.problems = problems;
                self.page = Page::Setup;
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        // The exit code is of the files as they stand when the window closes.
        let closing = ui.ctx().input(|i| i.viewport().close_requested());
        if let Some(c) = &mut self.checked {
            c.look(closing);
            // A result is on the screen: look again also when nobody moves the mouse.
            ui.ctx().request_repaint_after(LOOK);
        }
        egui::Panel::top("sim-pages").show(ui, |ui| self.bar(ui));
        match (self.page, &mut self.checked) {
            (Page::Result, Some(checked)) => checked.window.draw(ui),
            _ => {
                let before = (!self.problems.is_empty()).then(|| self.setup.clone());
                setup::show(ui, &mut self.setup, &self.problems, &mut self.project, &mut self.picker);
                // A corrected field leaves the list of what stopped the check.
                if before.is_some_and(|b| b != self.setup) {
                    self.problems = self.setup.args().err().unwrap_or_default();
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    /// Why the result on the page is an old one.
    fn old(&self) -> Option<&'static str> {
        let c = self.checked.as_ref()?;
        if c.setup != self.setup {
            return Some("The setup changed: the result is of the setup before. Press Check.");
        }
        c.look.1.then_some("A file of the setup changed: the result is of the file before. Press Check.")
    }

    fn bar(&mut self, ui: &mut Ui) {
        // Poll here too, so that a check ends while the setup page is shown.
        let running = self.checked.as_mut().is_some_and(|c| c.window.running());
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.page, Page::Setup, "Setup");
            ui.add_enabled_ui(self.checked.is_some(), |ui| ui.selectable_value(&mut self.page, Page::Result, "Result"));
            ui.separator();
            // One check at a time: a check cannot be stopped.
            let why = "The check of the last setup is not ended";
            if ui.add_enabled(!running, Button::new("Check")).on_disabled_hover_text(why).clicked() {
                self.check();
            }
            if running {
                ui.spinner();
                ui.label("Checking");
            }
            if let Some(why) = self.old() {
                let colour = ink(ui.visuals(), Kind::NotJudged);
                ui.label(RichText::new(why).color(colour));
            }
        });
    }
}
