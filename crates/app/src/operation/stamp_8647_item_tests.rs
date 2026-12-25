//! #8647 beside a "Do not touch" item: on the bore side, a ring or a helix
//! that the item moved to a new start is crossed to at the level link's
//! plane (#8529, `contour_avoid_start::step_down`), for every arm and every
//! pass link. That traverse now rises over the carried core, so a cache
//! made before reads Stale after load and never posts. The motion pin of
//! the same rows is `entry_links::contour_avoid_carried_core`.
//! Provenance: our own staleness design (see `stamp`), the #8529 salt
//! pattern and the scene of `stamp_8397_tests`.

use super::contour_items_8397_tests::{beside_item, scene};
use crate::commands::{GenerateOperation, History};
use crate::links::Link;
use crate::machining2d::Side;
use crate::machining3d::Entry3D;
use crate::model;
use crate::operation::stamp_8647::{applies, before_the_salts};
use crate::operation::{AreaControls, DoNotTouch, OpParams, OpStatus, OpType, op_stamp, seed_params, status_of};

const ENTRIES: [Entry3D; 4] = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc];
const TRANSITIONS: [Option<Entry3D>; 5] =
    [None, Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Helix), Some(Entry3D::Plunge)];

fn contour(s: Side, e: Entry3D, t: Option<Entry3D>, pass: Link, level: Link) -> OpParams {
    let mut p = seed_params(OpType::Contour.ordinal());
    let OpParams::Contour { side, entry, links, .. } = &mut p else {
        unreachable!("the seed of a 2D Contour");
    };
    (*side, *entry) = (s, e);
    (links.transition, links.pass, links.level) = (t, pass, level);
    p
}

/// The classes that the counted review of #8710 found with no salt are
/// among these: a Clearance pass link, and Plunge under Plunge.
#[test]
fn a_bore_side_contour_beside_an_item_reads_stale_under_a_retract_level_link() {
    let (world, _) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    let mut moves = |params: &OpParams, area: AreaControls| {
        (op.params, op.area) = (params.clone(), area);
        let now = || op_stamp(&world, &op, "C").expect("digest").0;
        now() != before_the_salts(now)
    };
    let mut only_the_item = 0;
    for e in ENTRIES {
        for t in TRANSITIONS {
            for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
                let what = format!("{e:?}/{t:?}/{pass:?}");
                for side in [Side::Inside, Side::Auto] {
                    let p = contour(side, e, t, pass, Link::Retract);
                    assert!(moves(&p, beside_item(&world)), "{what}: a cache made before reads stale");
                    assert_eq!(moves(&p, AreaControls::default()), applies(&p), "{what}: with no item, the scope of the params");
                    let no_item = DoNotTouch { clearance: 1.0, picks: Vec::new() };
                    let clearance_only = AreaControls { do_not_touch: no_item, ..Default::default() };
                    assert_eq!(moves(&p, clearance_only), applies(&p), "{what}: a clearance with no item adds nothing");
                    only_the_item += usize::from(!applies(&p));
                }
                let p = contour(Side::Outside, e, t, pass, Link::Retract);
                assert!(!moves(&p, beside_item(&world)), "{what}: the wall side keeps its stamp");
                // The traverse to the new start runs at clearance.
                for level in [Link::Clearance, Link::KeepDown, Link::Auto] {
                    let p = contour(Side::Inside, e, t, pass, level);
                    assert_eq!(moves(&p, beside_item(&world)), applies(&p), "{what}/{level:?}: the item adds nothing");
                }
            }
        }
    }
    assert_eq!(only_the_item, 2 * (20 - 5 + 2 * 2), "the item alone puts these in scope");
    assert!(!moves(&seed_params(OpType::Pocket.ordinal()), beside_item(&world)), "a 2D Pocket keeps its stamp");
}

#[test]
fn a_helix_contour_beside_an_item_saved_before_the_salt_reads_stale_and_never_posts() {
    let (world, mut h) = scene();
    let e = model::find_by_name(&world, "C").expect("the op");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.area = beside_item(&world);
    let OpParams::Contour { entry, links, side, .. } = &mut op.params else { unreachable!("the scene's 2D Contour") };
    // Side Auto: in scope (it can resolve to Inside), and it generates on the block.
    (*side, *entry, links.level, links.pass) = (Side::Auto, Entry3D::Helix, Link::Retract, Link::Clearance);
    assert!(!applies(&op.params), "only the item puts this class in scope");
    e.entity_view(&world).set(op);
    h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
    assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh path is current");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.stamp = before_the_salts(|| op_stamp(&world, &op, "C"));
    e.entity_view(&world).set(op);

    let path = std::env::temp_dir().join(format!("camcraft-8647-item-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("the project opens");
    let _ = std::fs::remove_file(&path);
    let e = model::find_by_name(&back, "C").expect("the op loads");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "the old cache reads stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache never posts");
    assert!(err.contains("C: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "C").expect("it generates again"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
}
