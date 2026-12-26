//! #8079 round 8: beside the workholding (`rotary_flow_lead_beside`), a
//! tangent arc or line lead of Rotary Flow or Rotary Guided is written only
//! where the machine and the clearance threshold let it stand. Wherever
//! lead-off posts, so does every tangent program:
//!
//! - at the end of the machine's travel, on the shipped tilt-head file;
//! - on a slide no longer than lead-off's own program;
//! - on a mill-turn whose C must rewind between passes: a lead-out goes
//!   back over the pass end at rapid on the retract cylinder, so the link
//!   after it is as clear as lead-off's, and every lead stands;
//! - beside a chuck: no program comes nearer than the clearance warning
//!   threshold where lead-off does not.
//!
//! That holds for the document the program is made in. A threshold raised
//! later leaves the program as it is: it posts, and the report warns.
//!
//! Provenance: our own fixtures over our own commands and machine files;
//! the jobs are the pre-reviews' of rounds 7 and 8.

use camcraft_app::commands::History;
use camcraft_app::fixture_clearance::SetFixtureClearanceThreshold;
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{OpStatus, status_of};

use super::rotary_flow_lead_beside::{ARC, ARC3, Case, FLOW, GRBL, Got, LINE, LINE6, MILLTURN, TILT, run};
use crate::common::rotary_bar::Kind;

const LEADS: [RotaryLead; 4] = [ARC, ARC3, LINE, LINE6];
const GUIDED: Case = Case { kind: Kind::Guided, stub: 0.0, ..FLOW };

fn noted(g: &Got, words: &str) -> usize {
    g.notes.iter().filter(|n| n.contains("is not written") && n.contains(words)).count()
}

/// The tangent programs of `leads` beside lead-off's: it posts, so each of
/// them posts too, with no clearance warning that lead-off has not.
fn beside(c: &Case, leads: &[RotaryLead]) -> (Got, Vec<Got>) {
    let off = run(c, RotaryLead::None, false);
    off.posted.as_ref().unwrap_or_else(|e| panic!("{}: lead-off posts: {e}", c.name));
    let on = leads.iter().map(|&lead| {
        let on = run(c, lead, false);
        on.posted.as_ref().unwrap_or_else(|e| panic!("{} {lead:?}: posts where lead-off does: {e}\n{:#?}", c.name, on.notes));
        assert!(on.near.len() <= off.near.len(), "{} {lead:?}: {:#?} beside lead-off's {:#?}", c.name, on.near, off.near);
        on
    });
    let on = on.collect();
    (off, on)
}

#[test]
fn a_lead_past_the_travel_of_the_shipped_tilt_head_is_held_and_the_op_posts() {
    let c = Case { name: "lead-off's last X is the travel's end", stub: 10.0, machine: TILT, heights: (25.0, 15.0), zero_x: -584.0, ..FLOW };
    for (lead, on) in LEADS.iter().zip(beside(&c, &LEADS).1) {
        assert!(noted(&on, "it would leave the machine's X travel") > 0, "{lead:?}: {:#?}", on.notes);
        assert!(on.written() > 0, "{lead:?}: the leads at the other end stand: {:#?}", on.notes);
        assert!(on.moves.iter().all(|m| m.to.x + 584.0 <= 600.0), "{lead:?}");
    }
    let room = &beside(&Case { zero_x: 0.0, ..c }, &[ARC]).1[0];
    assert_eq!(noted(room, "machine's"), 0, "with room no lead is held: {:#?}", room.notes);
}

/// A slide as long as lead-off's program and no longer: the program with
/// leads is found too long as a whole, and only the leads past lead-off's
/// ends fall back.
#[test]
fn a_program_as_long_as_the_slide_keeps_only_the_leads_within_it() {
    fn short(m: &mut Machine) {
        let x = m.axes.iter_mut().find(|a| a.name == "X").expect("an X slide");
        x.stroke = Some(32.002);
    }
    let c = Case { name: "a 32 mm slide", heights: (25.0, 15.0), adjust: short, ..GUIDED };
    for (lead, on) in [ARC, LINE].iter().zip(beside(&c, &[ARC, LINE]).1) {
        assert!(noted(&on, "span more than the machine's X slide is long") > 0, "{lead:?}: {:#?}", on.notes);
    }
}

#[test]
fn a_mill_turn_whose_c_rewinds_between_passes_holds_every_lead_of_a_straight_bar() {
    fn half_turn(m: &mut Machine) {
        for a in &mut m.axes {
            a.travel = Some(if a.rotary { (-180.0, 180.0) } else { (-2000.0, 2000.0) });
        }
        let codes = |s: &str| s.to_owned();
        m.live_tool = Some(camcraft_app::machine::LiveToolCodes { c_axis_on: codes("M1001"), c_axis_off: codes("M1002"), spindle_on: codes("M1003"), spindle_off: codes("M1004") });
    }
    for r in [60.0, 25.0] {
        let c = Case { name: "C -180..180", machine: MILLTURN, straight: true, heights: (r, r), adjust: half_turn, ..GUIDED };
        let (off, all) = beside(&c, &LEADS);
        for (lead, on) in LEADS.iter().zip(all) {
            assert_eq!(noted(&on, ""), 0, "R {r} {lead:?}: no lead is held: {:#?}", on.notes);
            assert!(on.written() > 0 && on.moves.len() > off.moves.len(), "R {r} {lead:?}: {:#?}", on.notes);
            assert!(on.moves.iter().all(|m| m.rotary.is_some_and(|c| c.abs() <= 180.0 + 1e-6)), "R {r} {lead:?}");
        }
    }
}

/// The three programs of the round 7 pre-review whose leads came within
/// 0.073 to 0.191 mm of the chuck where lead-off stays 1.0 to 2.7 mm off.
#[test]
fn no_lead_comes_under_the_clearance_threshold_where_lead_off_does_not() {
    let shank = Case {
        name: "the shank at a solid chuck",
        body: true,
        solid: true,
        heights: (60.0, 22.0),
        steel: &[([-76.0, -26.16, -26.16], [-21.0, 26.16, 26.16], false)],
        ..GUIDED
    };
    let grbl = Case { name: "Flow on Grbl", stub: 10.0, machine: GRBL, heights: (60.0, 12.0), steel: &[([-86.0, -22.296, -22.296], [-22.691, 22.296, 22.296], false)], ..FLOW };
    let arc3 = Case { name: "a 3 mm arc", solid: true, steel: &[([-76.0, -19.868, -19.868], [-22.024, 19.868, 19.868], false)], ..GUIDED };
    // The round 8 pre-review's: the housing alone comes to 0.042 mm of a
    // fixed block that lead-off's stays 0.700 mm off.
    let housing = Case { name: "the housing at a fixed block", body: true, heights: (130.0, 22.0), steel: &[([56.7, -200.0, 60.0], [300.0, 200.0, 105.0], true)], ..GUIDED };
    for (c, leads) in [(shank, &[ARC, LINE][..]), (grbl, &[ARC3]), (arc3, &[ARC3]), (housing, &[RotaryLead::TangentArc { radius: 0.7 }])] {
        for (lead, on) in leads.iter().zip(beside(&c, leads).1) {
            assert!(noted(&on, "under the 0.500 mm clearance threshold") > 0, "{} {lead:?}: {:#?}", c.name, on.notes);
        }
    }
    // Nearer than lead-off with millimetres left: the chuck holds no lead.
    let far = Case { name: "a chuck 14 mm off", steel: &[([-76.0, -26.16, -26.16], [-34.0, 26.16, 26.16], false)], ..shank };
    let on = &beside(&far, &[ARC]).1[0];
    assert!(noted(on, "the workholding") == 0 && on.written() > 0, "{:#?}", on.notes);
}

/// The threshold goes from 0.5 mm to 3 mm once the program is made.
fn raised(world: &flecs_ecs::prelude::World) {
    History::default().execute(world, SetFixtureClearanceThreshold::new(world, None, Some(3.0)).expect("threshold"));
    let op = model::find_by_name(world, "OP").expect("op");
    assert_eq!(status_of(world, &op), OpStatus::Ok, "the op does not read as stale");
}

/// A lead that only comes nearer than a threshold raised later is not
/// refused: the program posts as it was made and the report warns, where
/// lead-off's (3.4 mm off) has no warning. Generated again it is held.
#[test]
fn a_threshold_raised_after_the_program_is_made_warns_and_does_not_refuse() {
    let made = Case { name: "a chuck past the end", solid: true, heights: (60.0, 22.0), steel: &[([23.4, -26.0, -26.0], [83.4, 26.0, 26.0], false)], ..GUIDED };
    let line = RotaryLead::TangentLine { length: 3.0 };
    let fresh = &beside(&made, &[line]).1[0];
    assert!(fresh.near.is_empty() && fresh.written() > 0, "clear at 0.5 mm: {:#?}", fresh.near);
    let stale = Case { after: raised, ..made };
    let off = run(&stale, RotaryLead::None, false);
    assert!(off.posted.is_ok() && off.near.is_empty(), "lead-off: {:?} {:#?}", off.posted, off.near);
    let on = run(&stale, line, false);
    on.posted.as_ref().unwrap_or_else(|e| panic!("it posts: {e}"));
    assert_eq!((on.struck, &on.moves), (0, &fresh.moves), "the program it was");
    assert!(on.near.len() == 1 && on.near[0].contains("0.87"), "and the report warns: {:#?}", on.near);
}
