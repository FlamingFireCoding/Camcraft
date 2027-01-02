//! #7794 (#8786): the upper limit of a typed helix of the V2 2D Pocket and 2D
//! Offset, the fields that the page hides, and a grid of jobs over both.
//! Provenance: our own tests; the numbers are worked out by hand.

use super::super::super::super::offset_v2::{offset_v2, offset_v2_settings};
use super::*;

fn approach(helix_pitch: f64, helix_angle: f64) -> Links {
    Links { approach: crate::approach::Approach { helix_pitch, helix_angle, ..Links::PLANAR.approach }, ..Links::PLANAR }
}

fn transition(helix_pitch: f64, entry: Links) -> Links {
    Links { transition: Some(Entry3D::Helix), helix_pitch, ..entry }
}

/// The job of `links` on a helix of radius `r`, down to `bottom` in steps of
/// `stepdown`.
fn job(r: f64, bottom: f64, stepdown: f64, links: Links) -> PocketParams {
    PocketParams { helix_radius: r, bottom_z: bottom, stepdown, ..params(links) }
}

/// A typed pitch or angle over 15 degrees on the helix radius is refused by
/// name, with the field and the most it may hold: 2 pi 1.5 tan 15 is 2.5253
/// mm, rounded down. Before, 89 degrees went down at 48 degrees, and a pitch
/// of 1 mm on a radius of 0.05 mm at 70.
#[test]
fn a_helix_over_15_degrees_is_refused_by_name() {
    let walls = round(15.0);
    let cases = [
        (job(1.5, -10.0, 10.0, approach(0.0, 89.0)), "set by Helix angle", "Set Helix angle to 15 degrees or less"),
        (job(1.5, -4.0, 2.0, approach(0.0, 15.001)), "set by Helix angle", "Set Helix angle to 15 degrees or less"),
        (job(0.2, -4.0, 2.0, approach(1.0, 0.0)), "set by Helix pitch", "Set Helix pitch to 0.336 mm or less"),
        (job(0.05, -4.0, 2.0, approach(1.0, 0.0)), "set by Helix pitch", "Set Helix pitch to 0.084 mm or less"),
        (job(1.5, -4.0, 2.0, approach(2.526, 0.0)), "set by Helix pitch", "Set Helix pitch to 2.525 mm or less"),
        (job(1.5, -4.0, 2.0, transition(2.526, approach(0.6, 0.0))), "set by Descent helix pitch", "Set Descent helix pitch to 2.525 mm or less"),
        // A transition's pitch is read also where one level is all there is.
        (job(1.5, -2.0, 2.0, transition(50.0, Links::PLANAR)), "set by Descent helix pitch", "Set Descent helix pitch to 2.525 mm or less"),
    ];
    for (p, field, fix) in cases {
        for (lead, got, settings) in [
            (V2_POCKET, pocket_v2(&p, &walls, &CornerRelief::default()), pocket_v2_settings(&p, &CornerRelief::default())),
            ("V2 2D Offset", offset_v2(&p, &walls, &CornerRelief::default()), offset_v2_settings(&p, &CornerRelief::default())),
        ] {
            let e = got.expect_err(fix).to_string();
            assert!(e.contains(lead) && e.contains("cannot enter by a helix of") && e.contains(field) && e.contains("the steepest entry helix is 15.000 degrees") && e.contains(fix), "{lead}, {fix}: {e}");
            assert!(lead == V2_POCKET || !e.contains("pocket"), "{e}");
            assert!(!settings, "{lead}, {fix}: a refused setting");
        }
    }
    // The numbers of the texts are planned.
    for links in [approach(0.0, 15.0), approach(2.525, 0.0), transition(2.525, approach(0.6, 0.0))] {
        check_laws("at the limit", &params(links), &walls);
    }
    check_laws("at the limit, r 0.05", &job(0.05, -4.0, 2.0, approach(0.084, 0.0)), &walls);
}

/// The limit of the tool maker: 5 degrees is 0.8246 mm a turn on a radius of
/// 1.5, and a limit of 0 takes no pitch at all. A job with no pitch set reads
/// no limit: it keeps the ramp angle.
#[test]
fn the_limit_of_the_tool_maker_is_said_with_the_most_it_allows() {
    let said = |links: Links, most: f64| crate::machining2d::pocket_v2_ramp_refusal(&params(links), Some(most));
    let why = said(approach(0.9, 0.0), 5.0).expect("over 5 degrees");
    assert!(why.contains("the maker of this tool allows 5.000 degrees. Set Helix pitch to 0.824 mm or less"), "{why}");
    assert_eq!(said(approach(0.824, 0.0), 5.0), None);
    let why = said(approach(0.0, 6.0), 4.5678).expect("over 4.5678 degrees");
    assert!(why.contains("Set Helix angle to 4.567 degrees or less"), "{why}");
    let why = said(transition(0.9, Links::PLANAR), 5.0).expect("over 5 degrees");
    assert!(why.contains("set by Descent helix pitch"), "{why}");
    // A maker's limit over 15 degrees does not raise the 15.
    assert!(said(approach(0.0, 20.0), 30.0).is_some_and(|w| w.contains("the steepest entry helix is 15.000 degrees")));
    for links in [approach(0.001, 0.0), approach(0.0, 0.5), transition(0.1, Links::PLANAR)] {
        let why = said(links, 0.0).expect("no ramp at all");
        assert!(why.contains("the maker of this tool allows no ramp"), "{why}");
    }
    for links in [Links::PLANAR, Links { helix_pitch: 5.0, ..Links::PLANAR }] {
        assert_eq!((said(links, 0.0), said(links, 1.0)), (None, None));
    }
}

/// A transition pitch whose row the page hides (no Helix transition) neither
/// drives the path nor refuses the job, with an island too. Before, 0.5 went
/// down at 7.6 and 9 degrees.
#[test]
fn a_hidden_transition_pitch_does_not_count() {
    let walls = round(15.0);
    let ring = |r: f64, cw: f64| Ring::new((0..128).map(|i| cw * f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect()).expect("loop");
    let island = Region::new(vec![ring(20.0, 1.0), ring(6.0, -1.0)]).expect("region");
    let planned = |walls: &Region, links: Links| pocket_v2(&PocketParams { stepover: 1.2, ..params(links) }, walls, &CornerRelief::default()).expect("plans");
    for hidden in [0.5, 50.0] {
        let links = Links { helix_pitch: hidden, ..Links::PLANAR };
        assert!(pocket_v2_settings(&params(links), &CornerRelief::default()), "{hidden}");
        assert_eq!(planned(&walls, links), planned(&walls, Links::PLANAR), "{hidden}");
        assert_eq!(planned(&island, links), planned(&island, Links::PLANAR), "{hidden}, island");
        let set = approach(0.6, 0.0);
        assert_eq!(planned(&walls, Links { helix_pitch: hidden, ..set }), planned(&walls, set), "{hidden} beside an entry pitch");
    }
}

/// A last level of 0.01 mm under a level of 2 took the old cap of 0.01 mm a
/// turn: more half turns than the kernel takes, so the job was refused.
#[test]
fn a_thin_last_level_is_planned_at_the_typed_pitch() {
    check_laws("z-10.01 / 2, pitch 0.5", &job(1.5, -10.01, 2.0, approach(0.5, 0.0)), &round(15.0));
}

/// True when a level of `p` with a typed pitch needs over 1024 turns of it
/// from the top plus the air.
fn too_long(p: &PocketParams) -> bool {
    let levels = crate::machining2d::cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown).expect("levels");
    levels.iter().enumerate().any(|(k, &z)| {
        let pitch = shown_pitch(p, k);
        pitch > 0.0 && ((p.top_z - z + 0.5) / pitch).ceil() > 1024.0
    })
}

/// On a helix of radius `r`, over tops, stepdowns, remainders, level links and
/// each way to set the two fields: every job under the limit is planned and
/// keeps the laws of `check_laws`; every job over it is refused by name. The
/// kernel takes 2048 half turns: only a typed pitch so fine that a level needs
/// more is refused for its length. Returns the number of jobs refused for it.
fn grid(r: f64) -> usize {
    let (mut planned, mut refused, mut long) = (0, 0, 0);
    let most = std::f64::consts::TAU * r * 15.0_f64.to_radians().tan();
    let sets = [
        ("fine pitch", approach(0.05, 0.0)),
        ("pitch under the limit", approach(most * 0.97, 0.0)),
        ("angle 15", approach(0.0, 15.0)),
        ("angle 0.7", approach(0.0, 0.7)),
        ("both entries", transition(most * 0.4, approach(most * 0.9, 0.0))),
        ("transition alone", transition(most * 0.9, Links::PLANAR)),
        ("entry alone", transition(0.0, approach(most * 0.6, 0.0))),
        ("hidden pitch", Links { helix_pitch: most * 3.0, ..approach(most * 0.6, 0.0) }),
        ("pitch over the limit", approach(most * 1.01, 0.0)),
        ("transition over the limit", transition(most * 1.01, approach(most * 0.5, 0.0))),
    ];
    for (i, (what, links)) in sets.into_iter().enumerate() {
        // Each set takes each stepdown once, with a remainder in turn.
        for (j, stepdown) in [0.7, 2.0, 10.0].into_iter().enumerate() {
            for (k, rest) in [0.001, 0.4, 1.0].into_iter().enumerate().skip((i + j) % 3).take(1) {
                // The tops and the level links take turns over the grid.
                let top = [0.0, 8.0, -3.0][(i + k) % 3];
                let level = [Link::Clearance, Link::Retract, Link::KeepDown][(j + k + i) % 3];
                let mut p = job(r, top - stepdown * (1.0 + rest), stepdown, Links { level, ..links });
                (p.top_z, p.clearance_z, p.retract_z) = (top, top + 10.0, Some(top + 1.0));
                // A small pocket: a few rings, so that the grid stays quick.
                let mut walls = round(9.0);
                if r > 2.0 {
                    (p.tool_diameter, p.stepover) = (10.0, 4.0);
                    walls = round(14.0);
                }
                let what = format!("{what}, r {r}, top {top}, stepdown {stepdown}, rest {rest}, {level:?}");
                if what.contains("over the limit") {
                    let e = pocket_v2(&p, &walls, &CornerRelief::default()).expect_err(&what).to_string();
                    assert!(e.contains("cannot enter by a helix of"), "{what}: {e}");
                    refused += 1;
                } else if too_long(&p) {
                    let e = pocket_v2(&p, &walls, &CornerRelief::default()).expect_err(&what).to_string();
                    assert!(e.contains("more half-turns than the kernel limit"), "{what}: {e}");
                    long += 1;
                } else {
                    check_laws(&what, &p, &walls);
                    planned += 1;
                }
            }
        }
    }
    assert_eq!((refused, planned + long), (6, 24), "r {r}");
    long
}

/// Only the finest pitches on the smallest helix are over the kernel's length.
#[test]
fn a_grid_of_jobs_on_a_helix_of_0_2_keeps_the_limits() {
    let long = grid(0.2);
    assert!((1..10).contains(&long), "{long}");
}

#[test]
fn a_grid_of_jobs_on_a_helix_of_0_9_keeps_the_limits() {
    assert_eq!(grid(0.9), 0);
}

#[test]
fn a_grid_of_jobs_on_a_helix_of_1_5_keeps_the_limits() {
    assert_eq!(grid(1.5), 0);
}

#[test]
fn a_grid_of_jobs_on_a_helix_of_4_5_keeps_the_limits() {
    assert_eq!(grid(4.5), 0);
}
