//! #8908: the setup probe is raised only when it can go down from there to its
//! touch. Where a block that the law of the first rapid reads stands over the
//! touch, or in the way of the probe body, the clearance stays, and the post
//! refuses the first rapid as it does with no raise.
//! Gate map: covers app::operation::probe_way_down and app::operation::setup_probe_aim.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// In one hold: Setup1 (a block of 20, a Face), Setup2 (the own block `second`, no
/// operation), and Setup3 that takes that stock, with the probe.
fn a_carried_block_that_no_cut_shows(second: Size) -> (World, History) {
    let (world, mut h) = two(Some(19.5), StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    probe_in(&world, &mut h, "Setup3", 2);
    block(&world, &mut h, "Setup2", second);
    (world, h)
}

/// The simulation knows only the block of Setup1, so the touch is on it. The law
/// reads the block of 75, which stands over that touch. From 100 the probe would
/// go down into it. A clearance under that block, or on it, stays, and is refused.
#[test]
fn a_block_over_the_touch_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = a_carried_block_that_no_cut_shows([80.0, 80.0, 75.0]);
    for (z, start, says) in [(45.0, 45.0, "under the stock top at Z75.000"), (5.0, 19.5 + OVER, "under the stock top at Z75.000"), (75.001, 75.001, "on the stock top at Z75.000")] {
        clearance(&world, &mut h, z);
        assert_eq!(path_of(&world, &mut h), Ok((19.5, start)), "clearance {z}");
        let why = post_of(&world).expect_err("under the block, or on it");
        assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains(says), "{z}: {why}");
    }
}

/// Setup2 has a block of 120. Setup3 in that hold has an own block of 20 high and
/// `2 * half` wide, and the probe. The block of 120 stands round it.
fn in_a_well(half: f64) -> (World, History) {
    behind_an_empty_setup([80.0, 80.0, 120.0], [2.0 * half, 2.0 * half, 20.0])
}

/// The twins: the same block in the reach of the shank, and a little past it. In its
/// reach it keeps the clearance; past it the probe is raised, and the program posts.
#[test]
fn a_block_past_the_reach_of_the_shank_does_not_stop_the_raise() {
    let probe = catalog_tool("PRB-0400");
    let reach = probe.shank_d * 0.5;
    assert!(20.0 + probe.flute_len < 115.0, "the block is as high as the shank");
    let (world, mut h) = in_a_well(reach - 1.0);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 20.0 + OVER)), "in the reach");
    let why = post_of(&world).expect_err("under the block");
    assert!(why.contains("operation ProbeWCS1: the shank or holder meets, in move 0 at Z45, stock that the setup before leaves standing to Z120"), "{why}");
    let (world, mut h) = in_a_well(reach + 0.5);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 120.0 + OVER)), "past the reach");
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z145.", "G00 X0. Y0. Z145."]);
}

/// Three setups in one hold, each with an own block. The one of `drilled` has a
/// hole of 6 deep, and Setup3 the probe.
fn three_own_blocks(sizes: [Size; 3], drilled: usize) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    for (setup, size) in ["Setup1", "Setup2", "Setup3"].into_iter().zip(sizes) {
        block(&world, &mut h, setup, size);
    }
    h.execute(&world, ActivateSetup::new(&world, Some(["Setup1", "Setup2"][drilled])).expect("activate"));
    add_tool(&world, &mut h, "DR-0400");
    let (mut hole, top) = (one_hole(), sizes[drilled][2]);
    if let OpParams::Drill { holes, clearance_z, .. } = &mut hole {
        (holes[0].entry_z, holes[0].floor_z) = (top, top - 6.0);
        *clearance_z = Height::fixed(150.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    probe_in(&world, &mut h, "Setup3", 2);
    (world, h)
}

/// The block of Setup1 has no operation and is `first` high. The law reads the 56
/// of Setup2, and only a note names the block of Setup1.
fn over_a_block_with_no_cut(first: f64) -> (World, History) {
    three_own_blocks([[120.0, 120.0, first], [80.0, 80.0, 56.0], [40.0, 40.0, 14.0]], 1)
}

/// Setup2 left 20 of the block of 120, and the own block of Setup3 is 75 high. The
/// simulation has only the 20, so the touch is in the own block, and the probe is
/// not raised over the 120.
#[test]
fn a_touch_in_the_own_block_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = three_own_blocks([[120.0, 120.0, 120.0], [80.0, 80.0, 20.0], [60.0, 60.0, 75.0]], 0);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 75.0 + OVER)));
    let why = post_of(&world).expect_err("under the block of 120");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z120.000"), "{why}");
}

/// 25 over the 56 is on the block of 81. So the probe is not raised to it, and the
/// post refuses the start under the 56. Over a block of 80 the start is free.
#[test]
fn a_raise_does_not_end_on_a_block_that_no_cut_makes_known() {
    let (world, mut h) = over_a_block_with_no_cut(81.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 14.0 + OVER)));
    let why = post_of(&world).expect_err("under the block of 56");
    assert!(why.contains("ProbeWCS1: the first rapid") && why.contains("under the stock top at Z56.000"), "{why}");
    let (world, mut h) = over_a_block_with_no_cut(80.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 56.0 + OVER)));
    post_of(&world).expect("posts");
}

/// The same block of Setup1 beside the way: 64 high, and in the reach of the shank
/// past the narrow blocks of the setups after it. The law reads the 40 of Setup2,
/// which is lower than the shank, and 25 over it is over the 64 too.
#[test]
fn a_block_that_no_cut_makes_known_in_the_reach_of_the_shank_keeps_the_clearance() {
    let of = |first: f64| {
        let (world, mut h) = three_own_blocks([[120.0, 120.0, first], [80.0, 16.0, 40.0], [40.0, 16.0, 14.0]], 1);
        path_of(&world, &mut h)
    };
    assert_eq!(of(64.0), Ok((14.0, 14.0 + OVER)));
    assert_eq!(of(40.0), Ok((14.0, 40.0 + OVER)), "lower than the shank");
}
