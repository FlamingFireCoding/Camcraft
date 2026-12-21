//! The rotary law read again on the machine that is mounted now (#7667).
//! What a rotary step does depends on the machine's chain (one A alone,
//! a pair with A or B outer: [`super::rotary_turns`]), and a machine is
//! no part of an operation's stamp: the post's live gate judges it here
//! and now, like the machine limits and the workholding. So a program
//! judged on one chain is judged again on the chain that will run it,
//! with no regenerate.
//!
//! - Only a path with a move that two chains can turn differently is
//!   read again (`verify::rotary_turns_matter`); every other path keeps
//!   its verdict for each machine.
//! - The read only adds findings. A cached finding stands until the
//!   operation is generated again.
//! - An operation whose inputs moved is not read: the post refuses it as
//!   out of date already. Inputs that cannot be read fail closed.
//!
//! Provenance: our own live-gate pattern (`first_traverse_live`, #5769);
//! no vendor material.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use flecs_ecs::prelude::World;

use crate::cl::{MoveKind, Toolpath};
use crate::verify::{self, EnvelopeUnjudgedWhy, RotaryTurns, Warning};

use super::Operation;

/// How many verdicts the memo remembers (one operation on one chain).
const CAP: usize = 32;

thread_local! {
    static MEMO: RefCell<Vec<(u64, Vec<Warning>)>> = const { RefCell::new(Vec::new()) };
}

/// Add what the radial law finds on the mounted machine's chain to `out`.
pub(super) fn add(world: &World, op_name: &str, op: &Operation, path: &Toolpath, out: &mut Vec<Warning>) {
    let setup = op.setup.as_deref();
    if super::rotary_law::rotary_tolerance(&op.params).is_none() {
        return;
    }
    let turns = super::rotary_turns::of(crate::machine::of_setup(world, setup).1.as_ref());
    if !verify::rotary_turns_matter(&turns, path) {
        return;
    }
    let stamp = super::current_stamp(world, &op.tool, &op.src, &op.params, op_name, setup);
    if stamp.is_none() || stamp != op.stamp {
        return;
    }
    let mut h = std::hash::DefaultHasher::new();
    format!("{stamp:?} {turns:?}").hash(&mut h);
    for m in &path.moves {
        (m.kind != MoveKind::Rapid, m.rotary.map(f64::to_bits)).hash(&mut h);
        [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z].map(f64::to_bits).hash(&mut h);
        m.axis.map(|a| a.map(f64::to_bits)).hash(&mut h);
    }
    let key = h.finish();
    let kept = MEMO.with(|m| m.borrow().iter().find(|(k, _)| *k == key).map(|(_, w)| w.clone()));
    let found = kept.unwrap_or_else(|| {
        let w = judged(world, op_name, op, path, &turns);
        MEMO.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= CAP {
                m.remove(0);
            }
            m.push((key, w.clone()));
        });
        w
    });
    for w in found {
        // A saved path holds fewer digits: the same finding by kind and move.
        if !out.iter().any(|o| verify::kind_and_move(o) == verify::kind_and_move(&w)) {
            out.push(w);
        }
    }
}

fn judged(world: &World, op_name: &str, op: &Operation, path: &Toolpath, turns: &RotaryTurns) -> Vec<Warning> {
    let mut warns = Vec::new();
    let unread = || {
        let at = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(0);
        vec![Warning::EnvelopeUnjudged { at, why: EnvelopeUnjudgedWhy::Unjudgeable }]
    };
    let job = match super::collect_job(world, op, op_name) {
        Ok(job) => job,
        Err(e) => {
            tracing::warn!("rotary verdict of {op_name} on the mounted machine: {e}");
            return unread();
        }
    };
    let Some(tolerance) = super::rotary_law::rotary_tolerance(&job.params) else { return unread() };
    let geom = job.tool.geom();
    let holder = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck);
    let cutter = verify::Cutter::of(&job.tool).with_body(&geom, &holder);
    super::rotary_law::rotary_into(
        &mut warns,
        path,
        &job.material.facets,
        job.stock_facets.as_deref(),
        &cutter,
        (tolerance, job.material.excess),
        (job.rotary_axis.as_ref(), turns),
    );
    warns
}
