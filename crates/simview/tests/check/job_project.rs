//! #2588 (slice 2): the command line of `--job`, the play seed of such a run, and `--job <project>`, which runs the
//! `camcraft-cli` beside `camcraft-sim`.
//!
//! Gate map: covers camcraft-simview src/check/job and src/play_seed.rs.
//!
//! Provenance: the jobs of `job.rs`; a stand-in shell script for the CLI.

use std::path::{Path, PathBuf};
use std::process::Command;

use camcraft_simview::check::args::{parse, Parsed};
use camcraft_simview::play_seed::seed;

use super::job::{analytic, fresh, job, nc, run, tool, Job};
use super::{check, program, text, STOCK, TOOLS};

#[test]
fn options_that_the_job_answers_are_refused_by_name() {
    let dir = job().write();
    let cases: [(&[&str], &str); 7] = [
        (&["--stock", STOCK], "--stock is refused with --job: the job gives the stock"),
        (&["--tools", TOOLS], "--tools is refused with --job: the job gives the tools"),
        (&["--fixture", STOCK], "--fixture is refused with --job: the job gives the workholding"),
        (&["--no-fixture"], "--no-fixture is refused with --job: the job gives the workholding"),
        (&["--indexed-a", "+X"], "--indexed-a is refused with --job: the job states the A axis of its machine"),
        (&["--setup", "Setup1"], "--setup needs a --job project"),
        (&["--job", "x"], "--job is given two times"),
    ];
    for (more, why) in cases {
        let (code, out) = run(&dir, &program(""), more);
        assert_eq!(code, Some(1), "{out}");
        assert!(out.contains(why), "{why}: {out}");
    }
    let file = nc(&program(""));
    let o = check(&[&file, "--dialect", "fanuc", "--stock", STOCK, "--tools", TOOLS, "--setup", "Setup1"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("--setup names a setup of a --job project"), "{}", text(&o));
}

/// The slot of `program`, then an index with a reference return at A90, and a line that turns A.
const TURNED: &str = "G0 Z50.\nG0 A90.\nG30\nG53 G0 Z0.\nG0 A0.\nG0 X-30. Y0.\nG0 X-30. Y0. Z40.\n";

#[test]
fn a_job_that_states_an_a_axis_reads_the_a_words_and_passes_nothing_of_the_turn() {
    let with = |rotary: &str| Job { more: format!("{rotary}{}", job().more), ..job() }.write();
    let indexed = with(r#""rotary":{"axis":"A","about":"+X","continuous":false},"#);
    let (code, out) = run(&indexed, &program(TURNED), &[]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("job A axis: about +X through the Y0 Z0 of G54; it only indexes"), "{out}");
    assert!(out.contains("A0 to A90 (an indexed A turn)") && out.contains("also sends A home from A90"), "{out}");
    let turning = format!("{TURNED}G1 X-20. A20. F100.\n");
    let (code, out) = run(&indexed, &program(&turning), &[]);
    assert!(code == Some(1) && !out.contains("--continuous-a"), "no option is named that a job refuses: {out}");
    let (code, out) = run(&with(r#""rotary":{"axis":"A","about":"-X","continuous":true},"#), &program(&turning), &[]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("about -X") && out.contains("lines with a turn of A"), "{out}");
    let (code, out) = run(&job().write(), &program(TURNED), &[]);
    assert!(code == Some(1) && out.contains("the job states no A axis that turns the part"), "{out}");
    let (code, out) = run(&with(r#""rotary":{"axis":"C","about":"+X","continuous":true},"#), &program(""), &[]);
    assert!(code == Some(1) && out.contains("rotary.axis"), "{out}");
}

#[test]
fn a_rapid_from_a_height_that_a_home_move_took_is_not_judged_through_the_stock() {
    // The post states X and Y first and Z on the next line: Z is not known until then. Here the
    // stock is around Z0, and a start at Z0 would run the tool through it.
    let body = "G53 G0 Z0.\nG0 X0. Y0.\nG0 X0. Y0. Z40.\nG0 X10.\n";
    let low = [-40.0, -20.0, -10.0, 40.0, 20.0, 10.0];
    let program = program("").replacen("G0 X-30.", &format!("{body}G0 X-30."), 1);
    let dir = Job { stock: analytic("rectangular", low), solids: vec![], ..job() }.write();
    let (_, out) = run(&dir, &program, &[]);
    let line = program.lines().position(|l| l == "G0 X0. Y0. Z40.").expect("the line") + 1;
    assert!(!out.contains(&format!("line {line}: the rapid")), "{out}");
    let skipped = out.lines().find(|l| l.contains("reference moves: ")).expect("named");
    assert!(skipped.contains(&format!(", {line}")) && !skipped.contains(&format!(", {}", line + 1)), "{skipped}");
}

#[test]
fn the_play_seed_plays_each_stock_of_a_job() {
    let seeded = |job: Job| {
        let dir = job.write();
        let raw: Vec<String> = [nc(&program("")).as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
        let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
        seed(&a)
    };
    let bull = tool("1", 10.0, 3.0, "");
    let played = seeded(Job { tools: vec![bull], ..job() }).expect("a box stock plays");
    assert_eq!(played.inputs.ops[0].corner, Some(3.0));
    let xs: Vec<f64> = played.inputs.stock_facets.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).collect();
    assert!(xs.iter().all(|x| *x == -40.0 || *x == 40.0), "{xs:?}");
    let mesh = Job { stock: r#""stock_source":"mesh","stock":{"file":"part.stl"}"#.to_owned(), ..job() };
    let played = seeded(mesh).expect("a mesh stock plays");
    assert!(played.inputs.stock_facets.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).all(|x| x.abs() == 1.0));
    let lying = analytic("cylindrical", [-30.0, -20.0, -20.0, 30.0, 20.0, 20.0]).replace("[0,0,1]", "[1,0,0]");
    let played = seeded(Job { stock: lying, ..job() }).expect("a lying cylinder plays");
    assert!(played.inputs.stock_facets.iter().flat_map(|t| [t.a.x, t.b.x, t.c.x]).all(|x| x.abs() == 30.0));
    let tilted = analytic("cylindrical", [-20.0, -20.0, -10.0, 20.0, 20.0, 0.0]).replace("[0,0,1]", "[0.6,0,0.8]");
    let why = seeded(Job { stock: tilted, ..job() }).expect_err("no stock");
    assert!(why.contains("cyl_axis along X, Y or Z: the play seed has no stock to play"), "{why}");
}

/// A copy of `camcraft-sim` in an empty folder, with `cli` beside it when given.
fn beside(cli: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = fresh("bin");
    let name = format!("camcraft-sim{}", std::env::consts::EXE_SUFFIX);
    std::fs::copy(env!("CARGO_BIN_EXE_camcraft-sim"), dir.join(&name)).expect("copy");
    if let Some(script) = cli {
        let path = dir.join(format!("camcraft-cli{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&path, script).expect("cli");
        #[cfg(unix)]
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("mode");
    }
    (dir.join(name), fresh("temp"))
}

/// Run that copy on a project, with its temporary folders under `temp`.
fn project(exe: &Path, temp: &Path, more: &[&str]) -> (Option<i32>, String) {
    let file = nc(&program(""));
    let mut command = Command::new(exe);
    command
        .arg("check")
        .args([file.as_str(), "--job", "my job.camproj", "--dialect", "fanuc"])
        .args(more)
        .env("TMPDIR", temp)
        .env("TMP", temp);
    // A test that forks while `beside` writes a file holds it open until its own exec, and
    // Linux refuses to run such a file ("Text file busy"). It ends by itself: try again.
    let mut tries = 0;
    let o = loop {
        let o = command.output();
        let busy = match &o {
            Ok(o) => text(o).contains("Text file busy"),
            Err(e) => e.kind() == std::io::ErrorKind::ExecutableFileBusy,
        };
        tries += 1;
        if !busy || tries == 100 {
            break o.expect("spawn");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(std::fs::read_dir(temp).expect("temp").count(), 0, "the temporary folder is removed: {}", text(&o));
    (o.status.code(), text(&o))
}

#[test]
fn a_project_without_camcraft_cli_beside_is_refused_with_the_path() {
    let (exe, temp) = beside(None);
    let (code, out) = project(&exe, &temp, &[]);
    assert_eq!(code, Some(1), "{out}");
    let cli = exe.with_file_name(format!("camcraft-cli{}", std::env::consts::EXE_SUFFIX));
    assert!(out.contains(&format!("camcraft-cli is not beside camcraft-sim: there is no {}", cli.display())), "{out}");
}

/// A stand-in CLI (a shell script): it records its arguments and copies a ready job to `-o`.
#[cfg(unix)]
#[test]
fn a_project_is_exported_by_the_cli_beside_and_its_failure_is_passed_on() {
    let dir = job().write();
    let log = fresh("log").join("args");
    let script = format!(
        "#!/bin/sh\nprintf '%s|' \"$@\" > '{}'\nwhile [ \"$1\" != -o ]; do shift; done\ncp -r '{dir}' \"$2\"\necho exported\n",
        log.display()
    );
    let (exe, temp) = beside(Some(&script));
    let (_, out) = project(&exe, &temp, &["--setup", "Op 1"]);
    assert!(out.contains("job: my job.camproj (G54 at setup X100.000") && out.contains("PASS        stock: "), "{out}");
    assert!(!out.contains("exported"), "the CLI's text is not part of the report: {out}");
    let args = std::fs::read_to_string(&log).expect("log");
    assert!(args.starts_with("sim-job|my job.camproj|--setup|Op 1|-o|"), "{args}");
    let (exe, temp) = beside(Some("#!/bin/sh\necho 'no setup named Nope' >&2\nexit 1\n"));
    let (code, out) = project(&exe, &temp, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-cli sim-job failed") && out.contains("no setup named Nope"), "{out}");
}
