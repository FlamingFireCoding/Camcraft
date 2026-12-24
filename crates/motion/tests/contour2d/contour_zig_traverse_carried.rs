//! #8647 pins (the loss #8425 brought): on the bore side, where
//! the zig-zag or the fed stand-in takes a lower level instead of the
//! straight chord, no chord cuts the core away, so it stands at the
//! carried stock's top. No rapid may cross it under that top: not the
//! traverse to the lead-in's start of the zig-zag or of the stand-in, and
//! not a tabbed level's below them. Each pin reads every move on a height
//! grid of the stock that starts at the carried top (a feed's disc lowers
//! it): the deepest stock that a rapid meets, and the deepest axial
//! engagement of a feed or a plunge.
//! Provenance: our own height-grid reading of the path; the inputs are
//! cases of a seeded probe of the issue's class; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const PITCH: f64 = 0.2;
const INSET: f64 = 0.05;
/// How deep a rapid may graze the grid (its cells sit on a 0.2 mm pitch).
const RAPID_SLACK: f64 = 0.02;

struct Grid {
    lo: f64,
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new(lo: f64, hi: f64, top: f64) -> Self {
        let n = ((hi - lo) / PITCH).ceil() as usize + 1;
        Self { lo, n, h: vec![top; n * n] }
    }

    fn disc(&self, c: Point2, r: f64) -> Vec<usize> {
        let idx = |v: f64| ((v - self.lo) / PITCH).round().clamp(0.0, (self.n - 1) as f64) as usize;
        let mut out = Vec::new();
        for j in idx(c.y - r)..=idx(c.y + r) {
            for i in idx(c.x - r)..=idx(c.x + r) {
                let (x, y) = (self.lo + i as f64 * PITCH, self.lo + j as f64 * PITCH);
                if (x - c.x).hypot(y - c.y) <= r {
                    out.push(j * self.n + i);
                }
            }
        }
        out
    }

    fn meet(&mut self, c: Point2, z: f64, r: f64, cut: bool) -> f64 {
        let deep = self.disc(c, r - INSET).iter().map(|&k| self.h[k] - z).fold(0.0_f64, f64::max);
        if cut {
            for k in self.disc(c, r) {
                self.h[k] = self.h[k].min(z);
            }
        }
        deep
    }
}

/// `(deepest feed or plunge engagement, deepest stock a rapid meets, that rapid's index)`.
fn read(tp: &Toolpath, r: f64, half: f64, top: f64) -> (f64, f64, usize) {
    let mut g = Grid::new(-half, half, top);
    let (mut feed, mut rapid, mut at) = (0.0_f64, 0.0_f64, usize::MAX);
    for (i, m) in tp.moves.iter().enumerate() {
        let is_rapid = m.kind == MoveKind::Rapid;
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let d = g.meet(c, a.z + (b.z - a.z) * t, r, !is_rapid);
                if is_rapid {
                    if d > rapid {
                        (rapid, at) = (d, i);
                    }
                } else {
                    feed = feed.max(d);
                }
            }
        }
    }
    (feed, rapid, at)
}

fn square(h: f64) -> Region {
    let pts = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(pts.to_vec()).expect("loop")]).expect("region")
}

fn circle(r: f64) -> Region {
    let pts = (0..64)
        .map(|k| {
            let t = f64::from(k) / 64.0 * std::f64::consts::TAU;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// A slot of half length `h` and radius `w` (a stadium along X).
fn slot(h: f64, w: f64) -> Region {
    let mut v = Vec::new();
    for (cx, a0) in [(h, -std::f64::consts::FRAC_PI_2), (-h, std::f64::consts::FRAC_PI_2)] {
        for i in 0..=16 {
            let a = a0 + std::f64::consts::PI * f64::from(i) / 16.0;
            v.push(Point2::new(cx + w * a.cos(), w * a.sin()));
        }
    }
    Region::new(vec![Loop::new(v).expect("loop")]).expect("region")
}

/// The highest rapid under the clearance plane after the first cut (the
/// first descent comes down from clearance): `(its Z, its index)`.
fn highest_rapid(tp: &Toolpath, clearance: f64) -> (f64, usize) {
    let mut out = (f64::NEG_INFINITY, usize::MAX);
    let cut = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(tp.moves.len());
    for (i, m) in tp.moves.iter().enumerate().skip(cut) {
        if m.kind == MoveKind::Rapid && m.to.z < clearance - 1e-9 && m.to.z > out.0 {
            out = (m.to.z, i);
        }
    }
    out
}

/// The probe's inside contour: carried stock, a Retract level link and a
/// Ramp transition at `ramp_angle`.
struct Case {
    tool: f64,
    top: f64,
    step: f64,
    depth: f64,
    material: f64,
    retract: f64,
    clearance: f64,
    entry: Entry3D,
    ramp_angle: f64,
    ramp_max_len: f64,
    plunge_height: f64,
    overlap: f64,
    lead: Lead,
    tabs: bool,
    stock_to_leave: f64,
    helix_radius: f64,
    pass: Link,
}

impl Case {
    fn params(&self) -> ContourParams {
        let mut links = Links { level: Link::Retract, pass: self.pass, ..Links::PLANAR };
        links.transition = Some(Entry3D::Ramp);
        links.ramp_angle = self.ramp_angle;
        let a = &mut links.approach;
        a.center_cutting = true;
        a.material_top = Some(self.material);
        a.ramp_max_len = self.ramp_max_len;
        a.plunge_height = self.plunge_height;
        a.overlap = self.overlap;
        ContourParams {
            tool_diameter: self.tool,
            stock_to_leave: self.stock_to_leave,
            clearance_z: self.clearance,
            retract_z: self.retract,
            top_z: self.top,
            bottom_z: self.top - self.depth,
            stepdown: self.step,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            side: Side::Inside,
            lead: self.lead,
            tolerance: 0.01,
            tab_count: if self.tabs { 2 } else { 0 },
            tab_width: 4.0,
            tab_height: 1.0f64.min(self.depth * 0.5),
            entry: self.entry,
            helix_radius: self.helix_radius,
            blend_turns: false,
            blend_radius: None,
            links,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        }
    }
}

/// A square bore, D2, transition 25 deg, the retract plane 7.7 mm under
/// the carried top. Each lower level's chord meets the core, so the fed
/// stand-in and the zig-zag on the lead-in take it; their traverse from
/// the ring's end to the lead-in's start crossed the core at the retract
/// plane, 7.72 mm into the carried stock.
#[test]
fn the_zig_zag_traverse_never_crosses_the_carried_core() {
    let c = Case {
        tool: 2.0,
        top: 28.24176356526127,
        step: 1.3809737592075289,
        depth: 4.719401705240623,
        material: 36.2080492407296,
        retract: 28.487760259345794,
        clearance: 39.267455886327724,
        entry: Entry3D::Ramp,
        ramp_angle: 25.0,
        ramp_max_len: 0.0,
        plunge_height: 1.0,
        overlap: 1.0,
        lead: Lead::Arc { radius: 2.493666672923686 },
        tabs: false,
        stock_to_leave: 0.5,
        helix_radius: 2.6140604899467768,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&square(20.224321714865503), &p).expect("the contour posts");
    let (feed, rapid, at) = read(&tp, c.tool / 2.0, 40.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
    // #8398 holds: no lower level feeds across the core (the first level's
    // ring meets the carried stock over the top of the cut, 9.35 mm).
    assert!(feed <= 9.4, "a feed engages {feed:.3} mm");
}

/// A tabbed circle bore, D6: the untabbed levels zig-zag on the lead-in,
/// so the core still stands at the carried top when the tabbed levels
/// come. Their axial dive at the lead-in's start traversed to it at the
/// retract plane, 5.39 mm into that stock.
#[test]
fn a_tabbed_level_after_a_zig_zag_traverses_over_the_carried_core() {
    let c = Case {
        tool: 6.0,
        top: 19.62722897999772,
        step: 1.6279199520092447,
        depth: 3.2496102512401968,
        material: 26.159148669415213,
        retract: 20.770506852615082,
        clearance: 33.98219037479269,
        entry: Entry3D::Ramp,
        ramp_angle: 15.0,
        ramp_max_len: 26.771216929039383,
        plunge_height: 1.0,
        overlap: 3.0,
        lead: Lead::Tangential { radius: 2.7217506145878216 },
        tabs: true,
        stock_to_leave: 0.5,
        helix_radius: 1.6249748354285352,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&circle(15.589288079139779), &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}

/// A tabbed circle bore, D6, Plunge entry, transition 15 deg: the whole
/// levels zig-zag on the lead-in, so no chord opens the core. Under #8425
/// alone the tabbed level's lead-out arc left the ring into that core and
/// fed 15.19 mm deep (the parent's worst: 3.69). #8369 drops a tabbed
/// level's lead-out under whole levels, named: the tool lifts off the wall.
#[test]
fn a_tabbed_lead_out_never_feeds_into_the_core_a_zig_zag_left() {
    let c = Case {
        tool: 6.0,
        top: 15.444583260444142,
        step: 0.9271937720706017,
        depth: 14.242160021611532,
        material: 16.724778071409023,
        retract: 20.664950033897167,
        clearance: 26.123197199566473,
        entry: Entry3D::Plunge,
        ramp_angle: 15.0,
        ramp_max_len: 0.0,
        plunge_height: 0.5,
        overlap: 1.0,
        lead: Lead::Arc { radius: 1.7007605274406916 },
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 0.6087195483955716,
        pass: Link::Clearance,
    };
    let p = c.params();
    let tp = contour(&circle(9.983970076021496), &p).expect("the contour posts");
    let (feed, rapid, at) = read(&tp, c.tool / 2.0, 25.0, c.material);
    assert!(feed <= 3.7, "a feed engages {feed:.3} mm (the parent's worst: 3.69)");
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
    assert!(tp.notes.iter().any(|n| n.starts_with("tabs: the tabbed levels have no lead-out")), "the tabbed lead-out is dropped by name: {:?}", tp.notes);
}

/// A slot, D8, transition 45 deg, the retract plane 5.7 mm under the
/// carried top: the lifted zig-zag on the lead-in takes each lower level
/// (no stand-in), and its traverse from the ring's end crossed the core at
/// the retract plane, 5.72 mm into the carried stock.
#[test]
fn the_lifted_zig_zag_traverses_over_the_carried_core() {
    let c = Case {
        tool: 8.0,
        top: 15.431968187008525,
        step: 3.033415236614232,
        depth: 12.455542906890441,
        material: 22.11605856427569,
        retract: 16.395771302897447,
        clearance: 27.460274853749482,
        entry: Entry3D::Ramp,
        ramp_angle: 45.0,
        ramp_max_len: 0.0,
        plunge_height: 3.0,
        overlap: 3.0,
        lead: Lead::Perpendicular { length: 2.68766667568668 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 0.9715707285781029,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&slot(8.206277993057833, 9.221530946088599), &p).expect("the contour posts");
    assert!(!tp.notes.iter().any(|n| n.contains("fed straight down to the level above")), "no stand-in: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}

/// The rise is only where the zig-zag or the stand-in takes a level. A
/// lower level that keeps its straight chord (a square, the retract plane
/// 2.9 mm under the carried top) never rises over the retract plane: its
/// chord cuts the core it crosses.
#[test]
fn no_rise_where_the_chord_stands() {
    let chord = Case {
        tool: 6.0,
        top: 38.17232705359502,
        step: 3.8642738820161333,
        depth: 4.676815790456685,
        material: 42.388604057755835,
        retract: 39.48359077745186,
        clearance: 47.35496367997679,
        entry: Entry3D::Ramp,
        ramp_angle: 25.0,
        ramp_max_len: 0.0,
        plunge_height: 0.5,
        overlap: 0.0,
        lead: Lead::Linear { length: 3.525294902931423 },
        tabs: false,
        stock_to_leave: 0.5,
        helix_radius: 1.5386204761876194,
        pass: Link::Retract,
    };
    let p = chord.params();
    let tp = contour(&square(18.992329434070736), &p).expect("the contour posts");
    let fed_chord = tp.moves.windows(2).skip(2).any(|w| {
        w[0].kind == MoveKind::Rapid && w[1].kind == MoveKind::Feed && w[1].arc.is_none() && w[1].from.z > w[1].to.z + 0.05 && (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y) > 1.0
    });
    assert!(fed_chord, "a lower level keeps its straight chord");
    let (z, at) = highest_rapid(&tp, chord.clearance);
    assert!(z <= chord.retract + 1e-9, "a rapid reaches Z {z:.3} over the retract plane at move {at}");
}



/// A square bore of half side `h` with a round island of radius `r` at
/// `(cx, cy)` (the probe's `island1`: 72 points, clockwise).
fn island(h: f64, r: f64, cx: f64, cy: f64) -> Region {
    let outer = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let hole = (0..72)
        .rev()
        .map(|k| {
            let t = f64::from(k) / 72.0 * std::f64::consts::TAU;
            Point2::new(cx + r * t.cos(), cy + r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(outer).expect("outer"), Loop::new(hole).expect("island")]).expect("region")
}

/// The deepest stock each move meets (rapids) or engages (feeds), by index.
fn per_move(tp: &Toolpath, r: f64, half: f64, top: f64) -> Vec<f64> {
    let mut g = Grid::new(-half, half, top);
    tp.moves
        .iter()
        .map(|m| {
            let is_rapid = m.kind == MoveKind::Rapid;
            let mut deep = 0.0_f64;
            for (a, b) in m.segments3(0.01) {
                let steps = ((b.x - a.x).hypot(b.y - a.y) / PITCH).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    let t = s as f64 / steps as f64;
                    let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    deep = deep.max(g.meet(c, a.z + (b.z - a.z) * t, r, !is_rapid));
                }
            }
            deep
        })
        .collect()
}

/// The horizontal rapids under clearance that end over `to` (within
/// 1 um): `(index, Z)` of each, after the first cut.
fn traverses_to(tp: &Toolpath, to: Point2, clearance: f64) -> Vec<(usize, f64)> {
    let cut = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid).unwrap_or(tp.moves.len());
    tp.moves
        .iter()
        .enumerate()
        .skip(cut)
        .filter(|(_, m)| {
            m.kind == MoveKind::Rapid
                && (m.to.z - m.from.z).abs() < 1e-9
                && m.to.z < clearance - 1e-9
                && (m.to.x - to.x).hypot(m.to.y - to.y) < 1e-3
                && (m.from.x - to.x).hypot(m.from.y - to.y) > 1e-3
        })
        .map(|(i, m)| (i, m.to.z))
        .collect()
}

/// The probe's focused case 2102: an island bore, D3, Ramp entry, Ramp
/// transition at 8 deg, a Clearance level link and a Retract pass link
/// 7.54 mm under the carried top. Each level cuts the outer ring, then
/// the island's: the zig-zag (not a chord) takes the levels, so the core
/// between the rings stands at the carried top, and the ring-to-ring
/// traverse crossed it at the retract plane, 7.54 mm deep.
fn ring_to_ring_case(plunge_height: f64, retract: f64) -> (ContourParams, Region) {
    let c = Case {
        tool: 3.0,
        top: 10.233658985223265,
        step: 1.6817901884123372,
        depth: 10.233658985223265 - 7.31146611467251,
        material: 18.229713319636794,
        retract,
        clearance: 25.87205900017871,
        entry: Entry3D::Ramp,
        ramp_angle: 8.0,
        ramp_max_len: 0.0,
        plunge_height,
        overlap: 0.0,
        lead: Lead::None,
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.466873670339488,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.links.level = Link::Clearance;
    p.climb = false;
    (p, island(20.940790812883648, 6.36690140446492, 0.6995531625773035, -0.7598630933486139))
}

/// The island ring's lead-in start in [`ring_to_ring_case`].
const ISLAND_START: (f64, f64) = (0.634, -8.625);

fn island_traverses(tp: &Toolpath, clearance: f64) -> Vec<(usize, f64)> {
    let near = |m: &camcraft_motion::cl::Move| (m.to.x - ISLAND_START.0).hypot(m.to.y - ISLAND_START.1) < 5e-3;
    let at = tp.moves.iter().find(|m| m.kind == MoveKind::Rapid && near(m)).map(|m| Point2::new(m.to.x, m.to.y)).expect("a rapid to the island's lead-in");
    traverses_to(tp, at, clearance)
}

#[test]
fn a_ring_after_another_crosses_over_the_carried_core() {
    let (p, region) = ring_to_ring_case(0.5, 10.69295115577115);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    let deep = per_move(&tp, p.tool_diameter / 2.0, 35.0, material);
    let crossings = island_traverses(&tp, p.clearance_z);
    assert!(crossings.len() >= 2, "each level crosses to the island ring: {crossings:?}");
    for &(i, z) in &crossings {
        // The plane is the carried top plus the plunge height, exactly
        // (under clearance here): not the bare top, not the retract plane.
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not the carried top plus the plunge height");
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
    }
    let (i, worst) = deep.iter().enumerate().filter(|(i, _)| tp.moves[*i].kind == MoveKind::Rapid).fold((0, 0.0_f64), |a, (i, &d)| if d > a.1 { (i, d) } else { a });
    assert!(worst <= RAPID_SLACK, "a rapid meets {worst:.3} mm of carried stock at move {i}: {:?}", tp.moves[i]);
}

/// The same island bore with a plunge height that puts the crossing over
/// clearance: it crosses at the clearance plane, never above it.
#[test]
fn a_ring_after_another_crosses_no_higher_than_clearance() {
    let (p, region) = ring_to_ring_case(10.0, 10.69295115577115);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    assert!(material + 10.0 > p.clearance_z, "the case's top plus the plunge height stands over clearance");
    let at = tp.moves.iter().find(|m| m.kind == MoveKind::Rapid && (m.to.x - ISLAND_START.0).hypot(m.to.y - ISLAND_START.1) < 5e-3).expect("a rapid to the island's lead-in");
    let crossings: Vec<_> = tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - at.to.x).hypot(m.to.y - at.to.y) < 1e-3 && (m.from.x - at.to.x).hypot(m.from.y - at.to.y) > 1e-3).collect();
    assert!(crossings.len() >= 2, "each level crosses to the island ring");
    for m in crossings {
        assert!((m.from.z - p.clearance_z).abs() < 1e-9 && (m.to.z - p.clearance_z).abs() < 1e-9, "crosses at clearance, not {:?}", m);
    }
}

/// The same island bore with its retract plane 0.1 mm under the carried
/// top: the crossing plane (the top plus 0.5 mm) stands only 0.6 mm over
/// it, and the traverse still rises there.
#[test]
fn a_ring_after_another_rises_even_just_under_the_plane() {
    let (p, region) = ring_to_ring_case(0.5, 18.129713319636794);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    let deep = per_move(&tp, p.tool_diameter / 2.0, 35.0, material);
    let crossings = island_traverses(&tp, p.clearance_z);
    assert!(!crossings.is_empty(), "the levels cross to the island ring");
    for (i, z) in crossings {
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}");
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
    }
}

/// The probe's case 5164: an island bore, D3, Ramp entry under a Helix
/// transition, 3 tabs, Retract links 4.59 mm under the carried top. The
/// first level enters the island ring by the Ramp entry (a ring after
/// another one takes the entry), and its zig-zag leaves the core
/// standing; the tabbed levels below dive at the island's lead-in. Both
/// traverses cross over the core (the parent crossed it at the retract
/// plane, 4.59 mm deep). The level link's traverse from the island ring
/// to the outer ring's helix still runs at the retract plane: as in the
/// parent, a follow-up.
#[test]
fn a_ramp_entry_under_a_helix_transition_crosses_over_the_carried_core() {
    let c = Case {
        tool: 3.0,
        top: 9.560706255178724,
        step: 3.9369402338769057,
        depth: 9.560706255178724 + 3.2182236982497656,
        material: 14.732535170495868,
        retract: 10.138118697188654,
        clearance: 24.41167890916025,
        entry: Entry3D::Ramp,
        ramp_angle: 30.0,
        ramp_max_len: 0.0,
        plunge_height: 1.0,
        overlap: 0.0,
        lead: Lead::Linear { length: 2.398267219553124 },
        tabs: true,
        stock_to_leave: 1.0,
        helix_radius: 1.9546720118492646,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.links.transition = Some(Entry3D::Helix);
    p.links.approach.ramp_to_depth = true;
    p.climb = false;
    p.tab_count = 3;
    p.tab_width = 5.06824070840033;
    p.tab_height = 1.056687515836809;
    let region = island(18.992826593816318, 5.200718277805352, -0.49059884369830353, -1.8383239598684264);
    let tp = contour(&region, &p).expect("the contour posts");
    let deep = per_move(&tp, c.tool / 2.0, 35.0, c.material);
    let mut seen = 0;
    for to in [Point2::new(-2.998, -9.503), Point2::new(-0.935, -16.493)] {
        let snap = tp.moves.iter().find(|m| (m.to.x - to.x).hypot(m.to.y - to.y) < 5e-3).map(|m| Point2::new(m.to.x, m.to.y)).expect("the island's lead-in or tabbed dive");
        for (i, z) in traverses_to(&tp, snap, c.clearance) {
            assert!((z - (c.material + 1.0)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not over the core");
            assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
            seen += 1;
        }
    }
    assert!(seen >= 3, "the first level's ring-to-ring traverse and the tabbed levels' are read ({seen})");
}

/// The lifted zig-zag's slot ([`the_lifted_zig_zag_traverses_over_the_carried_core`])
/// at a plunge height `ph` and a retract plane `retract`: every rapid's
/// depth into the carried stock, and the Z of each traverse that ends on
/// the lead-in's start of a lower level.
fn lifted_slot(ph: f64, retract: f64) -> (Vec<(usize, f64)>, f64, usize, f64) {
    let c = Case {
        tool: 8.0,
        top: 15.431968187008525,
        step: 3.033415236614232,
        depth: 12.455542906890441,
        material: 22.11605856427569,
        retract,
        clearance: 27.460274853749482,
        entry: Entry3D::Ramp,
        ramp_angle: 45.0,
        ramp_max_len: 0.0,
        plunge_height: ph,
        overlap: 3.0,
        lead: Lead::Perpendicular { length: 2.68766667568668 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 0.9715707285781029,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&slot(8.206277993057833, 9.221530946088599), &p).expect("the contour posts");
    assert!(!tp.notes.iter().any(|n| n.contains("fed straight down to the level above")), "no stand-in: {:?}", tp.notes);
    // The lead-in's start: where the first descent comes down.
    let first = tp.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a cut");
    let start = Point2::new(first.from.x, first.from.y);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    (traverses_to(&tp, start, c.clearance), rapid, at, c.material)
}

/// The lifted zig-zag crosses at the carried top plus the plunge height,
/// exactly: not at the bare top (which a rapid only grazes).
#[test]
fn the_lifted_zig_zag_crosses_at_the_top_plus_the_plunge_height() {
    let (crossings, rapid, at, material) = lifted_slot(3.0, 16.395771302897447);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 3.0)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not the carried top plus the plunge height");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The same slot with the retract plane 0.3 mm under the carried top and
/// a 0.5 mm plunge height: the crossing plane stands only 0.8 mm over the
/// retract plane, and the zig-zag still rises to it.
#[test]
fn the_lifted_zig_zag_rises_even_just_under_the_plane() {
    let (crossings, rapid, at, material) = lifted_slot(0.5, 22.11605856427569 - 0.3);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The probe's focused case 2600: an island bore, D2, Helix entry, Ramp
/// transition at 60 deg, the retract plane 1.96 mm under the carried top.
/// Its lower levels keep the straight chord, and the chord's own traverse
/// to its start stays at the plane the tool stands at. A rise there would come down
/// over the chord's start, where the core still stands, and meet more
/// stock than the crossing does (1.96 mm, as in the parent: a follow-up).
#[test]
fn the_chord_keeps_its_traverse_on_an_island_bore() {
    let c = Case {
        tool: 2.0,
        top: 24.83369828595958,
        step: 2.5910585155805257,
        depth: 24.83369828595958 - 16.380461012289167,
        material: 27.206499464961723,
        retract: 25.24720186755024,
        clearance: 34.41724295164276,
        entry: Entry3D::Helix,
        ramp_angle: 60.0,
        ramp_max_len: 4.292735769416009,
        plunge_height: 1.0,
        overlap: 0.5,
        lead: Lead::Perpendicular { length: 5.540820892461766 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.2165491427994564,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&island(13.189507073504902, 3.88413896854345, -0.3340805457991687, 0.6698973548083504), &p).expect("the contour posts");
    let chords = tp
        .moves
        .windows(2)
        .skip(2)
        .filter(|w| {
            w[0].kind == MoveKind::Rapid
                && w[1].kind == MoveKind::Feed
                && w[1].arc.is_none()
                && w[1].from.z > w[1].to.z + 0.05
                && (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y) > 1.0
        })
        .count();
    assert!(chords >= 1, "a lower level keeps its straight chord");
    // Every traverse is level or straight up and down: the chord's start is
    // reached at the plane the tool stands at, never by a climb across.
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        assert!(!across || (m.to.z - m.from.z).abs() < 1e-9, "move {i} climbs across: {m:?}");
    }
    let deep = per_move(&tp, c.tool / 2.0, 30.0, c.material);
    let bad = tp.moves.iter().zip(&deep).filter(|(m, d)| m.kind == MoveKind::Rapid && **d > RAPID_SLACK).count();
    assert!(bad <= 1, "{bad} rapids meet the carried stock (the chord's crossing is the one known)");
}

/// The probe's focused case 597: an island bore, D2, Ramp entry, Ramp
/// transition at 60 deg, 3 tabs, no plunge height, Retract links 0.494 mm
/// under the carried top. The levels above zig-zag, so the core still
/// stands at the carried top when the tabbed level comes. Its traverse to
/// the dive at the lead-in's start rises over the core by less than
/// 0.5 mm, and still rises: no margin lets a shallow rise go.
/// The other three rapids at the retract plane go to the named
/// substituted dives (the blocked chord's floor dive, the dive into uncut
/// stock on the last link). They are the same on `main`: a follow-up.
#[test]
fn a_tabbed_level_rises_even_just_under_the_plane() {
    let c = Case {
        tool: 2.0,
        top: 15.519994251756781,
        step: 3.3197767227943977,
        depth: 15.519994251756781 - 6.740162427673404,
        material: 17.5227996057391,
        retract: 17.028948975795146,
        clearance: 25.423230659167622,
        entry: Entry3D::Ramp,
        ramp_angle: 60.0,
        ramp_max_len: 0.0,
        plunge_height: 0.0,
        overlap: 0.5,
        lead: Lead::Linear { length: 2.899150438316819 },
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 1.5811617524890766,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.tab_count = 3;
    p.tab_width = 5.027216452894439;
    p.tab_height = 0.48259777679327864;
    let region = island(15.94698826021642, 4.434842768878502, -0.3429057620806186, 1.1639096622027116);
    let tp = contour(&region, &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    assert!(c.material - c.retract < 0.5, "the retract plane stands less than 0.5 mm under the carried top");
    let deep = per_move(&tp, c.tool / 2.0, 30.0, c.material);
    // The tabbed level's dive at the island ring's lead-in.
    let to = Point2::new(-14.947, -1.430);
    let snap = tp.moves.iter().find(|m| (m.to.x - to.x).hypot(m.to.y - to.y) < 5e-3).map(|m| Point2::new(m.to.x, m.to.y)).expect("the tabbed level's dive");
    let crossings = traverses_to(&tp, snap, c.clearance);
    assert!(!crossings.is_empty(), "the tabbed level crosses to its dive");
    for (i, z) in crossings {
        assert!((z - c.material).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not over the core at {:.4}", c.material);
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
    }
}

/// A square bore of half side `h` with a square island at `(-h/2, 0)` and
/// a round one at `(h/2, 0)`, each of half size `r` (the probe's
/// `island2`: the islands clockwise, the round one of 72 points).
fn islands(h: f64, r: f64) -> Region {
    let outer = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let off = h * 0.5;
    let sq = [(-off - r, -r), (-off + r, -r), (-off + r, r), (-off - r, r)].map(|(x, y)| Point2::new(x, y)).into_iter().rev().collect();
    let round = (0..72)
        .rev()
        .map(|k| {
            let t = f64::from(k) / 72.0 * std::f64::consts::TAU;
            Point2::new(off + r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(outer).expect("outer"), Loop::new(sq).expect("square island"), Loop::new(round).expect("round island")]).expect("region")
}

/// The probe's islands case 1555: two islands, D3, Ramp entry ramped to
/// depth, no transition, 4 tabs, Retract level link and Clearance pass
/// link, the carried top 7.43 mm over the retract plane. On the second
/// level the outer ring zig-zags over the core from the retract plane
/// (the flag is set). The two island rings after it come down from the
/// clearance plane, which stands over the core: their arms do not rise.
/// The tabbed levels come last, and their traverse still rises over the
/// core. A later arm that does not rise must not clear what an earlier
/// level set (`Said::zigged` is sticky).
#[test]
fn a_tabbed_level_remembers_a_zig_zag_two_levels_up() {
    let c = Case {
        tool: 3.0,
        top: 19.72010792458498,
        step: 3.310203995290337,
        depth: 19.72010792458498 - 14.508953356945899,
        material: 28.128075612284903,
        retract: 20.697201122521804,
        clearance: 33.69668890426353,
        entry: Entry3D::Ramp,
        ramp_angle: 1.0,
        ramp_max_len: 0.0,
        plunge_height: 0.0,
        overlap: 0.0,
        lead: Lead::None,
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 1.6010312868229144,
        pass: Link::Clearance,
    };
    let mut p = c.params();
    p.links.transition = None;
    p.links.approach.ramp_to_depth = true;
    p.tab_count = 4;
    p.tab_width = 4.563162272962364;
    p.tab_height = 1.7273100066713223;
    let tp = contour(&islands(15.248728551456352, 2.4613724370343752), &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 30.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}
