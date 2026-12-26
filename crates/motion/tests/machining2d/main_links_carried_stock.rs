//! #8946: a link that is raised over carried stock never stands down more
//! than the link of the retract plane did. An entry planned from the raised
//! plane is longer than the one from the retract plane: it can cross an
//! earlier cut, or no longer fit, at that link or at a later one. Each
//! program here was generated with the links on the retract plane, with no
//! refusal and no dive; it must stay so with the links over the stock.
//!
//! Gate map: covers camcraft_motion::machining2d (ladder_links, start_plane).
//!
//! Provenance: our own outlines (two of them from the review of the first
//! version of this change); the shop rule. No vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket};

/// Top, bottom, retract plane and clearance plane of a case.
type Frame = (f64, f64, f64, f64);
const LOW: Frame = (14.0, 7.0, 15.0, 26.0);
const CELL: f64 = 0.4;
const N: usize = 200;

fn area(p: &[(f64, f64)]) -> Region {
    Region::new(vec![Loop::new(p.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("ring")]).expect("area")
}

/// What one case asks: tool, stepover, stepdown, plunge height, the level
/// and pass links, the entry and the transition, and the carried top.
struct Ask {
    tool: f64,
    stepover: f64,
    stepdown: f64,
    height: f64,
    links: (Link, Link),
    entry: (Entry3D, Option<Entry3D>),
    carried: f64,
    frame: Frame,
    blend: bool,
}

fn params(a: &Ask, center_cutting: bool) -> PocketParams {
    let mut links = Links { level: a.links.0, pass: a.links.1, transition: a.entry.1, ..Links::PLANAR };
    links.approach.center_cutting = center_cutting;
    links.approach.plunge_height = a.height;
    links.approach.material_top = Some(a.carried);
    PocketParams {
        blend_radius: None,
        links,
        tool_diameter: a.tool,
        stepover: a.stepover,
        stock_to_leave: 0.0,
        clearance_z: a.frame.3,
        retract_z: Some(a.frame.2),
        top_z: a.frame.0,
        bottom_z: a.frame.1,
        stepdown: a.stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: a.entry.0,
        helix_radius: a.tool * 0.25,
        optimal_load: 0.4,
        blend_turns: a.blend,
    }
}

/// The rapids of `path` that go into what is still uncut of a block to
/// `top`, read with the whole disc of the tool, and the lowest rapid with a
/// run in XY.
fn rapids(path: &Toolpath, top: f64, tool: f64) -> (usize, f64) {
    let (half, r) = (N as f64 * CELL / 2.0, tool / 2.0);
    let mut z = vec![top; N * N];
    let disc = |x: f64, y: f64| {
        let lo = move |v: f64| ((v - r + half) / CELL).floor().max(0.0) as usize;
        let hi = move |v: f64| (((v + r + half) / CELL).ceil().max(0.0) as usize).min(N);
        (lo(y)..hi(y)).flat_map(move |j| (lo(x)..hi(x)).map(move |i| (i, j))).filter_map(move |(i, j)| {
            let (cx, cy) = ((i as f64 + 0.5) * CELL - half, (j as f64 + 0.5) * CELL - half);
            ((cx - x).hypot(cy - y) <= r).then_some(j * N + i)
        })
    };
    let (mut n, mut lowest) = (0, f64::INFINITY);
    for m in &path.moves {
        let pts: Vec<_> = m.segments3(0.01).iter().flat_map(|(a, b)| {
            let k = ((b.x - a.x).hypot(b.y - a.y) / (CELL * 0.25)).ceil().max(1.0) as usize;
            (0..=k).map(move |i| i as f64 / k as f64).map(|t| (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)).collect::<Vec<_>>()
        }).collect();
        if m.kind == MoveKind::Rapid {
            if pts.iter().any(|&(x, y, h)| disc(x, y).any(|c| z[c] - h > 0.05)) {
                n += 1;
            }
            if m.from.x != m.to.x || m.from.y != m.to.y {
                lowest = lowest.min(m.from.z.min(m.to.z));
            }
            continue;
        }
        for (x, y, h) in pts {
            for c in disc(x, y) {
                z[c] = z[c].min(h);
            }
        }
    }
    (n, lowest)
}

/// The path of `a` over `part`: made, with no entry that became an axial
/// dive, no rapid in the carried stock and each link over it.
fn assert_kept(what: &str, part: &Region, a: &Ask, center_cutting: bool) -> Toolpath {
    let path = pocket(part, &params(a, center_cutting)).unwrap_or_else(|e| panic!("{what}: refused over carried stock: {e}"));
    assert!(!path.notes.iter().any(|n| n.contains("axial dive") || n.contains("did not fit")), "{what}: an entry dives: {:?}", path.notes);
    let (n, lowest) = rapids(&path, a.carried, a.tool);
    assert_eq!(n, 0, "{what}: {n} rapids go into the carried stock");
    assert!(lowest >= a.carried - 1e-9, "{what}: a link crosses at Z {lowest:.3}, under the stock top Z {:.3}", a.carried);
    path
}

/// The outline that the review of the first version published: a tool that
/// is not centre-cutting, a Ramp entry, the level link Keep down. From the
/// raised plane the ramp of a level link started 3 mm higher, crossed an
/// earlier cut, and the operation was refused at Z 12.
#[test]
fn a_level_link_keeps_the_ramp_of_the_retract_plane() {
    let part = area(&[(1.183, -14.229), (7.591, 12.093), (-1.183, 14.229), (-7.591, -12.093)]);
    let ask = Ask { tool: 4.0, stepover: 2.2, stepdown: 1.0, height: 5.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Plunge)), carried: 16.5, frame: LOW, blend: false };
    assert_kept("the published quadrilateral", &part, &ask, false);
}

/// The same at a plunge height of 2 mm, with the level link Retract.
#[test]
fn a_level_link_keeps_its_entry_at_a_small_plunge_height() {
    let part = area(&[(-11.346, -10.789), (13.885, -7.233), (12.996, -0.926), (-3.223, -3.211), (-4.874, 8.503), (-13.885, 7.233)]);
    let ask = Ask { tool: 3.0, stepover: 1.2, stepdown: 0.5, height: 2.0, links: (Link::Retract, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Helix)), carried: 15.5, frame: LOW, blend: false };
    assert_kept("the published L", &part, &ask, false);
}

/// A case: its name, outline, settings, and whether the tool is centre-cutting.
type Row<'a> = (&'a str, &'a [(f64, f64)], Ask, bool);

/// Three programs that the first version of the change lost, from a seeded
/// comparison with the kernel before it: each is made, with no dive and no
/// rapid in the stock, with the links on the retract plane. A turned
/// rectangle with the level link Keep down; a larger one with a Helix
/// transition and stock 0.1 mm over the plane; an L with an Arc entry and a
/// tool that is not centre-cutting.
#[test]
fn programs_that_were_made_from_the_retract_plane_are_made_over_the_stock() {
    let high = |retract: f64| (25.0, 15.0, retract, 35.0);
    let cases: [Row; 3] = [
        (
            "turned rectangle",
            &[(9.173, -3.913), (7.918, 6.064), (-9.173, 3.913), (-7.918, -6.064)],
            Ask { tool: 3.0, stepover: 0.672, stepdown: 3.0, height: 12.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Ramp, None), carried: 34.8, frame: high(25.2), blend: true },
            true,
        ),
        (
            "stock just over the plane",
            &[(19.071, 5.426), (-0.841, 19.81), (-19.071, -5.426), (0.841, -19.81)],
            Ask { tool: 4.0, stepover: 1.144, stepdown: 1.0, height: 12.0, links: (Link::Retract, Link::Clearance), entry: (Entry3D::Ramp, Some(Entry3D::Helix)), carried: 25.3, frame: high(25.2), blend: true },
            true,
        ),
        (
            "L with an arc entry",
            &[(-17.375, -7.858), (17.375, -7.858), (17.375, 2.371), (6.252, 2.371), (6.252, 7.858), (-17.375, 7.858)],
            Ask { tool: 3.0, stepover: 1.074, stepdown: 1.0, height: 2.0, links: (Link::KeepDown, Link::Clearance), entry: (Entry3D::Arc, None), carried: 25.3, frame: high(25.2), blend: false },
            false,
        ),
    ];
    for (what, outline, ask, center_cutting) in &cases {
        assert_kept(what, &area(outline), ask, *center_cutting);
    }
}
