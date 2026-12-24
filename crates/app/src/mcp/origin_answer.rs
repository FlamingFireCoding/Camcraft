//! #8281: every caller of an MCP tool (the MCP server, the window's live
//! bridge, a script's `cam.call`) comes through `tools::call`, so this is
//! the one place an answer names the origins anchored on a stock point that
//! its call carried (a stock change, a part move or alignment, a re-import,
//! undo and redo alike) in `origins_moved`; no key when none moved. A
//! refusal that still carried one says so in its text.
//! Provenance: our own code over our own WCS watch.

use serde_json::{Value, json};

use crate::script::Env;
use crate::wcs_origin_watch::OriginWatch;

/// Run `call` on `env` and name in its answer the origins it carried.
pub(super) fn watched(env: &mut Env, call: impl FnOnce(&mut Env) -> Result<Value, String>) -> Result<Value, String> {
    let watch = OriginWatch::take(env.session.world());
    let outcome = call(env);
    let moved = watch.moved_words(env.session.world());
    if moved.is_empty() {
        return outcome;
    }
    match outcome {
        Ok(mut value) => {
            if let Some(out) = value.as_object_mut() {
                out.insert("origins_moved".into(), json!(moved));
            }
            Ok(value)
        }
        Err(e) => Err(format!("{e} ({} moved with the stock)", moved.join(", "))),
    }
}

#[cfg(test)]
#[path = "origin_answer_tests.rs"]
mod tests;
