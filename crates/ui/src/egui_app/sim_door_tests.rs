//! #2589: how the end of a simulator reads, and a start that cannot work. The
//! button is pinned in `tests/gcode_viewer_simulate.rs`.
//! Gate map: covers ui::egui_app::sim_door.
//! Provenance: our own tests; no HSMWorks material.

use camcraft_app::schema::PostRef;
use camcraft_app::sim_launch::{prepare, Origin};

use super::{failure, process, result_id, SimDoor};
use crate::egui_app::browser_open;

#[test]
fn a_verdict_is_no_failure_and_bad_input_is_named() {
    for verdict in [0, 2, 3] {
        assert_eq!(failure(Some(verdict), "camcraft-sim-window: noise"), None, "{verdict}");
    }
    let said = "WARN gpu\ncamcraft-sim-window: the window did not open: no display\nlast line\n";
    assert_eq!(failure(Some(1), said).as_deref(), Some("the window did not open: no display (exit code 1)"));
    assert_eq!(failure(Some(101), "").as_deref(), Some("exit code 101"));
    assert_eq!(failure(None, "").as_deref(), Some("it was stopped"));
}

#[test]
fn the_simulator_is_looked_for_beside_this_program() {
    let exe = std::env::current_exe().expect("test executable");
    let why = SimDoor::default().locate().expect_err("no simulator beside a test");
    let folder = exe.parent().expect("folder").join("camcraft-sim-window");
    assert!(why.contains(&folder.display().to_string()), "{why}");
}

#[test]
fn a_program_that_does_not_start_is_named_and_its_folder_goes() {
    let mut state = crate::state::State::new();
    crate::egui_app::world::seed(&mut state);
    let origin = Origin { setups: vec![String::new()], post: PostRef::Builtin };
    let launch = prepare(&state.world, "M30\n", "p.nc", &origin, &std::env::temp_dir()).expect("prepares");
    let folder = launch.folder.path().to_path_buf();
    let ctx = egui::Context::default();
    let missing = folder.join("no-such-simulator");
    let why = process::start(&missing, launch, &ctx).expect_err("nothing to start");
    assert!(why.starts_with("could not start ") && why.contains("no-such-simulator"), "{why}");
    assert_eq!(browser_open::take_result(&ctx, result_id()), None, "told once, by the return");
    for _ in 0..200 {
        if !folder.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{} stays", folder.display());
}
