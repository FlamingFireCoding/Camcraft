//! #8908: the spindle of the machine goes down with the probe. A block that stands past
//! the holder and in the reach of the spindle nose keeps the clearance, and the post
//! refuses the first rapid as it does with no raise. The pre-read of `79f3accc33` found
//! the job: the nose 23 deep in the stock of Setup1.
//! Gate map: covers app::operation::probe_way_down and app::operation::probe_way_now.
//! Provenance: our own blocks; the two machines are the ones that we ship.

use super::*;

fn mount(world: &World, h: &mut History, machine: &str) {
    let mut m = camcraft_app::machine::parse_mch(camcraft_app::posting::builtin_machine_text(machine).expect("the machine")).expect("reads");
    m.spindle_max = None; // the end mill of Setup1 is faster
    h.execute(world, LoadMachine::new(world, "its.mch".into(), Some(m)).expect("mounts"));
}

/// Setup1 is `wide` and cut to `cut`; the block of 15 of Setup2 is 60 wide, with the
/// probe of the catalog: 70 from its tip to the spindle nose, which is 150 wide.
fn beside(cut: f64, wide: f64, machine: bool) -> (World, History) {
    let (world, mut h) = same_hold([wide, wide, cut + 2.0], Some(cut), [60.0, 60.0, 15.0]);
    if machine {
        mount(&world, &mut h, "Doosan DNM 5700");
    }
    (world, h)
}

#[test]
fn a_block_in_the_reach_of_the_spindle_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = beside(108.0, 200.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)));
    let why = post_of(&world).expect_err("under the block");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z108.000"), "{why}");
}

/// The twins: the same block under the nose, and no machine that states a spindle.
#[test]
fn a_block_under_the_spindle_or_with_no_stated_spindle_does_not_stop_the_raise() {
    // The nose is at 84 at the end of the search, and the uncut block 2 over the cut.
    for (cut, machine) in [(81.0, true), (108.0, false)] {
        let (world, mut h) = beside(cut, 200.0, machine);
        assert_eq!(path_of(&world, &mut h), Ok((15.0, cut + OVER)), "{cut} {machine}");
        post_of(&world).unwrap_or_else(|why| panic!("{cut} {machine}: {why}"));
    }
}

/// A raised path that was made before the machine with the spindle was mounted.
#[test]
fn a_raised_path_is_refused_on_a_machine_whose_spindle_is_in_the_way() {
    let (world, mut h) = beside(108.0, 200.0, false);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 108.0 + OVER)));
    mount(&world, &mut h, "Doosan DNM 5700");
    let why = post_of(&world).expect_err("the nose goes into the block");
    assert!(why.contains("the way down to its touch at Z15.000 is not clear"), "{why}");
}

/// Setup1 is a block `first` high with no operation, past the narrow blocks of the setups
/// after it. The law of the first rapid reads only the 82 of Setup2, which is under the nose
/// (83 at the end of the search), and 25 over it is over the block of Setup1 too.
fn empty_setup_under_the_nose(first: f64, machine: bool) -> (World, History) {
    let (world, mut h) = three_own_blocks([[200.0, 200.0, first], [80.0, 60.0, 82.0], [60.0, 60.0, 14.0]], 1);
    if machine {
        mount(&world, &mut h, "Doosan DNM 5700");
    }
    (world, h)
}

/// The block of a setup with no operation is in the way of the nose too, when the path is
/// made and when it gets higher after that.
#[test]
fn an_uncut_block_of_an_empty_setup_in_the_reach_of_the_spindle_is_in_the_way() {
    let (world, mut h) = empty_setup_under_the_nose(105.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 14.0 + OVER)));
    let why = post_of(&world).expect_err("the nose would go 22 into the block");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z82.000"), "{why}");
    // The twins: a block under the nose, and no stated spindle.
    for (first, machine) in [(80.0, true), (105.0, false)] {
        let (world, mut h) = empty_setup_under_the_nose(first, machine);
        assert_eq!(path_of(&world, &mut h), Ok((14.0, 82.0 + OVER)), "{first} {machine}");
        post_of(&world).unwrap_or_else(|why| panic!("{first} {machine}: {why}"));
    }
    let (world, mut h) = empty_setup_under_the_nose(5.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 82.0 + OVER)));
    block(&world, &mut h, "Setup1", [200.0, 200.0, 105.0]);
    let why = post_of(&world).expect_err("the kept path");
    assert!(why.contains("the way down to its touch at Z14.000 is not clear"), "{why}");
}

/// A carried block that is tilted by `deg`. Its face goes through the touch and is over it at
/// one side of the ball, so the ball would meet it there first.
#[test]
fn a_touch_on_a_slanted_block_keeps_the_clearance_and_the_refusal() {
    for deg in [10.0, 44.0] {
        let (world, mut h) = two(None, StockSource::Own);
        off(&world, &mut h);
        block(&world, &mut h, "Setup1", [40.0, 130.0, 5.0]);
        block(&world, &mut h, "Setup2", [16.0, 160.0, 20.0]);
        drilled_at(&world, &mut h, "Setup2", (0.0, 70.0), (20.0, 2.0));
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 3.0))));
        next(&world, &mut h, "Setup2", "Setup3", None);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [deg, 0.0, 0.0]).expect("tilt"));
        pick(&world, &mut h, "Setup3", StockSource::FromPrevious);
        probe_in(&world, &mut h, "Setup3", 2);
        clearance(&world, &mut h, 5.0);
        let (touch, start) = path_of(&world, &mut h).expect("the probe");
        let over = camcraft_app::setup_stock::effective_stock_aabb(&world, Some("Setup3")).expect("the tilted block").max.z;
        assert!((start - touch - OVER).abs() < 1e-6, "{deg}: raised from {touch} to {start}, under {over}");
        if start <= over {
            let why = post_of(&world).expect_err("under the high side");
            assert!(why.contains("ProbeWCS1: the first rapid (move 0)"), "{deg}: {why}");
        }
    }
}
