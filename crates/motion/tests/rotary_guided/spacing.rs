//! The spacing laws of Rotary Guided (#6461): the stepover is held
//! between neighbouring pushed-out ball centres at every station. On
//! a body of revolution that is the uniform division of the turn; on
//! a lobed rotor's flanks the offsets close up, and the swept-ball
//! proof holds over every move.

use super::parts::*;

/// A two-lobe rotor about world Z: lobe tips at radius 11, valleys at
/// 5, steep flanks between, the lobes wound one turn in `LEAD`.
const LEAD: f64 = 120.0;

fn lobe(v: f64, th: f64) -> f64 {
    let x = 2.0 * (th - TAU * v / LEAD);
    8.0 + 3.0 * (3.0 * x.cos()).tanh() / 3.0f64.tanh()
}

fn rotor() -> Vec<camcraft_motion::geometry::Triangle> {
    body(lobe, 0.0, 30.0, 10, 120)
}

#[test]
fn a_body_of_revolution_spaces_its_passes_uniformly() {
    let facets = body(|v, _| 8.0 + 0.05 * v, 0.0, 40.0, 10, 64);
    let tool = ball(4.0);
    let guide = helix(12.0, 50.0, 0.0, 40.0);
    let path = plan(&[guide], &facets, &params(&tool, Some(1.2))).expect("a revolution plans");
    assert!(says(&path, "evenly"), "{:?}", path.notes);
    let rs = runs(&path, 2.0);
    let n = rs.len();
    // Every neighbouring pair stands the same turn apart: 2 pi / n,
    // read at three stations (within the chord tolerance at R 10).
    for v in [2.0, 20.0, 38.0] {
        let th: Vec<f64> = rs.iter().map(|r| theta_at(r, v).expect("every pass reads the station")).collect();
        for k in 0..n {
            let d = (th[(k + 1) % n] - th[k]).rem_euclid(TAU);
            assert!((d - TAU / n as f64).abs() * 10.0 < 0.02, "gap {k} at station {v}: {d} vs {}", TAU / n as f64);
        }
    }
    // Read on the interior stations: at a pass's end the nearest point
    // of its neighbour is the neighbour's own end, not its normal foot.
    assert!(widest(&rs, 1.5, 38.5) <= 1.2 + 0.01);
}

#[test]
fn a_lobed_rotor_is_proved_and_holds_the_stepover_on_its_flanks() {
    let facets = rotor();
    let tool = ball(3.0);
    let step = 1.5;
    // The matched guide rides a lobe tip, off the model.
    let guide = curve(13.0, |v| TAU * v / LEAD, 0.0, 30.0, 120);
    let path = plan(&[guide], &facets, &params(&tool, Some(step))).expect("the rotor plans and is proved");
    no_gouge(&path, &facets, 1.5);
    no_swept_gouge(&path, &facets, 1.5);
    assert!(says(&path, "unevenly"), "{:?}", path.notes);
    let rs = runs(&path, 1.5);
    let n = rs.len();
    // The stepover holds between every neighbouring pair, flanks
    // included (the plain distance, not the kernel's): exact at the
    // kernel's stations, within the two passes' chord budgets (0.01
    // each) between them.
    let w = widest(&rs, 1.5, 28.5);
    assert!(w <= step + 0.025, "the passes stand {w} apart");
    // The developed step at the largest ball-centre radius (11 + r)
    // would spread on the flanks: there the kernel's offsets are
    // tighter than it, yet the passes stand nearly a stepover apart.
    let developed = step / 12.5;
    let th: Vec<f64> = rs.iter().map(|r| theta_at(r, 15.0).expect("station 15")).collect();
    let mut flank = false;
    for k in 0..n {
        let d = (th[(k + 1) % n] - th[k]).rem_euclid(TAU);
        let at = rs[k].iter().copied().find(|q| (q.z - 15.0).abs() < 0.5);
        let apart = at.map_or(0.0, |q| nearest(q, &rs[(k + 1) % n]));
        if d * 1.1 < developed && apart > 0.9 * step {
            flank = true;
        }
    }
    assert!(flank, "no flank closed the offsets below the developed step");
}
