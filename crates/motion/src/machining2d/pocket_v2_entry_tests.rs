//! #7794: the helix of each level of the V2 2D Pocket descends by the pitch
//! that the old planner reads for that level; a pre-drilled entry and each
//! other approach setting are refused by name. The app laws compare the
//! old planner (`view_prefs/planner_compare_pocket_entry.rs`).

use super::super::*;
use super::PREDRILLED;
use crate::cl::{Move, Toolpath};
use crate::geo2d::Loop as Ring;
use crate::links::Links;
use crate::machining2d::v2_links::APPROACH_SETTINGS;

const HELIX_R: f64 = 1.5;

/// A round pocket of radius 15, two levels of 2 mm, the Waterline.
fn params(links: Links) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: HELIX_R,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links,
    }
}

fn plan(links: Links) -> Result<Toolpath, GenError> {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(15.0 * a.cos(), 15.0 * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    pocket_v2(&params(links), &walls, &CornerRelief::default())
}

/// The sweep (radians) of an arc move; a closed arc is a whole turn.
fn sweep(m: &Move) -> f64 {
    let Some(arc) = &m.arc else { return 0.0 };
    let c = arc.center;
    let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
    let s = if arc.ccw { (a1 - a0).rem_euclid(std::f64::consts::TAU) } else { (a0 - a1).rem_euclid(std::f64::consts::TAU) };
    if s < 1e-9 { std::f64::consts::TAU } else { s }
}

/// The pitch (drop per turn, mm) of each helix of `path`: each run of
/// descending arcs.
fn pitches(path: &Toolpath) -> Vec<f64> {
    let (mut out, mut drop, mut turn) = (Vec::new(), 0.0, 0.0);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            drop += m.from.z - m.to.z;
            turn += sweep(m);
        } else if turn > 0.0 {
            out.push(drop / turn * std::f64::consts::TAU);
            (drop, turn) = (0.0, 0.0);
        }
    }
    if turn > 0.0 {
        out.push(drop / turn * std::f64::consts::TAU);
    }
    out
}

fn assert_pitches(path: &Toolpath, want: [f64; 2]) {
    let got = pitches(path);
    assert_eq!(got.len(), 2, "one helix for each level: {got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-4, "pitch {g}, want {w}: {got:?}");
    }
}

/// Each level's helix descends by the pitch that the old planner reads
/// there, capped as it caps it (whole turns over its drop of the level),
/// then fitted in whole turns to the V2 drop from the top plus the air.
/// Here the old planner drops 4 mm at the first level (from the plunge
/// height 2 over the top) and 2 mm at the second; V2 drops 2.5 and 4.5 mm.
#[test]
fn each_helix_descends_by_the_pitch_that_the_old_planner_reads() {
    let of_angle = |deg: f64| std::f64::consts::TAU * HELIX_R * deg.to_radians().tan();
    let base = Links::PLANAR;
    // No pitch: the V2 law, the ramp angle of the links.
    let plain = plan(base).expect("plans");
    assert_pitches(&plain, [of_angle(base.ramp_angle); 2]);
    // The entry's pitch 0.6: the old planner 4/7 and 2/4, V2 2.5/5 and 4.5/9.
    let pitched = Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(pitched).expect("plans"), [0.5, 0.5]);
    // The angle wins over the pitch: 5 degrees is 0.8246 a turn; the old
    // planner 4/5 and 2/3, V2 2.5/4 and 4.5/7.
    let angled = Links { approach: crate::approach::Approach { helix_angle: 5.0, helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(angled).expect("plans"), [0.625, 4.5 / 7.0]);
    // A Helix transition: the level after the first by its own pitch 0.8
    // (the old planner 2/3, V2 4.5/7).
    let transition = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..pitched };
    assert_pitches(&plan(transition).expect("plans"), [0.5, 4.5 / 7.0]);
    // A Helix transition of pitch 0: the old planner's own law, 2 r = 3 a
    // turn, not the entry's pitch (the old planner 2/1, V2 4.5/3).
    let own_law = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.0, ..pitched };
    assert_pitches(&plan(own_law).expect("plans"), [0.5, 1.5]);
    // With no pitch anywhere a Helix transition keeps the V2 law.
    let bare = Links { transition: Some(Entry3D::Helix), ..base };
    assert_pitches(&plan(bare).expect("plans"), [of_angle(base.ramp_angle); 2]);
    // With no transition the old planner does not read the transition's
    // pitch: nor does V2.
    assert_eq!(plan(Links { helix_pitch: 0.8, ..base }).expect("plans"), plain);
}

/// One helix: its start Z, its end Z, its turns.
type Helix = (f64, f64, f64);

/// The helix of each descending run of arcs.
fn helices(path: &Toolpath) -> Vec<Helix> {
    let (mut out, mut run): (Vec<Helix>, Option<Helix>) = (Vec::new(), None);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            let (top, _, turns) = run.unwrap_or((m.from.z, 0.0, 0.0));
            run = Some((top, m.to.z, turns + sweep(m) / std::f64::consts::TAU));
        } else if let Some(h) = run.take() {
            out.push(h);
        }
    }
    out.extend(run);
    out
}

/// A steep pitch or angle is capped as the old planner caps it: each V2
/// helix takes at least one whole turn, starts at the top plus the air and
/// never over the clearance plane, and is never steeper than the old
/// planner's helix of the same level. Before, 89 degrees started the helix
/// 255 mm over the clearance plane and cut the level in 0.005 of a turn.
#[test]
fn a_steep_pitch_is_capped_at_the_old_planners_whole_turn() {
    let base = Links::PLANAR;
    let a = |helix_pitch: f64, helix_angle: f64| crate::approach::Approach { helix_pitch, helix_angle, ..base.approach };
    let cases = [
        ("angle 89", Links { approach: a(0.0, 89.0), ..base }),
        ("angle 45", Links { approach: a(0.0, 45.0), ..base }),
        ("pitch 500", Links { approach: a(500.0, 0.0), ..base }),
        ("pitch 20", Links { approach: a(20.0, 0.0), ..base }),
        ("pitch 3", Links { approach: a(3.0, 0.0), ..base }),
        ("transition 50", Links { approach: a(2.0, 0.0), transition: Some(Entry3D::Helix), helix_pitch: 50.0, ..base }),
    ];
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|t| Point2::new(15.0 * t.cos(), 15.0 * t.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    for (what, links) in cases {
        let p = params(links);
        let new = pocket_v2(&p, &walls, &CornerRelief::default()).expect(what);
        let old = crate::machining2d::pocket(&walls, &p).expect(what);
        let top = new.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
        assert!(top <= p.clearance_z + 1e-9, "{what}: a move at Z{top}, over the clearance plane Z{}", p.clearance_z);
        let (got, was) = (helices(&new), pitches(&old));
        assert_eq!(got.len(), 2, "{what}: one helix for each level: {got:?}");
        assert_eq!(was.len(), 2, "{what}: the old planner, one helix for each level: {was:?}");
        for ((from, to, turns), v1) in got.iter().zip(&was) {
            assert!((from - (p.top_z + 0.5)).abs() < 1e-9, "{what}: the helix starts at Z{from}, not the top plus the air");
            assert!(*turns >= 1.0 - 1e-9, "{what}: {turns} turns, under one whole turn");
            let pitch = (from - to) / turns;
            assert!(pitch <= v1 * (1.0 + 1e-9), "{what}: {pitch} a turn, steeper than the old planner's {v1}: {got:?}");
        }
    }
}

#[test]
fn a_pre_drilled_entry_and_each_other_approach_setting_are_refused_by_name() {
    let base = Links::PLANAR;
    let drilled = Links { approach: crate::approach::Approach { predrilled: true, ..base.approach }, ..base };
    let e = plan(drilled).expect_err("a pre-drilled entry").to_string();
    assert!(e.contains(PREDRILLED), "{e}");
    assert!(!pocket_v2_settings(&params(drilled), &CornerRelief::default()));
    // Only the two helix settings are planned: the sense of the helix is not.
    let cw = Links { approach: crate::approach::Approach { helix_cw: true, helix_pitch: 0.6, ..base.approach }, ..base };
    let e = plan(cw).expect_err("a clockwise helix").to_string();
    assert!(e.contains(APPROACH_SETTINGS), "{e}");
    assert!(pocket_v2_settings(&params(Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base }), &CornerRelief::default()));
}

/// The kernel makes whole half-turns of the fitted pitch, rounded up from
/// the drop: over a grid of radii, levels and pitches each helix comes out
/// at exactly the whole turns of the fit, so it starts at the top plus the
/// air and not half a turn over it (`FIT`).
#[test]
fn the_fitted_pitch_gives_the_kernel_whole_turns_from_the_top_plus_the_air() {
    use camcraft_pathkernel::entry::ExactHelix;
    let mut over = Vec::new();
    for r in [0.3, 0.45, 0.9, 1.35, 1.5, 2.25, 2.7, 4.5] {
        for (top, air, stepdown) in [(0.0, 0.5, 2.0), (8.0, 0.5, 2.5), (0.0, 0.5, 1.0), (0.0, 0.5, 3.0), (12.7, 0.3, 0.7), (0.0, 0.1, 1.3)] {
            for pitch in [0.05, 0.1, 0.3, 0.6, 0.7, 1.0, 1.1, 2.0, 2.5, 3.0, 5.0, 7.0, 20.0, 500.0] {
                let mut prev = None;
                for k in 1..=8 {
                    let z = top - stepdown * f64::from(k);
                    let mut p = params(Links { approach: crate::approach::Approach { helix_pitch: pitch, ..Links::PLANAR.approach }, ..Links::PLANAR });
                    (p.top_z, p.bottom_z, p.clearance_z, p.helix_radius) = (top, top - 8.0 * stepdown, top + 10.0, r);
                    let angle = super::helix_angle(&p, prev, z, air);
                    let start = (top - z) + air;
                    let h = ExactHelix::new(camcraft_pathkernel::Point2::new(0.0, 0.0), r, angle, 0.0, start, 0.0, true).expect("helix");
                    if h.start_depth() > start + 1e-9 {
                        over.push((r, top, stepdown, pitch, k, h.start_depth() - start));
                    }
                    prev = Some(z);
                }
            }
        }
    }
    assert!(over.is_empty(), "{} helices start over the top plus the air: {:?}", over.len(), &over[..over.len().min(6)]);
}
