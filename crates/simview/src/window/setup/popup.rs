//! The pop-up of the setup: one draft with a tab for the tools, the stock, the
//! fixtures and the offsets. "Check again" starts a check of the draft; the
//! Cancel button and the Escape key close it with no change. A click beside it
//! closes it only while nothing was changed, so that a slip loses no work.
//! Provenance: our own dialog over egui's modal.

use egui::{Button, Id, Label, RichText, ScrollArea, Stroke};

use super::draft::{Draft, tool_words};
use super::{Request, Tab, fields, tools};
use crate::check::args::Args;
use crate::check::report::Kind;
use crate::window::{ink, look, weak};

/// The width of the pop-up, and the height of the part that scrolls.
const WIDTH: f32 = 620.0;
const BODY: f32 = 340.0;
/// The room of the window that the parts over and under the body take.
const AROUND: f32 = 210.0;

pub(super) struct Pop {
    draft: Draft,
    /// The draft as the pop-up opened it.
    first: Draft,
    tab: Tab,
    origin: Request,
    /// The keys go to the pop-up at its first draw.
    new: bool,
    /// The tools of a sim job, each with what it is.
    job_tools: Vec<(u32, String)>,
}

pub(super) enum Outcome {
    Stay,
    Close,
    Check(Box<Args>),
}

impl Pop {
    pub(super) fn open(args: &Args, kept: Option<&(Draft, Tab)>, request: Request, job_tools: Vec<(u32, String)>) -> Self {
        let program = std::fs::read_to_string(&args.program).map(|text| tool_words(&text)).unwrap_or_default();
        let mut draft = Draft::of(args, &program);
        let tab = match request {
            Request::Ribbon(tab) => tab,
            Request::Tool(n) => {
                draft.select(n);
                Tab::Tools
            }
            Request::Failed => match kept {
                Some((kept, tab)) => {
                    draft = kept.clone();
                    // A tool that the program names and the draft lost has its row again.
                    draft.offer(&program);
                    *tab
                }
                None => Tab::Tools,
            },
        };
        Self { first: draft.clone(), draft, tab, origin: request, new: true, job_tools }
    }

    pub(super) fn origin(&self) -> Request {
        self.origin
    }

    pub(super) fn kept(&self) -> (Draft, Tab) {
        (self.draft.clone(), self.tab)
    }

    pub(super) fn show(&mut self, ctx: &egui::Context, args: &Args) -> Outcome {
        let style = ctx.global_style();
        // The fill of a panel, on which each ink of the look reads.
        let frame = egui::Frame::window(&style).fill(style.visuals.panel_fill).inner_margin(14);
        let new = std::mem::take(&mut self.new);
        let body = (ctx.content_rect().height() - AROUND).clamp(160.0, BODY);
        let modal = egui::Modal::new(Id::unique("sim-setup")).frame(frame).show(ctx, |ui| {
            ui.set_width(WIDTH);
            // The fields and boxes of the light look have the ground of the pop-up:
            // an edge shows where each one is.
            let edge = Stroke::new(1.0, look::ribbon(ui.visuals()).rule);
            ui.visuals_mut().widgets.inactive.bg_stroke = edge;
            ui.heading(format!("Setup: {}", self.tab.name()));
            ui.horizontal(|ui| {
                for tab in Tab::ALL {
                    let response = ui.add(Button::selectable(self.tab == tab, tab.name()).min_size(egui::vec2(72.0, 0.0)));
                    if new && tab == self.tab {
                        response.request_focus();
                    }
                    if response.clicked() {
                        self.tab = tab;
                    }
                    fields::ring(ui, &response);
                }
                let dim = weak(ui.visuals());
                ui.colored_label(dim, "All values are in mm.");
            });
            ui.separator();
            ScrollArea::vertical().id_salt(("sim-setup", self.tab.name())).max_height(body).min_scrolled_height(body).auto_shrink([false, false]).show(ui, |ui| {
                if self.draft.job && self.tab != Tab::Offsets {
                    let note = "This run was started with --job: the sim job gives the stock, the tools and the workholding, so they cannot be changed here.";
                    ui.add(Label::new(note).wrap());
                    ui.add_space(6.0);
                }
                match self.tab {
                    Tab::Tools => tools::show(ui, &mut self.draft, &self.job_tools),
                    Tab::Stock => fields::stock(ui, &mut self.draft),
                    Tab::Fixtures => fields::fixtures(ui, &mut self.draft),
                    Tab::Offsets => fields::offsets(ui, &mut self.draft),
                }
            });
            ui.separator();
            let read = self.draft.args(args);
            // Two lines of room, so that the buttons do not move with a reason.
            let line = ui.text_style_height(&egui::TextStyle::Body);
            ui.allocate_ui(egui::vec2(WIDTH, 2.0 * line), |ui| {
                ui.set_min_size(egui::vec2(WIDTH, 2.0 * line));
                if let Err(why) = &read {
                    let colour = ink(ui.visuals(), Kind::Fail);
                    ui.add(Label::new(RichText::new(why).color(colour)).wrap());
                }
            });
            let mut outcome = Outcome::Stay;
            ui.horizontal(|ui| {
                // The one button that starts something: in the ink of a selection.
                let visuals = ui.visuals();
                let text = RichText::new("Check again").strong().color(look::on_selection(visuals));
                let primary = Button::new(text).fill(visuals.selection.bg_fill).stroke(Stroke::new(1.0, look::on_selection(visuals)));
                let check = ui.add_enabled(read.is_ok(), primary);
                fields::ring(ui, &check);
                if check.clicked()
                    && let Ok(read) = read
                {
                    outcome = Outcome::Check(Box::new(read));
                }
                let cancel = ui.button("Cancel");
                fields::ring(ui, &cancel);
                if cancel.clicked() {
                    outcome = Outcome::Close;
                }
            });
            outcome
        });
        let beside = modal.backdrop_response.clicked();
        if matches!(modal.inner, Outcome::Stay) && modal.should_close() && !(beside && !self.draft.same(&self.first)) {
            return Outcome::Close;
        }
        modal.inner
    }
}
