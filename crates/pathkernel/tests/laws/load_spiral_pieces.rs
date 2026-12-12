//! #4760: kernel Offset rings on a cutter-centre area of more than one
//! piece (and no island) is a spiral for each piece. Each piece's spiral
//! stays in its piece and ends on the seam of the piece's wall ring, which
//! is cut next as one lap at the finish offset; the join onto each wall
//! ring is a stay-down link of no length, and the hop from one piece to
//! the next is the link stage's own (proved, or a lift). The operation is
//! complete with no fallback and no break, and L6 holds. Before #4760 the
//! load stage cut these rings one by one with the named fallback "offset
//! rings one by one".

use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::load::{LoadControl, Reach, SPIRAL_BREAK};
use camcraft_pathkernel::plan::Step;
use camcraft_pathkernel::{KernelRegion, Loop, MaterialSide, Point2, Refusal, Region, Verdict};

use super::guide_kit::{circle, outline, pocket, rect};
use super::kit::{assert_held, outside, planar, poly, poly_dist, run};
use super::l6_load::check_l6;
use super::load_stage::{Fixture, case, kernel, notes};
use super::order_link::{dog_bone, stock_box};

/// Three discs of radius 10, 24 mm apart, joined by two necks 8 mm wide:
/// for a tool of radius 4 the necks are the tool diameter, so the centre
/// area is three discs.
fn three_bones(_m: MaterialSide) -> Result<KernelRegion, Refusal> {
    let parts = [circle(-24.0, 0.0, 10.0, 128), circle(0.0, 0.0, 10.0, 128), circle(24.0, 0.0, 10.0, 128), rect(-24.0, -4.0, 24.0, 4.0)];
    Ok(pocket(outline(&parts), vec![], 4.0))
}

type Shape = fn(MaterialSide) -> Result<KernelRegion, Refusal>;

fn near(a: Point2, b: Point2) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= 1e-6
}

/// The shape `region`, whose centre area is `pieces` pieces, at each load
/// of `loads`: one spiral and one wall ring for each piece.
fn assert_spiral_each(name: &str, region: Shape, pieces: usize, loads: &[f64]) {
    for &load in loads {
        let name: &'static str = Box::leak(format!("{name} at load {load}").into_boxed_str());
        let f = Fixture { name, region, step: 2.0, load, stock: stock_box() };
        let c = case(&f, LoadControl::constant(load, Reach::Rings).unwrap());
        let r = run(&kernel(load), &c, Default::default()).unwrap();
        let center = planar(&r.region).unwrap().center().clone();
        assert_eq!(center.loops().len(), pieces, "{name}: the centre area is {pieces} pieces");
        assert!(center.loops().iter().all(|l| l.area() > 0.0), "{name}: no island");
        assert!(r.controlled.postable(), "{name}: the operation is complete: {:?}", notes(&r));
        let fallbacks = match &r.controlled {
            Verdict::Done { fallbacks, .. } => fallbacks.len(),
            _ => usize::MAX,
        };
        assert_eq!(fallbacks, 0, "{name}: a spiral for each piece, no fallback: {:?}", notes(&r));
        assert!(!notes(&r).iter().any(|n| n.contains(SPIRAL_BREAK)), "{name}: no break: {:?}", notes(&r));
        let curves = r.controlled.out().unwrap().set().curves().to_vec();
        // The cuts in order: for each piece one open spiral, then the
        // closed wall ring of that piece.
        assert_eq!(curves.len(), 2 * pieces, "{name}: one spiral and one wall ring for each piece");
        let mut seen = Vec::new();
        for (i, pair) in curves.chunks(2).enumerate() {
            let (spiral, wall) = (&pair[0], &pair[1]);
            assert!(!spiral.closed() && wall.closed(), "{name}: piece {i} is a spiral, then its wall ring");
            let wall_pts = poly(wall);
            let Some(k) = center.loops().iter().position(|l| {
                let mut edge = l.points().to_vec();
                edge.extend(l.points().first().copied());
                wall_pts.iter().all(|q| poly_dist(*q, &edge) <= 1e-6)
            }) else {
                panic!("{name}: the wall ring {i} is at the finish offset of one piece")
            };
            assert!(!seen.contains(&k), "{name}: each piece has its own wall ring");
            seen.push(k);
            let piece = Region::new(vec![Loop::new(center.loops()[k].points().to_vec()).unwrap()]).unwrap();
            assert!(poly(spiral).iter().all(|q| outside(&piece, *q) <= 1e-6), "{name}: the spiral of piece {i} stays in its piece");
            let end = spiral.pts().last().unwrap().at();
            assert!(near(end, wall.pts()[0].at()), "{name}: the spiral of piece {i} ends on its wall seam");
        }
        // The plan: one cut for each curve; the join onto each wall ring is
        // a stay-down link of no length.
        let steps = r.plan.steps();
        let mut cut = 0usize;
        let mut last_link: Option<&Hop> = None;
        for s in steps {
            match s {
                Step::Link(h) => last_link = Some(h),
                Step::Cut(_) => {
                    if cut % 2 == 1 {
                        let end = curves[cut - 1].pts().last().unwrap().at();
                        match last_link {
                            Some(Hop::Stay(p)) => assert!(p.points().iter().all(|q| near(*q, end)), "{name}: the wall join {cut} has no length"),
                            other => panic!("{name}: the wall join {cut} stays down: {other:?}"),
                        }
                    }
                    cut += 1;
                    last_link = None;
                }
                _ => {}
            }
        }
        assert_eq!(cut, curves.len(), "{name}: one cut for each curve");
        assert_held(&check_l6(&Ok(r), &c));
    }
}

/// The dog bone (two discs of radius 12, a neck 8 mm wide, a tool of
/// radius 4): a spiral for each disc at the usual stepovers.
#[test]
fn k3_the_dog_bone_is_a_spiral_for_each_piece() {
    assert_spiral_each("dog bone", dog_bone, 2, &[0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5]);
}

#[test]
fn k3_the_dog_bone_is_a_spiral_for_each_piece_at_the_low_loads() {
    assert_spiral_each("dog bone", dog_bone, 2, &[0.1, 0.15]);
}

/// Three centre pieces: three spirals, each with its wall ring.
#[test]
fn k3_three_pieces_are_a_spiral_each() {
    assert_spiral_each("three bones", three_bones, 3, &[0.25, 0.4]);
}
