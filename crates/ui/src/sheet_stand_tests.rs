//! #9589: a device that cannot bind a storage buffer to a fragment shader
//! keeps the uncut sheet, and the window says so once.
//! Provenance: our own test of the status line.
//!
//! Gate map (M4.4): covers ui::egui_app::view_pass.

use crate::egui_app::view_pass::say_sheet_stands;
use crate::state::State;

#[test]
fn a_device_without_fragment_storage_is_said_in_the_window() {
    let mut state = State::new();
    let err = "the device binds no storage buffers to a fragment shader";
    say_sheet_stands(&mut state, err);
    let line = format!("the cut stock cannot be drawn, the uncut stock shows: {err}");
    assert!(state.status.contains(&line), "{}", state.status);
    let once = state.status.clone();
    say_sheet_stands(&mut state, err);
    assert_eq!(state.status, once, "the same refusal is said once");
}
