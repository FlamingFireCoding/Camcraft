//! The runs of the setup of the window: a sim job, a check that failed and the
//! way back, a program file dropped on the window, and the command that the
//! window copies. Run with `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/setup.rs and
//! src/window/setup/command.rs.
//!
//! Provenance: our own tests over our own fixtures.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_simview::check::args::{self, Args, Parsed};
use camcraft_simview::window::{Window, command};
use egui::{Event, Id, OutputCommand, Pos2, RawInput, Rect};

use super::window_playback::{button, frame, words};
use super::window_setup::{again, agrees, ended, is_open, open, passing, settle, started, tick, type_in};
use super::window_tools::click;
use super::{at, program, tmp};

#[derive(Debug)]
struct File(PathBuf);

impl egui::DroppedFile for File {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// One frame with `paths` dropped on the window; the texts it painted.
fn drop_files(ctx: &egui::Context, window: &mut Window, paths: &[&str]) -> String {
    let dropped_files = paths.iter().map(|path| Arc::new(File(path.into())) as egui::DroppedFileHandle).collect();
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0)));
    let mut full = ctx.run_ui(RawInput { screen_rect, dropped_files, ..Default::default() }, |ui| window.draw(ui));
    full.textures_delta.clear();
    let mut out = String::new();
    for clipped in &full.shapes {
        collect(&clipped.shape, &mut out);
    }
    out
}

fn collect(shape: &egui::Shape, out: &mut String) {
    match shape {
        egui::Shape::Text(t) => {
            out.push_str(t.galley.text());
            out.push('\n');
        }
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

#[test]
fn a_dropped_file_takes_the_place_of_the_program_and_no_old_verdict_stays() {
    let (ctx, mut window) = started(passing("drop-first.nc"));
    assert_eq!(window.exit_code(), 0);
    let deep = tmp("drop-deep.nc", &program("G0 Z10.\nG0 X0. Y10.\nG0 Z-5.\n"));
    let other = tmp("drop-other.nc", &program(""));
    // Only the first file counts.
    let painted = drop_files(&ctx, &mut window, &[&deep, &other]);
    assert!(!painted.contains("result:"), "the old verdict in the frame of the drop:\n{painted}");
    assert_eq!(window.args().map(|a| a.program.clone()), Some(deep));
    ended(&ctx, &mut window);
    assert_eq!(window.exit_code(), 2);
    assert!(words(&ctx, &mut window).contains("Program dropped on the window"));
    agrees(&window);
    drop_files(&ctx, &mut window, &["/no/such/program.nc"]);
    ended(&ctx, &mut window);
    assert_eq!(window.exit_code(), 1);
    assert!(window.model().is_none());
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("ERROR - the program was not checked") && !painted.contains("result:"), "{painted}");
}

#[test]
fn a_file_that_hovers_over_the_window_says_what_a_drop_does() {
    let (ctx, mut window) = started(passing("hover.nc"));
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0)));
    let hovered_files = vec![egui::HoveredFile::default()];
    let mut out = String::new();
    // The first draw of an area sets its size.
    for _ in 0..3 {
        out.clear();
        let input = RawInput { screen_rect, hovered_files: hovered_files.clone(), ..Default::default() };
        let mut full = ctx.run_ui(input, |ui| window.draw(ui));
        full.textures_delta.clear();
        full.shapes.iter().for_each(|s| collect(&s.shape, &mut out));
    }
    assert!(out.contains("Drop the program file to check it with this setup."), "{out}");
    settle(&ctx, &mut window);
    assert!(!words(&ctx, &mut window).contains("Drop the program file"));
}

#[test]
fn a_failed_run_has_a_way_back_that_keeps_the_draft() {
    // The program goes to T2, and no --tools states it.
    let mut a = passing("failed.nc");
    a.program = tmp("failed-t2.nc", &program("G0 Z10.\nT2 M6\nG43 H2\nG0 X0. Y0. Z10.\n"));
    let (ctx, mut window) = started(a);
    assert_eq!(window.exit_code(), 1);
    assert!(words(&ctx, &mut window).contains("the program uses T2"));
    button(&ctx, &mut window, "Change the setup");
    settle(&ctx, &mut window);
    // The program names T2: a row is there to be filled in.
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Setup: Tools") && painted.contains("T2  not stated"), "{painted}");
    let row = frame(&ctx, &mut window, Vec::new()).into_iter().find(|(t, _)| t == "T2  not stated").expect("the row").1.center();
    click(&ctx, &mut window, row);
    settle(&ctx, &mut window);
    for (field, value) in [("T2 diameter", "6"), ("T2 flute length", "20"), ("T2 holder diameter", "40"), ("T2 holder length", "50")] {
        type_in(&ctx, &mut window, field, value);
    }
    again(&ctx, &mut window);
    assert!(window.model().is_some(), "{}", words(&ctx, &mut window));
    agrees(&window);
    // And a setup that fails to run after an edit: the draft is kept.
    open(&ctx, &mut window, "Tools");
    button(&ctx, &mut window, "Remove T1");
    settle(&ctx, &mut window);
    again(&ctx, &mut window);
    assert_eq!(window.exit_code(), 1, "T1 is used and not stated");
    assert!(window.model().is_none());
    button(&ctx, &mut window, "Change the setup");
    settle(&ctx, &mut window);
    assert!(is_open(&ctx, &mut window));
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("T1  not stated") && painted.contains("T2  6 mm"), "{painted}");
    button(&ctx, &mut window, "Cancel");
    settle(&ctx, &mut window);
    assert!(words(&ctx, &mut window).contains("ERROR - the program was not checked"));
}

#[test]
fn with_a_job_the_pop_ups_say_who_gives_the_setup_and_take_no_edit() {
    let job = super::job::job().write();
    let nc = tmp("setup-job.nc", &program(""));
    let raw: Vec<String> = [nc.as_str(), "--job", &job, "--post", &at("assets/posts/fanuc.cps")].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = args::parse(&raw) else { panic!("the arguments parse") };
    let (ctx, mut window) = started(*a);
    assert!(window.model().is_some(), "{}", words(&ctx, &mut window));
    let before = window.args().cloned();
    for (tab, field) in [("Tools", ""), ("Stock", "Stock max X"), ("Fixtures", "")] {
        open(&ctx, &mut window, tab);
        let painted = words(&ctx, &mut window);
        assert!(painted.contains("This run was started with --job"), "{tab}: {painted}");
        assert!(!painted.contains("Round along"), "{tab}: the form of a job's stock is not a choice: {painted}");
        if !field.is_empty() {
            type_in(&ctx, &mut window, field, "99");
            assert!(!words(&ctx, &mut window).contains("99"), "a field of the job takes no text");
        }
        button(&ctx, &mut window, "Cancel");
        settle(&ctx, &mut window);
    }
    assert_eq!(window.args().cloned(), before);
    // The offsets are the caller's, as on the command line.
    open(&ctx, &mut window, "Offsets");
    assert!(!words(&ctx, &mut window).contains("started with --job"));
    tick(&ctx, &mut window, "Start");
    for (axis, value) in [("X", "-30"), ("Y", "0"), ("Z", "100")] {
        type_in(&ctx, &mut window, &format!("Start {axis}"), value);
    }
    again(&ctx, &mut window);
    assert_eq!(window.args().and_then(|a| a.start), Some([-30.0, 0.0, 100.0]));
    agrees(&window);
    // A tool pop-up of a job has no "Edit".
    let row = ctx.read_response(Id::unique(("sim-tool", 1_u32))).expect("the row").rect.center();
    click(&ctx, &mut window, row);
    settle(&ctx, &mut window);
    let painted = words(&ctx, &mut window);
    assert!(painted.contains("Tool T1") && !painted.contains("Edit\n"), "{painted}");
}

/// The words of a command, as a POSIX shell or the Windows runtime splits them.
fn split(line: &str, shell: command::Shell) -> Vec<String> {
    let (mut out, mut word, mut quote) = (Vec::new(), None::<String>, None::<char>);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ') => out.extend(word.take()),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '\\') if shell == command::Shell::Posix => word.get_or_insert_default().extend(chars.next()),
            // Two quotes in single quotes of PowerShell are one.
            (Some('\''), '\'') if shell == command::Shell::Windows && chars.peek() == Some(&'\'') => word.get_or_insert_default().extend(chars.next()),
            // Backslashes before the closing double quote are halved.
            (Some('"'), '\\') if shell == command::Shell::Windows => {
                let mut run = 1;
                while chars.next_if_eq(&'\\').is_some() {
                    run += 1;
                }
                let keep = if chars.peek() == Some(&'"') { run / 2 } else { run };
                word.get_or_insert_default().push_str(&"\\".repeat(keep));
            }
            (Some(q), c) if c == q => quote = None,
            (_, c) => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    out
}

fn parsed(words: &[String]) -> Args {
    match args::parse(words) {
        Ok(Parsed::Run(a)) => *a,
        Ok(Parsed::Help) => panic!("help: {words:?}"),
        Err(why) => panic!("{why}: {words:?}"),
    }
}

#[test]
fn the_command_reads_back_to_the_same_arguments() {
    let lists: [&[&str]; 5] = [
        &["p.nc", "--dialect", "fanuc", "--stock", "-30,-20,-20,30,20,20,round-x", "--tools", "T1=6"],
        &["p.nc", "--dialect", "fanuc", "--stock", "my stock/a bar.stl", "--tools", "T1=6"],
        &[
            "a part (v2)'s $x.nc", "--post", "none", "--dialect", "fanuc", "--machine", "C:\\my machines\\vmc.mch",
            "--stock", "-40.5,-20,-10,40,20,0.125",
            "--tools", "T1=10:flat:flute=20:shank=8x30:holder=40x50:center-cut,T2=6.5:ball:no-center-cut,T3=8:corner=1.5,T4=5:point=118,T5=4:probe,T6=6:tap,T7=3:ball:flute=9",
            "--wcs", "G54=0,0,50", "--wcs", "G59=-1.5,2,3", "--fixture", "1,2,3,4,5,6", "--fixture", "-6,-5,-4,-3,-2,-1", "--cell", "0.3", "--start", "-30,0,100",
            "--passive-m", "M10,11", "--continuous-a", "-X", "--comp", "wear", "--length-comp", "machine",
        ],
        &["-odd.nc".trim_start_matches('-'), "--dialect", "haas", "--stock", "0,0,0,1,1,1", "--tools", "T1=1", "--no-fixture", "--indexed-a", "+X", "--comp", "radius", "--length-comp", "program"],
        &["p.nc", "--job", "a job/", "--setup", "Op 1", "--post", "my posts/x.cps", "--wcs", "G55=1,2,3"],
    ];
    for list in lists {
        let words: Vec<String> = list.iter().map(|s| (*s).to_owned()).collect();
        // A --setup needs a project.
        let words: Vec<String> = words.iter().map(|w| if w == "a job/" { "job.camproj".to_owned() } else { w.clone() }).collect();
        let a = parsed(&words);
        assert_eq!(parsed(&command::words(&a)), a);
        for shell in [command::Shell::Posix, command::Shell::Windows] {
            let line = command::command(&a, shell);
            let split = split(&line, shell);
            assert_eq!(split[..2], ["camcraft-sim", "check"]);
            assert_eq!(parsed(&split[2..]), a, "{shell:?}: {line}");
        }
        #[cfg(unix)]
        {
            // A real shell reads the same words.
            let line = command::command(&a, command::Shell::Posix).replacen("camcraft-sim check", "printf '%s\\n'", 1);
            let o = std::process::Command::new("sh").arg("-c").arg(&line).output().expect("sh");
            let read: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().map(str::to_owned).collect();
            assert_eq!(parsed(&read), a, "{line}");
        }
    }
}

#[test]
fn the_copy_button_gives_the_command_of_the_check_that_is_shown() {
    let (ctx, mut window) = started(passing("copy.nc"));
    assert!(!words(&ctx, &mut window).contains("Copy command"), "nothing was changed");
    open(&ctx, &mut window, "Stock");
    type_in(&ctx, &mut window, "Stock max Z", "1");
    again(&ctx, &mut window);
    let pos = frame(&ctx, &mut window, Vec::new()).into_iter().find(|(t, _)| t == "Copy command").expect("the button").1.center();
    let pressed = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(&ctx, &mut window, vec![Event::PointerMoved(pos)]);
    frame(&ctx, &mut window, vec![pressed(true)]);
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 750.0)));
    let mut full = ctx.run_ui(RawInput { screen_rect, events: vec![pressed(false)], ..Default::default() }, |ui| window.draw(ui));
    full.textures_delta.clear();
    let copied: Vec<String> = full.platform_output.commands.iter().filter_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).collect();
    let a = window.args().expect("arguments");
    assert_eq!(copied, [command::command(a, command::Shell::here())]);
    assert_eq!(parsed(&split(&copied[0], command::Shell::here())[2..]), *a);
    assert!(words(&ctx, &mut window).contains("Command copied"));
}
