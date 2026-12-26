# Register the clean-room generic 4-axis VMC (generic-vmc-4axis)

## #9134 - generic-vmc-4axis: a right-side A trunnion on the generic VMC

**What was decided.** `generic-vmc-4axis.mch` registers in the built-in
machine library (`MACHINES` + `embedded()` in `crates/app/src/posting_files.rs`)
as the 4-axis sibling of the 3-axis `generic-vmc.mch` (#9069): the same
moving-table VMC with a rotary nested in the table branch
(`table` root, `Y` saddle, `X` slide, `A` rotary; the `Z` head beside
them).

- **Right-side A convention.** The rotary states `axis [-1.0, 0.0, 0.0]`,
  the right-side direction sense, following the repository's own shipped
  precedent `tormach-770mx-microarc4-right.mch` (#5666). The URDF
  `a_rotary` revolute joint carries the same `-1 0 0` axis, so the `.mch`
  and the model agree. A left-side file would state `[1, 0, 0]`; both are
  legal, one file must pick one, and the right-side unit is the one this
  model's geometry was authored around (the unit is bolted to the
  table's +X end).
- **A separate URDF.** `generic-vmc-4axis.urdf` is a new file, not a
  joint added to `generic-vmc.urdf`. A 3-axis `.mch` whose `urdf.joints`
  maps X/Y/Z but points at a URDF that also has an `a_rotary` joint
  leaves that joint unmapped, and the loader refuses an unmapped-joint
  model rather than guess a pose for it. One `.mch`, one matched URDF.
- **Geometry.** All new geometry is authored from scratch in SolidCraft
  (`generic-vmc.sc`, updated in this PR to carry the rotary bodies);
  no vendor geometry, mesh or documentation was used. `rotary_base.stl`
  rides the table link; `rotary_platter.stl` (a 200 mm platter) and
  `rotary_hub.stl` are the revolving platter link. The 19 STLs of the
  3-axis machine are shared, unchanged.
- **Low-profile unit.** The rotary unit's top sits at the rotary
  centerline height, so the spindle envelope beside it stays clear for
  tool changes and cuts beside the unit. The platter sweep clears the
  table face by 55 mm.
- **Measured numbers.** `nose_to_axis` 310.0 mm and `axis_to_table`
  155.0 mm are measured from the authored geometry (the spindle nose at
  machine Z0 to the centerline, and the centerline to the table face),
  not copied from any vendor sheet. A travel ±360 degrees and the
  500/1000 deg-min A rates are the author's own choice.

**Why.** The simulator's machine-model collision check (#3638/#3641)
needs a URDF per kinematics; a 4-axis generic machine gives users a
shipped, provenance-clean 4th-axis example that the indexed-A path of
`camcraft-sim check` can be exercised on, without any vendor claim.

**What was considered and dropped.**

- One shared URDF with an extra joint (dropped: the unmapped-joint
  loader refusal above; also the 3-axis PR's pin
  `the_only_shipped_urdf_file_is_the_generic_vmc` exists precisely to
  force a conscious decision here - this PR renames it to pin the pair).
- A left-side A (`[1, 0, 0]`, dropped: the authored geometry puts the
  unit on the +X end; a mirrored variant can ship later as its own file
  if a need is shown, as the microarc4 pair does).
- Reusing the 3-axis `preview.png` under a new name (dropped: it is
  byte-identical; a real 4-axis preview would be new authored output
  and can be added when one is rendered).

**What it would cost to change later.** The A sign convention is one
vector in the `.mch` plus the URDF joint axis and the STL mirror; the
measured numbers are two fields. The separate-URDF decision is the
expensive one to reverse: merging the two URDFs back into one needs the
loader to accept unmapped extra joints, which is a rule change in
`crates/post`'s reader, not an asset edit.

Validation (on this branch): `cargo test -p camcraft-app --test machine
--test posting --test machine_library` green; the post-engine pins
(machine_sides, machine_urdf, shipped_strokes) updated and green;
`camcraft-sim check` PASS on an indexed-A program (stock, holder law,
machine limits, mechanical limits, machine model) and the 3-axis
machine of #9069 still loads.
