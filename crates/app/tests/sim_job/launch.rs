//! #2589: the files and the command line that open a posted program in
//! `camcraft-sim-window`. No process starts here.
//! Provenance: the documents of `../sim_job.rs`.
//!
//! Gate map (#2589): covers app::sim_launch.

use camcraft_app::commands::{CreateSetup, History, LoadMachine, SetSetupPost, SetSetupWcsFromPivot};
use camcraft_app::schema::PostRef;
use camcraft_app::setup_mount;
use camcraft_app::sim_launch::{locate, prepare, Origin, BINARY};
use camcraft_app::{machine, posting, project, sim_launch_machine};
use camcraft_sim::sim_bundle::{load_bundle, BundleRotary};

use super::{document, new_world, Tmp};

const NC: &str = "%\nG21 G90\n(not re-posted: this very text)\nM30\n%\n";

fn setup1(post: PostRef) -> Origin {
    Origin { setups: vec!["Setup1".into()], post }
}

#[test]
fn the_window_binary_is_looked_for_beside_the_program_and_named_when_missing() {
    let tmp = Tmp::new("locate");
    let file = format!("{BINARY}{}", std::env::consts::EXE_SUFFIX);
    let path = tmp.join(&file);
    assert!(file.starts_with("camcraft-sim-window"), "camcraft-sim has no window: {file}");
    let missing = format!("camcraft-sim-window is not installed next to CamCraft ({})", path.display());
    assert_eq!(locate(&tmp.0), Err(missing.clone()));
    std::fs::create_dir(&path).expect("folder");
    assert_eq!(locate(&tmp.0), Err(missing), "a folder of that name is no program");
    std::fs::remove_dir(&path).expect("folder");
    std::fs::write(&path, "").expect("file");
    assert_eq!(locate(&tmp.0), Ok(path));
}

#[test]
fn a_launch_holds_the_posted_text_its_post_and_the_job_and_names_them() {
    let (world, _h) = document();
    let before = project::save_text(&world).expect("text");
    let tmp = Tmp::new("launch");
    let launch = prepare(&world, NC, "op 10.nc", &setup1(PostRef::Named("Haas".into())), &tmp.0).expect("prepares");
    let at = |p: &str| launch.folder.path().join(p).to_str().expect("text").to_owned();
    // `camcraft-sim check` without the word `check`; the simulator reads the
    // dialect from the name of the post file.
    assert_eq!(launch.args, ["--job", &at("job"), "--post", &at("post/haas.cps"), &at("nc/op 10.nc")].map(str::to_owned));
    assert_eq!(std::fs::read_to_string(at("nc/op 10.nc")).expect("nc"), NC, "the shown text, not a new post");
    let (_, script) = posting::script_of(&PostRef::Named("Haas".into())).expect("script");
    assert_eq!(std::fs::read_to_string(at("post/haas.cps")).expect("post"), script);
    let job = load_bundle(&launch.folder.path().join("job")).expect("the sim loads the job");
    assert_eq!(job.wcs_frames.keys().collect::<Vec<_>>(), ["G55"]);
    assert_eq!(project::save_text(&world).expect("text"), before, "the document is only read");
    std::io::Write::write_all(&mut &launch.log, b"camcraft-sim-window: why").expect("log");
    assert_eq!(launch.folder.error_output(), "camcraft-sim-window: why");

    let other = prepare(&world, NC, "op 10.nc", &setup1(PostRef::Builtin), &tmp.0).expect("a second launch");
    assert_ne!(other.folder.path(), launch.folder.path(), "a fresh folder each time");
    assert!(other.args[3].ends_with("fanuc.cps"), "the first shipped post: {:?}", other.args);
    drop((launch, other));
    assert!(tmp.names().is_empty(), "each folder goes with its launch");
}

#[test]
fn a_users_own_post_goes_along_under_its_own_name() {
    let (world, _h) = document();
    let tmp = Tmp::new("own-post");
    let (_, script) = posting::script_of(&PostRef::Named("Haas".into())).expect("script");
    let mine = tmp.join("tormach.cps");
    std::fs::write(&mine, &script).expect("post");
    let post = PostRef::File(mine.to_str().expect("text").into());
    let launch = prepare(&world, NC, "p.nc", &setup1(post.clone()), &tmp.0).expect("prepares");
    assert!(launch.args[3].ends_with("tormach.cps") && launch.args[3] != mine.to_str().expect("text"), "{:?}", launch.args);
    drop(launch);
    std::fs::remove_file(&mine).expect("post");
    let why = prepare(&world, NC, "p.nc", &setup1(post), &tmp.0).expect_err("no post");
    assert!(why.contains("tormach.cps"), "{why}");
    assert!(tmp.names().is_empty());
}

#[test]
fn what_the_job_cannot_state_is_refused_by_name_and_no_folder_stays() {
    let (world, _h) = document();
    let tmp = Tmp::new("refused");
    let refused = |world: &_, origin: Origin, want: &str| {
        let why = prepare(world, NC, "p.nc", &origin, &tmp.0).expect_err("refused");
        assert!(why.contains(want), "{want}: {why}");
        assert!(tmp.names().is_empty(), "{want}: nothing stays");
    };
    let two = Origin { setups: vec!["Setup1".into(), "Setup2".into()], post: PostRef::Builtin };
    refused(&world, two, "the program holds 2 setups (Setup1, Setup2) and a sim job holds one");
    refused(&world, Origin { setups: vec!["Gone".into()], post: PostRef::Builtin }, "no setup named 'Gone'");
    refused(&world, setup1(PostRef::Named("Nope".into())), "built-in post Nope is not in the registry");
    // No setup is declared: the mount names it "".
    let bare = Origin { setups: vec![String::new()], post: PostRef::Builtin };
    refused(&new_world(), bare, "no operations");
    let gone = tmp.join("no/such");
    let why = prepare(&world, NC, "p.nc", &setup1(PostRef::Builtin), &gone).expect_err("no folder");
    assert!(why.contains("could not make the temporary folder"), "{why}");
}

#[test]
fn the_origin_of_a_file_is_the_setup_and_the_post_that_wrote_it() {
    let (world, mut h) = document();
    let haas = PostRef::Named("Haas".into());
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(haas.clone())).expect("post"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    assert_eq!(Origin::of_operation(&world, "Outline"), setup1(haas.clone()));
    let machine = setup_mount::machine_of(&world, Some("Setup1"));
    let mount = setup_mount::Mount { setups: vec!["Setup1".into()], machine, post: haas.clone() };
    assert_eq!(Origin::of_mount(&mount), setup1(haas));
}

/// The machine that the command line names, and why there is none.
fn machine_of(world: &flecs_ecs::prelude::World, tmp: &Tmp) -> (Option<String>, Option<String>) {
    let launch = prepare(world, NC, "p.nc", &setup1(PostRef::Builtin), &tmp.0).expect("prepares");
    let at = launch.args.iter().position(|a| a == "--machine");
    assert!(launch.args.last().is_some_and(|a| a.ends_with("p.nc")), "the program is last: {:?}", launch.args);
    (at.and_then(|i| launch.args.get(i + 1)).cloned(), launch.no_machine.clone())
}

#[test]
fn the_machine_of_the_setup_goes_along_as_the_file_it_was_read_from() {
    let (world, mut h) = document();
    let tmp = Tmp::new("machine");
    assert_eq!(machine_of(&world, &tmp), (None, None), "no machine is mounted, and nothing is wrong");
    let shipped = posting::builtin_machine_path("VMC 3-axis").expect("a file");
    let text = std::fs::read_to_string(&shipped).expect("reads");
    let parsed = machine::parse_mch(&text).expect("parses");
    h.execute(&world, LoadMachine::new(&world, posting::builtin_path("VMC 3-axis"), Some(parsed.clone())).expect("mount"));
    let (file, why) = machine_of(&world, &tmp);
    let file = file.expect("the file of the library, not a copy: a model stands beside it");
    assert_eq!((std::fs::canonicalize(&file).ok(), why), (std::fs::canonicalize(&shipped).ok(), None));
    assert!(std::path::Path::new(&file).is_absolute(), "{file}");

    let mine = tmp.join("mine.mch");
    std::fs::write(&mine, &text).expect("file");
    let path = mine.to_str().expect("text").to_owned();
    h.execute(&world, LoadMachine::new(&world, path.clone(), Some(parsed)).expect("mount"));
    assert_eq!(machine_of(&world, &tmp), (Some(path), None));
}

#[test]
fn a_machine_file_that_is_gone_or_changed_does_not_go_along_and_the_launch_stays() {
    let (world, mut h) = document();
    let tmp = Tmp::new("machine-gone");
    let text = super::machine::vmc_text();
    let parsed = machine::parse_mch(&text).expect("parses");
    let mine = tmp.join("mine.mch");
    let mount = |h: &mut camcraft_app::commands::History, path: &str| h.execute(&world, LoadMachine::new(&world, path.into(), Some(parsed.clone())).expect("mount"));
    let refused = |want: &str| {
        let (file, why) = machine_of(&world, &tmp);
        assert_eq!(file, None, "{want}");
        assert!(why.as_ref().is_some_and(|w| w.contains(want)), "{want}: {why:?}");
    };
    mount(&mut h, mine.to_str().expect("text"));
    refused("cannot be read");
    let slower = text.replacen("6000.0", "5999.0", 1);
    assert_ne!(slower, text);
    std::fs::write(&mine, slower).expect("file");
    refused("does not state the same machine");
    mount(&mut h, "");
    refused("is in the project only, with no file");
}

#[test]
fn the_machine_of_each_example_project_goes_along() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut seen = 0;
    for path in std::fs::read_dir(dir).expect("examples").map(|e| e.expect("an entry").path()) {
        if path.extension().is_none_or(|e| e != "camproj") {
            continue;
        }
        let world = new_world();
        project::load(&world, &path).expect("loads");
        let file = sim_launch_machine::file_of(&world, None).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
        seen += usize::from(file.is_some());
    }
    assert!(seen >= 5, "{seen} example projects mount a machine");
}

/// The world of the example project `name`, its toolpaths as they are saved.
fn example(name: &str) -> flecs_ecs::prelude::World {
    let world = new_world();
    project::load(&world, &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name)).expect("loads");
    world
}

#[test]
fn a_4_axis_project_opens_with_the_a_axis_of_its_machine() {
    let tmp = Tmp::new("a-axis");
    for (name, continuous) in [("first-4axis-part.camproj", false), ("first-continuous-4axis-part.camproj", true)] {
        let world = example(name);
        let launch = prepare(&world, NC, "p.nc", &setup1(PostRef::Named("Tormach PathPilot".into())), &tmp.0).unwrap_or_else(|why| panic!("{name}: {why}"));
        let job = load_bundle(&launch.folder.path().join("job")).expect("the sim loads the job");
        assert_eq!(job.rotary, Some(BundleRotary { reversed: false, continuous }), "{name}");
        let turned = job.plan.expect("a plan").iter().any(|op| !op.toolpath.is_prismatic());
        assert!(turned, "{name}: the plan keeps its tool axes");
    }
    let (world, _h) = document();
    let launch = prepare(&world, NC, "p.nc", &setup1(PostRef::Builtin), &tmp.0).expect("prepares");
    assert_eq!(load_bundle(&launch.folder.path().join("job")).expect("loads").rotary, None, "no A axis is made up");
}

#[test]
fn a_part_that_the_a_axis_cannot_turn_as_the_program_says_is_refused() {
    let tmp = Tmp::new("a-refused");
    let refused = |world: &_, want: &str| {
        let why = prepare(world, NC, "p.nc", &setup1(PostRef::Builtin), &tmp.0).expect_err("refused");
        assert!(why.contains(want), "{want}: {why}");
        assert!(tmp.names().is_empty(), "{want}: nothing stays");
    };
    let mut h = History::default();
    let world = example("first-4axis-part.camproj");
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([3.0, 0.0, 5.0])).expect("off the line"));
    refused(&world, "its work offset is Y0.000 Z5.000 off the centerline of the A axis");
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", None).expect("not stated"));
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("mount"));
    refused(&world, "its machine has no A axis");
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("mount"));
    refused(&world, "rotary axes, and the job states one A axis only");
}
