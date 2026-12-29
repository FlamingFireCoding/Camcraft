//! #8908: the law of the first rapid reads the blocks that a pattern folder shows
//! too (#9377). The setup probe is raised by the read that holds the post, and by
//! no smaller one.
//! Gate map: covers app::operation::first_traverse_live (stock_over).
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::CreatePatternFolder;
use camcraft_app::schema::PatternKind;

/// One copy of `member`, `by` further along Y.
fn copied(world: &World, h: &mut History, member: &str, by: f64) {
    let kind = PatternKind::Linear { dir: [0.0, by.signum(), 0.0], count: 2, spacing: by.abs() };
    h.execute(world, CreatePatternFolder::new(world, &kind, Default::default(), &[member.to_owned()]).expect("a folder"));
}

/// Setup1: a block of 60 x 60 x 20 with a hole, and in a folder the same hole in a
/// second block 120 beside it. Setup2 holds the part on its side and takes that
/// stock, so the second block stands 120 over the first one or under it.
fn a_second_block(by: Option<f64>) -> (World, History) {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].entry_z, holes[0].floor_z) = (20.0, 18.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    if let Some(by) = by {
        copied(&world, &mut h, "Drill1", by);
    }
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ImportModel::from_mesh("part", small_model(5.0)));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side"));
    pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
    (world, h)
}

/// The probe touches the first block. Where the second one stands higher the law
/// holds its clearance, and the probe goes 25 over the second block. Where it
/// stands lower, or there is none, the path is the one of before.
#[test]
fn the_probe_goes_over_a_second_block_that_only_a_pattern_folder_shows() {
    let (world, mut h) = a_second_block(None);
    let (touch, start) = path_of(&world, &mut h).expect("the probe");
    post_of(&world).expect("one block posts");
    let of = |by: f64| {
        let (world, mut h) = a_second_block(Some(by));
        let path = path_of(&world, &mut h).expect("the probe");
        (path, post_of(&world).map(|_| posted_way(&world)[0].clone()))
    };
    let (up, down) = (of(120.0), of(-120.0));
    let (over, under) = if up.0.1 > down.0.1 { (up, down) } else { (down, up) };
    assert_eq!(under.0, (touch, start), "the second block is lower");
    assert_eq!(over.0.0, touch, "the touch stays on the first block");
    assert!((over.0.1 - (start + 120.0)).abs() < 1e-6, "25 over the second block: {}, not {}", over.0.1, start + 120.0);
    let words = over.1.expect("posts");
    assert_eq!(words.trim_end_matches('.'), format!("G00 G43 H01 Z{}", over.0.1));
}
