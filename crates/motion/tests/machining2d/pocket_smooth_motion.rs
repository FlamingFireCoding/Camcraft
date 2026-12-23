//! #8273: smooth motion on a 2D Pocket - the reported pocket (44 x 36
//! with R5 corners, 8 deep) on a Centroid control ran unevenly at two
//! places. Part 1: the closing ring of a Zigzag (and Auto) pocket walks
//! its round corners as G1 chords of 0.09 mm; it gets the arc fit of an
//! Offset ring. Part 2: the helix entry ends at an angle to the first cut
//! (up to 167 deg); the centre that ends the orbit tangent to the first
//! cut is tried first, the fixed eight directions stay the fallback.
//! Gate map: covers camcraft_motion::machining2d (pocket_emit,
//! descent_helix).
//! Provenance: our own regression from the #8273 report; no vendor
//! material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{pocket, PocketParams, PocketStrategy};
use camcraft_motion::verify::{verify, Mode, ToolGeom, VerifyContext, Warning};

/// The reported pocket: 44 x 36 about the origin, corners R5, each
/// quarter tessellated as an imported model's edge loop is (24 chords).
fn rounded_pocket() -> Region {
    let (hx, hy, r) = (22.0_f64, 18.0_f64, 5.0_f64);
    let mut pts = Vec::new();
    for (cx, cy, a0) in [(hx - r, -hy + r, -90.0_f64), (hx - r, hy - r, 0.0), (-hx + r, hy - r, 90.0), (-hx + r, -hy + r, 180.0)] {
        for k in 0..=24 {
            let a = (a0 + 90.0 * f64::from(k) / 24.0).to_radians();
            pts.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn params(strategy: PocketStrategy, tool: f64, helix_r: f64) -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: Links::PLANAR,
        tool_diameter: tool,
        stepover: tool * 0.4,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: helix_r,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
    }
}

fn generate(strategy: PocketStrategy, tool: f64, helix_r: f64) -> Toolpath {
    pocket(&rounded_pocket(), &params(strategy, tool, helix_r)).expect("the reported pocket generates")
}

/// Verify of a D6 path on the reported pocket.
fn check(t: &Toolpath) -> Vec<Warning> {
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 3.0,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let region = rounded_pocket();
    let cx = VerifyContext {
        region: &region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: 5.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(t, &cx)
}

fn planar_feed(m: &Move) -> bool {
    m.kind != MoveKind::Rapid && (m.from.z - m.to.z).abs() <= 1e-9
}

/// The planar G1 feed moves shorter than `len` mm.
fn short_lines(t: &Toolpath, len: f64) -> usize {
    t.moves
        .iter()
        .filter(|m| planar_feed(m) && m.arc.is_none())
        .filter(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < len)
        .count()
}

fn unit(x: f64, y: f64) -> Option<(f64, f64)> {
    let l = x.hypot(y);
    (l > 1e-9).then(|| (x / l, y / l))
}

/// XY travel direction at the start (`end = false`) or end of a move.
fn dir(m: &Move, end: bool) -> Option<(f64, f64)> {
    match &m.arc {
        Some(a) => {
            let p = if end { m.to } else { m.from };
            let (rx, ry) = (p.x - a.center.x, p.y - a.center.y);
            if a.ccw { unit(-ry, rx) } else { unit(ry, -rx) }
        }
        None => unit(m.to.x - m.from.x, m.to.y - m.from.y),
    }
}

/// The first helix (the first run of descending arcs): the XY turn,
/// degrees, from its end to the first move after it, and whether it
/// closes on the cut itself (the next move is a planar cut, not a link).
fn helix_end(t: &Toolpath) -> (f64, bool) {
    let down = |m: &Move| m.arc.is_some() && m.to.z < m.from.z - 1e-9;
    let first = t.moves.iter().position(down).expect("a helix entry");
    let last = first + t.moves[first..].iter().take_while(|m| down(m)).count() - 1;
    let a = dir(&t.moves[last], true).expect("helix end tangent");
    let mut after = t.moves[last + 1..].iter().filter(|m| dir(m, false).is_some());
    let next = after.next().expect("a move after the helix");
    let b = dir(next, false).expect("first cut direction");
    // A dive link runs back along the pass to its start (`along_pass`), so
    // the pass then leaves the link's end the other way (over 135 deg).
    let link = after.next().is_some_and(|m2| {
        let (o, c) = (dir(next, true).unwrap_or(b), dir(m2, false).unwrap_or(b));
        (o.0 * c.0 + o.1 * c.1) < -(135.0_f64.to_radians().cos().abs())
    });
    ((a.0 * b.0 + a.1 * b.1).clamp(-1.0, 1.0).acos().to_degrees(), !link)
}

#[test]
fn the_zigzag_and_auto_closing_ring_cuts_its_round_corners_as_arcs() {
    for strategy in [PocketStrategy::Auto, PocketStrategy::Zigzag] {
        let t = generate(strategy, 6.0, 1.2);
        let short = short_lines(&t, 0.5);
        eprintln!("#8273 part 1 {strategy:?}: {short} planar G1 under 0.5 mm");
        for z in [-2.0, -4.0, -6.0, -8.0] {
            let arcs = t.moves.iter().filter(|m| planar_feed(m) && m.arc.is_some() && (m.to.z - z).abs() < 1e-6).count();
            eprintln!("#8273 part 1 {strategy:?} Z{z}: {arcs} planar arcs");
            // Eight fitted arcs a level (two in each R2 corner); the crossing
            // law (#2240) may keep one as chords, and says so in a note.
            assert!(arcs >= 7, "{strategy:?} Z{z}: {arcs} planar arcs - the closing ring's round corners walk as chords");
        }
        // 384 on main before the fix: every corner vertex a G1 of 0.09-0.18 mm.
        assert!(short <= 64, "{strategy:?}: {short} planar G1 moves under 0.5 mm");
        // The arcs keep the crossing law (#2240): on this pocket it holds one
        // corner arc a level as chords and names it; and the gouge verdict.
        assert!(
            t.notes.iter().any(|n| n.starts_with("arc output:") && n.contains("1 would cross another feed")),
            "{strategy:?}: the crossing law does not run on the fitted ring: {:?}",
            t.notes
        );
        let warnings = check(&t);
        assert!(warnings.is_empty(), "{strategy:?}: Verify is not clean: {warnings:?}");
    }
}

/// Where the centre that ends the orbit tangent to the first cut has the
/// orbit's room, the helix takes it: each Offset ring start of the
/// reported pocket (180 deg in XY on main for the counter-clockwise orbit;
/// the issue reads 163 and 164 deg with the helix pitch), in
/// either cut direction and either orbit direction. A row start on the
/// wall has room on one side only; there the orbit direction (the helix
/// setting) decides the end, and the eight fixed directions stay the
/// fallback - those cases are printed, not pinned (see the decision).
#[test]
fn the_helix_ends_tangent_to_the_first_cut_where_that_centre_has_room() {
    let mut bad = Vec::new();
    let mut pinned = 0;
    for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Auto, PocketStrategy::Zigzag] {
        for (tool, r) in [(6.0, 1.2), (6.0, 2.5), (10.0, 2.0)] {
            for (climb, cw) in [(true, false), (false, false), (true, true)] {
                let mut p = params(strategy, tool, r);
                p.climb = climb;
                p.links.approach.helix_cw = cw;
                let t = pocket(&rounded_pocket(), &p).expect("the reported pocket generates");
                let (turn, on_cut) = helix_end(&t);
                eprintln!("#8273 part 2 {strategy:?} D{tool} R{r} climb {climb} cw {cw}: turn {turn:.1} deg, closes on the cut {on_cut}");
                // The reported default: Auto, D6, helix R1.2, climb, counter-clockwise.
                let room = strategy == PocketStrategy::OffsetRings || (tool == 6.0 && r == 1.2 && climb && !cw);
                if room {
                    pinned += 1;
                    if turn > 1.0 || !on_cut {
                        bad.push(format!("{strategy:?} D{tool} R{r} climb {climb} cw {cw}: {turn:.1} deg, on the cut {on_cut}"));
                    }
                }
            }
        }
    }
    assert_eq!(pinned, 11);
    assert!(bad.is_empty(), "the helix does not end tangent to the first cut: {bad:?}");
}
