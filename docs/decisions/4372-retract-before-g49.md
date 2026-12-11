## #4372 - Haas, Tormach and LinuxCNC lift Z before a later section's G49

**What was decided.** The #4341 law ("Z goes up before a later tool
change's G49", `assets/posts/AGENTS.md`) now holds for `haas.cps`,
`tormach.cps` and `linuxcnc.cps` too. A section after the first lifts Z
once, by the post's own retract, before its safe block (`G40 G49 G80`),
unless a setup-change stop (or, on Haas, a Go home) already lifted it:

- Haas: `retractHome(false)`, the `safeRetract` method (`G91 G28 Z0` and
  `G90` by default, or `G53 G49 G0 Z<safeRetractZ>`). A `zUp` flag, as in
  `mazak.cps`, skips the lift after a Go home or a setup-change lift.
- Tormach: `G53 G0 Z<safe Z>` (`liftZ`). A tool change then goes on to
  `G30` and `T M6` without a second lift. A part-in-spindle section writes
  no `G49` and gets no lift.
- LinuxCNC: `liftZ` in the user's `retractMode` (`g53`, `g28`, `g30`;
  `none` writes nothing, as before). A tool change does not lift again
  before `M6`. With `writeToolLength` off, no `G49` is written and the
  old order stays.

The first section is not changed. A single-section program is byte
identical to before.

**Why.** The issue asks, for each control, whether a `G49` block with no
axis word moves Z. The Haas control is Fanuc-family (the reason of
#4341). For Tormach (PathPilot) and LinuxCNC, the LinuxCNC G-code
reference describes `G43` / `G49` as a change of the offset that later
moves use; this session could not read the manual page to confirm that
no motion occurs on the `G49` block itself. Thus the stricter reading
was taken for all three: the lift comes first. It costs one Z-up move
at machine coordinates (or none, where the tool change already lifted)
and it is safe whether or not `G49` moves Z. Before this change, the
Haas program of `program_entry/haas_pause_home.nc` changed tools with
no Z lift at all (`G17 G90 G94 G54 G40 G49 G80`, then `T2 M6`).

**Dropped.** Recording Tormach and LinuxCNC as "not affected" with a
manual section: not done, because the manual text was not confirmed
here. A maintainer or a reviewer with the LinuxCNC G-code reference can
reverse this for those two posts later; the change is three lines in
each `startPreamble`.

**Cost to change later.** Small. The lift is one guarded call in each
post's `startPreamble`. Goldens that change: `haas/drill_default_r_plane.nc`,
`program_entry/haas_pause_home.nc`, `haas_classic/contour.nc`,
`tormach/index_4face_microarc4.nc`, `tormach/wrap_rotary_parallel_microarc4.nc`
and the tester kit program `docs/tester-kits/tormach-microarc-4th/microarc_test_part.nc`.
Pinned by `crates/post/tests/script_wcs/setup_change/retract_before_g49.rs`.
