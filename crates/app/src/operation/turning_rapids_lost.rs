//! #8351: the rapids a turning ride toward the chuck no longer makes,
//! judged as the walk away from the chuck makes them - the shop rule
//! that a rapid never enters uncut material (machine-tool handbooks),
//! kept for the move the other walk would make. Our own design, no
//! vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::turning::profile::Frame;
use crate::verify::Warning;

use super::super::drill_prior::PriorCell;
use super::super::turning_outline::Revolved;
use super::super::OpParams;
use super::{enters, faced_end, Meridian, SignedMeridian};

/// Law (d) on the exit a ride toward the chuck no longer makes (#8351).
///
/// A ride away from the chuck leaves each rung radially at the window's
/// top. Where the bar does not run on past that top
/// ([`crate::turning::Exit::Rapid`]), that move is a rapid, and
/// [`super::judge_axial_rapids`] convicts it when uncut stock
/// stands there: a finish posted ahead of its rough (#159), or a one-pass
/// ride over a raw bar. A ride toward the chuck enters at the top instead,
/// in front of the bar or by a radial lead at feed, and no move of it
/// crosses that ring at rapid. This law judges the move that is NOT in the
/// program: for each rung, the radial segment from the ride's top point
/// out to the rapids radius at the same station, exactly where the other
/// way's exit rapid stood. It is judged by [`enters`], against the stock
/// less what this path cut up to the end of that rung (the state the
/// other way judged its exit in: every rung before it, and this one's
/// ride), and less the program ahead. The rung's own radial lead (a feed
/// along that same segment, where the part runs on past the top) is left
/// out of that kerf: the other way had no such feed. A front entry feed
/// is kept: it runs in air in front of the bar's end. It counts only where
/// the other way's exit was a rapid; and the last rung is skipped when an
/// exit pick is set, since the pick replaces that exit. A conviction is a
/// [`Warning::RapidInStock`] on the rapid that brings the nose to that rung,
/// so the user reads the same refusal the other way gives.
///
/// The other way's first approach is lost too: it rapids from the opening
/// point down the rapids radius to the first rung's bottom, before any cut
/// of this path, where the ride toward the chuck stops in front of the bar.
/// That segment is judged the same way, with none of this path's cuts, as
/// move 0 (the other way's own number for it), unless a start pick replaces
/// it. Every later approach of the other way runs along the rapids radius
/// over the rungs already cut, which the real rapids toward the next rung's
/// entry retrace. The program is not changed; only the verdict.
pub(in crate::operation) fn judge(
    params: &OpParams,
    path: &Toolpath,
    cx: &Meridian,
    tool: &crate::tools::Tool,
    prior: &mut PriorCell,
    warns: &mut Vec<Warning>,
) {
    if tool.kind != crate::tools::ToolKind::Turning || crate::posting::nose::cut_way(tool) != crate::turning::CutWay::TowardChuck {
        return;
    }
    if !matches!(
        params,
        OpParams::ProfileRough { .. }
            | OpParams::ProfileFinish { .. }
            | OpParams::Chamfering { .. }
            | OpParams::TaperTurning { .. }
            | OpParams::MultiPassTurning { .. }
    ) {
        return;
    }
    // The bar as the kernel read it (#130, #229), for the exit it chose.
    let (stock_env, _) = super::super::turning_stock::read(params, cx.part, cx.stock);
    let Ok(frame) = Frame::about(cx.part) else { return };
    let sm = SignedMeridian::of(&frame, path);
    let Some(part) = Revolved::of(cx.part, &frame) else { return };
    let stock = match cx.stock {
        Some(s) => match Revolved::of(s, &frame) {
            Some(r) => Some(r),
            None => return,
        },
        None => None,
    };
    // The rungs: each run of feeds between rapids.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for (i, m) in path.moves.iter().enumerate() {
        match (m.kind == MoveKind::Rapid, open) {
            (false, None) => open = Some(i),
            (true, Some(s)) => {
                runs.push((s, i));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(s) = open {
        runs.push((s, path.moves.len()));
    }
    let picks = params.path_picks();
    let first = runs.first().copied();
    if picks.first(crate::path_picks::PickRole::Exit).is_some() {
        runs.pop();
    }
    // Each rung's radial lead (a feed from the rapids radius straight down
    // to its top) is not the other way's kerf: read it as a rapid.
    let mut proof = path.clone();
    for &(s, e) in &runs {
        let m = path.moves[s];
        let (a, b) = (sm.sr(m.from), sm.sr(m.to));
        let rho_clear = sm.sr(path.moves[e - 1].to).1;
        if (a.0 - b.0).abs() <= cx.z_tol && (a.1 - rho_clear).abs() <= cx.z_tol && (b.1 - a.1).abs() > cx.z_tol {
            proof.moves[s].kind = MoveKind::Rapid;
        }
    }
    let mut cap: Option<Option<f64>> = None;
    let mut convict = |a: (f64, f64), b: (f64, f64), i: usize, at: usize, cap: &mut Option<Option<f64>>, warns: &mut Vec<Warning>| {
        let hit = |cap: Option<f64>| enters(a, b, i, &proof, &sm, &part, stock.as_ref(), cap, cx, false);
        if !hit(None) {
            return;
        }
        let cap = *cap.get_or_insert_with(|| faced_end(prior, &frame, &sm, cx));
        if cap.is_some() && !hit(cap) {
            return;
        }
        let w = Warning::RapidInStock { at };
        if !warns.contains(&w) {
            warns.push(w);
        }
    };
    // The other way's first approach: from the opening point down the
    // rapids radius to the first rung's bottom, before any cut of this
    // path. The ride toward the chuck stops that rapid in front of the
    // bar. A start pick replaces it on both ways.
    if let (Some((s, e)), Some(open)) = (first, path.moves.first()) {
        let a = sm.sr(open.from);
        // The rung's leave at its bottom: its first feed out to that radius.
        let bottom = path.moves[s..e].iter().map(|m| sm.sr(m.to)).find(|q| (q.1 - a.1).abs() <= cx.z_tol);
        if let Some(bottom) = bottom.filter(|_| open.kind == MoveKind::Rapid && picks.first(crate::path_picks::PickRole::Start).is_none()) {
            convict(a, (bottom.0, a.1), 0, 0, &mut cap, warns);
        }
    }
    for &(s, e) in &runs {
        let top = sm.sr(path.moves[s].to);
        let rho_clear = sm.sr(path.moves[e - 1].to).1;
        if crate::turning::Exit::inside(stock_env, top.0) != crate::turning::Exit::Rapid || (rho_clear - top.1).abs() <= cx.z_tol {
            continue;
        }
        let at = if s > 0 && path.moves[s - 1].kind == MoveKind::Rapid { s - 1 } else { s };
        convict(top, (top.0, rho_clear), e, at, &mut cap, warns);
    }
}
