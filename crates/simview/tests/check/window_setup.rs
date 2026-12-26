//! #2587: the setup page and the way to the result, drawn in a plain egui
//! context (no renderer, no window, no file dialog).
//!
//! Gate map: covers camcraft-simview src/window/setup.rs and src/window/shell.rs.
//!
//! Provenance: our own tests over our own window.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use camcraft_simview::setup::{Setup, ToolRow};
use camcraft_simview::window::{Pick, Shell};
use camcraft_simview::{EXIT_BAD_INPUT, EXIT_NOT_JUDGED};
use egui::{Event, PointerButton, Pos2, RawInput, Shape};

use super::{program, tmp};

struct Drawn {
    ctx: egui::Context,
    shell: Shell,
    /// The user closes the window in the next frame.
    closing: bool,
    /// When the last frame asked for the next one.
    next: std::time::Duration,
}

impl Drawn {
    fn new(setup: Setup, picker: impl FnMut(Pick) -> Option<PathBuf> + 'static) -> Self {
        let mut d = Self { ctx: egui::Context::default(), shell: Shell::new(setup, Box::new(picker)), closing: false, next: std::time::Duration::MAX };
        d.frame(Vec::new());
        d
    }

    /// Draw one frame and give each text it painted with its middle.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        fn texts(shape: &Shape, out: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect().center())),
                Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                _ => {}
            }
        }
        let size = egui::vec2(1300.0, 1400.0);
        let mut input = RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
        if std::mem::take(&mut self.closing) {
            input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        }
        let shell = &mut self.shell;
        let mut full = self.ctx.run_ui(input, |ui| shell.draw(ui));
        self.next = full.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        full.textures_delta.clear();
        let mut out = Vec::new();
        full.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        out
    }

    fn painted(&mut self) -> String {
        self.frame(Vec::new()).into_iter().map(|(t, _)| t + "\n").collect()
    }

    /// Click the middle of the `nth` text that reads `text`.
    fn click(&mut self, text: &str, nth: usize) {
        let all = self.frame(Vec::new());
        let pos = all.iter().filter(|(t, _)| t == text).nth(nth).unwrap_or_else(|| panic!("{text:?} is not painted: {all:?}")).1;
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [vec![Event::PointerMoved(pos)], vec![button(true)], vec![button(false)], Vec::new()] {
            self.frame(events);
        }
    }

    /// Wait until the check has ended.
    fn ended(&mut self) {
        // "Checking" stands beside the button until the check ends, also with an error.
        while self.painted().contains("Checking") {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

fn filled(name: &str) -> Setup {
    Setup {
        program: tmp(name, &program("")),
        dialect: "fanuc".to_owned(),
        stock: ["-40", "-20", "-10", "40", "20", "0"].map(str::to_owned),
        tools: vec![ToolRow { diameter: "10".to_owned(), ..ToolRow::numbered(1) }],
        ..Setup::default()
    }
}

#[test]
fn an_empty_setup_starts_no_check_and_says_why() {
    let mut d = Drawn::new(Setup::default(), |_| None);
    let painted = d.painted();
    for want in ["Program", "Machine", "Stock, tools and fixtures", "Work offsets", "G59", "Set up here", "From a CamCraft project"] {
        assert!(painted.contains(want), "{want}\n{painted}");
    }
    assert!(!painted.contains("The check did not start"));
    d.click("Check", 0);
    let painted = d.painted();
    for want in ["The check did not start", "Program: no G-code file is chosen", "Tools: no tool is stated"] {
        assert!(painted.contains(want), "{want}\n{painted}");
    }
    assert!(d.shell.window().is_none());
    assert_eq!(d.shell.exit_code(), EXIT_NOT_JUDGED);
}

#[test]
fn a_filled_setup_is_checked_and_a_change_makes_the_result_old() {
    // A rapid through the stock: the check fails, and exits with 2.
    let mut setup = filled("window-setup.nc");
    setup.program = tmp("window-setup.nc", &program("G0 X-30. Y5.\n"));
    let mut d = Drawn::new(setup, |_| None);
    d.click("Check", 0);
    d.ended();
    let painted = d.painted();
    assert!(painted.contains("result: FAILED"), "{painted}");
    assert!(!painted.contains("The setup changed"), "{painted}");
    assert_eq!(d.shell.exit_code(), 2);
    d.click("Setup", 0);
    assert!(d.painted().contains("Work offsets"));
    d.click("Add a tool", 0);
    assert_eq!(d.shell.setup().tools.len(), 2);
    assert!(d.shell.stale());
    assert!(d.painted().contains("The setup changed"));
    assert_eq!(d.shell.exit_code(), EXIT_NOT_JUDGED, "the result is of another setup");
    // The new row has no size: the check does not start, and the page says why.
    d.click("Check", 0);
    assert!(d.painted().contains("Tools, row 2: the T number is not a whole number"));
    d.click("Remove", 1);
    assert_eq!(d.shell.exit_code(), 2, "the setup of the result again");
    d.click("Result", 0);
    assert!(d.painted().contains("result: FAILED"));
}

/// The program is a pipe that nothing writes to, so its check does not end.
#[cfg(unix)]
#[test]
fn no_second_check_starts_while_one_runs() {
    let pipe = std::env::temp_dir().join(format!("cc-simview-{}-pipe.nc", std::process::id()));
    let made = std::process::Command::new("mkfifo").arg(&pipe).status().expect("mkfifo runs");
    assert!(made.success());
    let mut d = Drawn::new(Setup { program: pipe.to_string_lossy().into_owned(), ..filled("window-setup-busy.nc") }, |_| None);
    d.click("Check", 0);
    assert!(d.painted().contains("Checking"));
    // A press now would name the row with no size, or start a second check.
    d.click("Setup", 0);
    d.click("Add a tool", 0);
    d.click("Check", 0);
    let painted = d.painted();
    std::fs::remove_file(&pipe).expect("the pipe is removed");
    assert!(painted.contains("Checking") && !painted.contains("The check did not start"), "{painted}");
    assert_eq!(d.shell.exit_code(), EXIT_NOT_JUDGED);
}

#[test]
fn choose_puts_the_file_in_its_field() {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    let mut d = Drawn::new(Setup { post: "old.cps".to_owned(), ..Setup::default() }, move |what| {
        log.borrow_mut().push(what);
        (what != Pick::Post).then(|| PathBuf::from(format!("/files/{what:?}")))
    });
    for nth in 0..3 {
        d.click("Choose...", nth);
    }
    d.click("From a CamCraft project", 0);
    d.click("Choose...", 3);
    assert_eq!(*asked.borrow(), [Pick::Program, Pick::Machine, Pick::Post, Pick::Project]);
    let s = d.shell.setup();
    assert_eq!((s.program.as_str(), s.machine.as_str(), s.project.as_str()), ("/files/Program", "/files/Machine", "/files/Project"));
    assert_eq!(s.post, "old.cps", "a cancelled dialog changes nothing");
}

#[test]
fn the_tools_of_the_program_become_rows() {
    let mut setup = filled("window-setup-tools.nc");
    setup.tools.clear();
    let mut d = Drawn::new(setup, |_| None);
    d.click("Add the tools of the program", 0);
    assert_eq!(d.shell.setup().tools, [ToolRow::numbered(1)]);
    let painted = d.painted();
    assert!(painted.contains("Added T1: state their sizes.") && !painted.contains("T0"), "{painted}");
    // T0 gets no row, and the page says what the check does with it.
    std::fs::write(&d.shell.setup().program, program("T0 M6\nG0 X0.\n")).expect("written again");
    d.click("Add the tools of the program", 0);
    let painted = d.painted();
    assert!(painted.contains("It calls T0, the empty spindle, which has no row"), "{painted}");
    let sized = Setup { program: d.shell.setup().program.clone(), ..filled("window-setup-t0.nc") };
    let mut d = Drawn::new(sized, |_| None);
    d.click("Check", 0);
    d.ended();
    assert_eq!(d.shell.exit_code(), EXIT_BAD_INPUT, "the check refuses it, as the page says");
}

#[test]
fn the_page_shows_what_a_project_gives_and_forgets_it_for_another() {
    let dir = super::job::job().write();
    let mut d = Drawn::new(Setup { from_project: true, project: dir, ..Setup::default() }, |_| Some(PathBuf::from("other.cc")));
    assert!(!d.painted().contains("Add a tool"), "the project gives the tools");
    d.click("Show what it gives", 0);
    let mut painted = d.painted();
    while painted.contains("Reading the project") {
        std::thread::sleep(std::time::Duration::from_millis(5));
        painted = d.painted();
    }
    assert!(painted.contains("job stock: box X-40.000..40.000"), "{painted}");
    d.click("Choose...", 3);
    let painted = d.painted();
    assert!(!painted.contains("job stock"), "{painted}");
}

#[test]
fn a_check_that_cannot_read_its_program_ends_with_bad_input() {
    let mut d = Drawn::new(Setup { program: "/no/such/file.nc".to_owned(), ..filled("window-setup-none.nc") }, |_| None);
    d.click("Check", 0);
    d.ended();
    assert!(d.painted().contains("ERROR - the program was not checked"));
    assert_eq!(d.shell.exit_code(), EXIT_BAD_INPUT);
}

#[test]
fn a_file_written_after_the_check_makes_the_result_old() {
    let post = tmp("window-setup-files.cps", &std::fs::read_to_string(super::at("assets/posts/fanuc.cps")).expect("a post"));
    let setup = Setup { post: post.clone(), ..filled("window-setup-files.nc") };
    let nc = setup.program.clone();
    let mut d = Drawn::new(setup, |_| None);
    for file in [nc, post] {
        d.click("Check", 0);
        d.ended();
        let code = d.shell.exit_code();
        assert!(code != EXIT_BAD_INPUT && !d.shell.stale(), "{file}: {code}");
        let text = std::fs::read_to_string(&file).expect("the file");
        std::fs::write(&file, format!("{text}\n")).expect("written again");
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert!(d.painted().contains("A file of the setup changed"), "{file}");
        assert!(d.shell.stale(), "{file}");
        assert_eq!(d.shell.exit_code(), EXIT_NOT_JUDGED, "{file}");
    }
    d.click("Check", 0);
    d.ended();
    assert!(!d.shell.stale() && !d.painted().contains("changed"), "checked again");
}

#[test]
fn a_file_of_a_job_directory_written_after_the_check_makes_the_result_old() {
    let dir = super::job::job().write();
    let mesh = std::path::Path::new(&dir).join("workholding/00.stl");
    let mut d = Drawn::new(Setup { from_project: true, project: dir, ..filled("window-setup-job.nc") }, |_| None);
    d.click("Check", 0);
    d.ended();
    assert!(!d.shell.stale());
    let mut bytes = std::fs::read(&mesh).expect("a mesh");
    bytes.push(0);
    std::fs::write(&mesh, bytes).expect("written again");
    d.closing = true;
    d.painted();
    assert!(d.shell.stale(), "the window looks when it closes");
    assert_eq!(d.shell.exit_code(), EXIT_NOT_JUDGED);
}

#[test]
fn the_files_are_looked_at_two_times_a_second_at_most() {
    let look = std::time::Duration::from_millis(500);
    let mut d = Drawn::new(filled("window-setup-looks.nc"), |_| None);
    d.click("Check", 0);
    d.ended();
    let (before, from) = (d.shell.looks(), std::time::Instant::now());
    for _ in 0..60 {
        d.painted();
        assert_ne!(d.shell.exit_code(), EXIT_BAD_INPUT);
    }
    let most = 1 + from.elapsed().as_millis() / look.as_millis();
    assert!(u128::from(d.shell.looks() - before) <= most, "{} looks, at most {most}", d.shell.looks() - before);
}

#[test]
fn a_result_asks_for_the_next_look_when_nothing_moves() {
    let settled = |d: &mut Drawn| {
        // The pointer leaves, and what moves on the page comes to rest.
        d.frame(vec![Event::PointerGone]);
        (0..200).map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            d.painted();
            d.next
        }).last().expect("frames")
    };
    // This program does not read, so its result has no picture that asks for frames itself.
    let mut d = Drawn::new(Setup { program: "/no/such/file.nc".to_owned(), ..filled("window-setup-rest.nc") }, |_| None);
    let look = std::time::Duration::from_millis(500);
    assert!(settled(&mut d) > look, "with no check the window rests: {:?}", d.next);
    d.click("Check", 0);
    d.ended();
    assert!(settled(&mut d) <= look, "{:?}", d.next);
}

#[test]
fn a_corrected_field_leaves_the_list_and_the_hint() {
    let mut setup = filled("window-setup-list.nc");
    (setup.stock, setup.tools) = (Default::default(), Vec::new());
    let mut d = Drawn::new(setup, |_| Some(PathBuf::from("other.nc")));
    d.click("Check", 0);
    let painted = d.painted();
    assert!(painted.contains("Stock: no size is stated") && painted.contains("Tools: no tool is stated"), "{painted}");
    d.click("Add the tools of the program", 0);
    let painted = d.painted();
    assert!(painted.contains("Stock: no size is stated") && !painted.contains("Tools: no tool is stated"), "{painted}");
    assert!(painted.contains("Tool T1: diameter is empty") && painted.contains("Added T1"), "{painted}");
    // Another program: the hint is not of it.
    d.click("Choose...", 0);
    assert!(!d.painted().contains("Added T1"));
}

#[test]
fn each_field_of_a_tool_has_a_name_for_a_screen_reader() {
    let mut d = Drawn::new(filled("window-setup-names.nc"), |_| None);
    d.ctx.enable_accesskit();
    let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1300.0, 1400.0))), ..Default::default() };
    let shell = &mut d.shell;
    let mut full = d.ctx.run_ui(input, |ui| shell.draw(ui));
    full.textures_delta.clear();
    let update = full.platform_output.accesskit_update.expect("the tree for a screen reader");
    for want in ["Tool row 1 T number", "Tool row 1 diameter", "Tool row 1 ball", "Tool row 1 probe"] {
        assert!(update.nodes.iter().any(|(_, n)| n.label() == Some(want)), "{want}");
    }
}
