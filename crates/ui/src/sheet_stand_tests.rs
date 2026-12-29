//! #9589: a device that cannot bind a storage buffer to a fragment shader
//! keeps the uncut sheet, and the window keeps saying so after the status
//! line moves on. The browser names the desktop program. A native window
//! does not.
//! Provenance: our own test of the lasting notice.
//!
//! Gate map (M4.4): covers ui::egui_app::view_pass, ui::egui_app::sheet_stand.

use crate::egui_app::sheet_stand::STATUS_CHARS;
use crate::egui_app::sheet_stand::sheet_stand_line;
use crate::egui_app::view_pass::{land_stock_eye, say_sheet_stands};
use crate::state::State;

const ERR: &str = "the device binds no storage buffers to a fragment shader";

#[test]
fn a_device_without_fragment_storage_is_said_in_the_window() {
    let mut native = State::new();
    say_sheet_stands(&mut native, ERR);
    let native_line = sheet_stand_line(false, ERR);
    assert!(native_line.contains(ERR), "{native_line}");
    assert!(native_line.contains("on this computer"), "{native_line}");
    assert!(native_line.contains("The simulation still runs."), "{native_line}");
    assert!(!native_line.contains("desktop program"), "{native_line}");
    assert!(native_line.chars().count() <= STATUS_CHARS, "{}", native_line.chars().count());
    assert_eq!(native.sheet_stand, native_line);
    assert!(native.status.contains(&native_line), "{}", native.status);
    let once = native.status.clone();
    say_sheet_stands(&mut native, ERR);
    assert_eq!(native.status, once, "the same refusal is said once");
    *native.status = "opened examples/catalog/2d/first-part.camproj".into();
    *native.status = "regenerated 3 operation(s)".into();
    assert_eq!(native.sheet_stand, native_line, "a later command does not clear the notice");

    let mut browser = State::new();
    browser.stock_notice_browser = true;
    say_sheet_stands(&mut browser, ERR);
    let browser_line = sheet_stand_line(true, ERR);
    assert!(browser_line.contains(ERR), "{browser_line}");
    assert!(browser_line.contains("Use the desktop program to examine the cut stock."), "{browser_line}");
    assert!(!browser_line.contains("on this computer"), "{browser_line}");
    assert!(browser_line.chars().count() <= STATUS_CHARS, "{}", browser_line.chars().count());
    assert_eq!(browser.sheet_stand, browser_line);
}

#[test]
fn a_long_device_error_keeps_the_solution_inside_the_toast() {
    let err = "x".repeat(500);
    let line = sheet_stand_line(true, &err);
    assert!(line.chars().count() <= STATUS_CHARS, "{}", line.chars().count());
    assert!(line.contains("Use the desktop program to examine the cut stock."), "{line}");
    assert!(line.contains('\u{2026}'), "{line}");
}

#[test]
fn a_refused_eye_lands_as_the_lasting_notice() {
    let mut state = State::new();
    state.stock_notice_browser = true;
    let mut eye = None;
    land_stock_eye(&mut state, &mut eye, Some(Err("no storage".into())));
    assert!(eye.is_none());
    assert!(state.sheet_stand.contains("desktop program"), "{}", state.sheet_stand);
    let kept = state.sheet_stand.clone();
    land_stock_eye(&mut state, &mut eye, None);
    assert_eq!(state.sheet_stand, kept, "an eye that has not landed does not clear the notice");
}

#[test]
fn the_three_shells_land_a_refused_eye_on_the_lasting_notice() {
    let web = include_str!("egui_app/shell_web.rs");
    let flag = web.find("state.stock_notice_browser = true").expect("the browser shell chooses its sentence");
    let eye = web.find("StockEye::new_async").expect("the browser awaits the eye");
    assert!(flag < eye, "the sentence is chosen before the eye is awaited");
    assert!(web.contains("land_stock_eye"), "the browser shell lands the eye through the shared helper");
    let frame = include_str!("egui_app/shell_window/frame.rs");
    assert!(frame.contains("land_stock_eye"), "the native frame lands the eye through the shared helper");
    let window = include_str!("egui_app/shell_window.rs");
    assert!(window.contains("land_stock_eye"), "the synchronous native fallback lands the eye through the shared helper");
}
