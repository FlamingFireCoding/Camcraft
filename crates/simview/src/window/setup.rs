//! The setup of a window that has the arguments of its check: the pop-ups that
//! edit the tools, the stock, the fixtures and the work offsets, a program file
//! dropped on the window, and the command of what the window shows. Each change
//! starts the whole check again from the arguments, on the path of the first
//! one: no part of a shown result is changed in place.
//! Provenance: our own layout over egui's widgets and our own check.

use egui::{Align2, Id, Ui};

use super::{View, Window, look};
use crate::check::args::Args;
use crate::viewer::{Job, State, load};
use draft::Draft;

pub mod command;
mod draft;
mod fields;
mod popup;
mod tools;

/// A part of the setup: a button of the ribbon, and a tab of the pop-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Tools,
    Stock,
    Fixtures,
    Offsets,
}

impl Tab {
    pub(super) const ALL: [Self; 4] = [Self::Tools, Self::Stock, Self::Fixtures, Self::Offsets];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Tools => "Tools",
            Self::Stock => "Stock",
            Self::Fixtures => "Fixtures",
            Self::Offsets => "Offsets",
        }
    }
}

/// What opened the pop-up: the keys go back to it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Request {
    /// A button of the ribbon.
    Ribbon(Tab),
    /// The pop-up of the tool T`n`.
    Tool(u32),
    /// The button of a run that failed.
    Failed,
}

/// What the window has changed against its command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Changed {
    #[default]
    No,
    Setup,
    Program,
}

pub(super) struct Setup {
    args: Args,
    pub(super) changed: Changed,
    pub(super) copied: bool,
    open: Option<popup::Pop>,
    /// The draft and the tab of the last check that was started from the pop-up.
    kept: Option<(Draft, Tab)>,
}

impl Setup {
    /// The command of the check that the window shows.
    pub(super) fn command(&self) -> String {
        command::command(&self.args, command::Shell::here())
    }
}

fn start(args: &Args) -> Job {
    let args = args.clone();
    Job::spawn(move || load(&args))
}

impl Window {
    /// A window that checks `args`, in `ctx`, with its look. It can edit the
    /// setup and check again; a window made with a job alone cannot.
    #[must_use]
    pub fn with_setup(ctx: &egui::Context, args: Args) -> Self {
        look::install(ctx);
        let mut window = Self::new(args.program.clone(), start(&args));
        window.setup = Some(Setup { args, changed: Changed::No, copied: false, open: None, kept: None });
        window
    }

    /// The arguments of the check that the window shows; none for a window
    /// that was made with a job alone.
    #[must_use]
    pub fn args(&self) -> Option<&Args> {
        self.setup.as_ref().map(|setup| &setup.args)
    }

    /// Check `args` in place of what is shown. The old result goes at once.
    /// The sizes of the window and the switches of the view stay.
    fn recheck(&mut self, args: Args) {
        let mut view = View { side: self.view.side, ..View::default() };
        view.scene.no_path = self.view.scene.no_path;
        view.scene.no_machine = self.view.scene.no_machine;
        view.scene.hold_part = self.view.scene.hold_part;
        self.view = view;
        self.path.clone_from(&args.program);
        self.job = start(&args);
        if let Some(setup) = &mut self.setup {
            setup.args = args;
            setup.copied = false;
        }
    }

    /// A program file that was dropped on the window takes the place of the
    /// one that is checked. Only the first file of a drop counts.
    pub(super) fn take_drop(&mut self, ui: &Ui) {
        let Some(setup) = &mut self.setup else { return };
        let Some(file) = ui.input(|i| i.raw.dropped_files.first().map(|file| file.path().to_path_buf())) else { return };
        setup.changed = if setup.changed == Changed::Setup { Changed::Setup } else { Changed::Program };
        if let Some(program) = file.to_str().filter(|path| !path.is_empty()) {
            let args = Args { program: program.to_owned(), ..setup.args.clone() };
            self.recheck(args);
        } else {
            // No verdict of the old file stays.
            self.view = View::default();
            self.path = file.to_string_lossy().into_owned();
            self.job = Job::spawn(|| Err("the dropped file has no path that the check can read".to_owned()));
        }
        ui.ctx().request_repaint();
    }

    /// Open the pop-up that was asked for, draw it, and start the check that
    /// it asks for.
    pub(super) fn setup_popup(&mut self, ctx: &egui::Context) {
        let Some(setup) = &mut self.setup else { return };
        if let Some(request) = self.view.request.take() {
            let job_tools = match self.job.state() {
                State::Done(model) => model.tools().iter().map(|row| (row.number, super::tools::name(row))).collect(),
                _ => Vec::new(),
            };
            setup.open = Some(popup::Pop::open(&setup.args, setup.kept.as_ref(), request, job_tools));
            if let State::Done(model) = self.job.poll()
                && let Some(playback) = model.playback_mut()
            {
                // The pop-up is over the view: the playhead waits while it is open.
                playback.transport.pause();
            }
            ctx.request_repaint();
        }
        let Some(pop) = &mut setup.open else { return };
        match pop.show(ctx, &setup.args) {
            popup::Outcome::Stay => {}
            popup::Outcome::Close => {
                match pop.origin() {
                    Request::Ribbon(tab) => self.view.setup_focus = Some(tab),
                    Request::Tool(n) => self.view.tool_focus = Some(n),
                    Request::Failed => self.view.failed_focus = true,
                }
                setup.open = None;
                ctx.request_repaint();
            }
            popup::Outcome::Check(args) => {
                let origin = pop.origin();
                setup.kept = Some(pop.kept());
                setup.open = None;
                setup.changed = Changed::Setup;
                self.recheck(*args);
                match origin {
                    Request::Ribbon(tab) => self.view.setup_focus = Some(tab),
                    Request::Tool(n) => self.view.tool_focus = Some(n),
                    Request::Failed => {}
                }
                ctx.request_repaint();
            }
        }
    }

    /// What a file that hovers over the window would do.
    pub(super) fn hover_hint(&self, ctx: &egui::Context) {
        if self.setup.is_none() || ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let style = ctx.global_style();
        let frame = egui::Frame::window(&style).fill(style.visuals.panel_fill);
        egui::Area::new(Id::unique("sim-drop")).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new("Drop the program file to check it with this setup.").heading()).extend());
            });
        });
    }
}
