## #6702 - red main after the 2026-12-12 batch: test fixtures follow the merged laws

**What was decided.** The fix changes tests only. No product code changes.

- `first_4axis_part_right_side` and `operations/rotary_flow_no_arc_on_a`
  state the rotary pivot (`CreateSetup`, then `SetSetupWcsFromPivot` at
  `[0, 0, 0]`). This is the same step that #5455 added to the sibling
  fixtures. Each fixture has its WCS origin on the A line. These two suites
  merged without it, so the #5455 refusal stopped their post.
- `turning/haas_lathe_dry_run::dry_run_axial_drill_peck_drill_and_tap`
  generates the two drills again after the tap is created. #6125 pairs a tap
  drill with the tap on its axis, and the stamp of the drill records that
  pairing (`operation/stamp.rs`, `tap_pair::stamp_into`). Thus the drills
  read Stale until they are generated again. This is the designed behaviour:
  the post refuses a stale drill.
- `script_rotary/ab_probe_armed` compares the probe-off macro with the last
  `G91 G28`, the home at the end. Since #4372 (#6625), Haas also lifts with
  `G91 G28 Z0` before each later operation. The pin is about the final
  home, and the earlier lifts are new and correct.
- The known-fail test of #6558 moves to the root of the `example_catalog`
  binary. The xtask check looks for it there. Its body and its marker are
  the same, but its libtest path is now `contour_tabs_reads_back_as_klartext`.

**Why.** Each failure is a fixture or a pin that does not match a law that
merged in the same batch. The laws are safe: they refuse a post or they lift
Z. Therefore the tests change and the laws stay.

**Dropped.** A change to the `xtask` known-fail scan (so that it reads the
submodules of a test binary) was dropped. `xtask/` is a process file, and the
move of the test gives the same result without a change to a rule. The
`site_step::INPUTS` failure (the site test names
`crates/app/tests/first_4axis_part_right_side.rs`) needs a line in
`xtask/src/site_step.rs`. That file is a process file, so the maintainer gets
an ASK on #6702. If the site test did not name the path, the input rule would
stop the check, so that change was also dropped.

**Cost to change later.** Low. All the changes are in tests.
