//! #2589: the files and the command line that open a posted program in
//! `camcraft-sim-window`. No process starts here.
//! Provenance: the documents of `../sim_job.rs`.
//!
//! Gate map (#2589): covers app::sim_launch.

use camcraft_app::commands::{CreateSetup, SetSetupPost};
use camcraft_app::schema::PostRef;
use camcraft_app::setup_mount;
use camcraft_app::sim_launch::{locate, prepare, Origin, BINARY};
use camcraft_app::{posting, project};
use camcraft_sim::sim_bundle::load_bundle;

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
