//! #9589: the lasting sentence when the device cannot draw the cut stock.
//! The status line is replaced by the next command. This sentence stays on
//! its own toast while the simulation shows the uncut stock. A browser
//! names the desktop program. A native window says the simulation still
//! runs, because the user is already there.
//! Provenance: our own words for the window. No vendor manual text.

use crate::state::State;

pub(crate) use super::view_notices::STATUS_CHARS;

/// The sentence the window keeps. The device error is shortened so the
/// solution still fits the toast ([`STATUS_CHARS`]).
pub(crate) fn sheet_stand_line(browser: bool, err: &str) -> String {
    let (head, tail) = if browser {
        (
            "the cut stock cannot be drawn, the uncut stock shows: ",
            "Use the desktop program to examine the cut stock.",
        )
    } else {
        (
            "the cut stock cannot be drawn on this computer, the uncut stock shows: ",
            "The simulation still runs.",
        )
    };
    let glue = ". ";
    let fixed = head.chars().count() + glue.chars().count() + tail.chars().count();
    let err_fit = fit_chars(err, STATUS_CHARS.saturating_sub(fixed));
    format!("{head}{err_fit}{glue}{tail}")
}

/// Write the lasting sentence. The status line still hears it once; the
/// next command replaces that line, and the toast does not.
pub(crate) fn say_sheet_stands(state: &mut State, err: &str) {
    let line = sheet_stand_line(state.stock_notice_browser, err);
    if state.sheet_stand != line {
        state.sheet_stand.clone_from(&line);
    }
    state.say_once(&line);
}

/// `text` in at most `room` characters. A cut keeps a final ellipsis.
fn fit_chars(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let Some(keep) = room.checked_sub(1) else {
        return String::new();
    };
    let mut out: String = text.chars().take(keep).collect();
    out.push('\u{2026}');
    out
}
