## #8650 - A 3D Pocket level's dive link reads the arcs its rings are walked on

**Decided.** On a level of the 3D ladder off the offset shell, the passes
can be walked on arcs: on a ring level (Offset rings or Waterline) arcs
fitted within `ARC_FIT_TOL` of the planned points, on an Adaptive level
the HSM plan's arcs. The link from a dive to the pass start is now proved
against those arcs too, not only against the points
(`machining3d/arc_link.rs`):

- `along_pass` keeps no dive spot whose link back to the pass start
  crosses one of the level's arcs, so the plain plunge and the helix
  land on the next spot along the pass that is clear.
- `dive_link`, shared by every entry arm, treats a link that crosses an
  arc as not proved and takes its named second dive at the pass start.
- `reentry::open_side`, where a tool that is not centre-cutting restarts
  a pass from the end of an earlier cut, keeps no end whose feed in
  crosses one of the level's arcs. It read the later passes as chords
  only (the arcs computed once per call).

The question is the generators' crossing law for moves not yet posted
(`seg_crosses_prior`) at the level's plane. The ladder has three callers,
and a scoped salt (`stamp_8650`) makes a cache of each one that can carry
arcs read Stale once:
- a 3D Pocket off the shell under Offset rings, Waterline or Adaptive;
- a Multi-Axis Rough under Offset rings, Waterline or Adaptive (the plain
  ladder, `multiaxis/rough.rs`);
- a Rotary Offset under Adaptive. Its ladder runs with the wrap's seam,
  which skips the ring arcs, so only the HSM plan's arcs are read.
Auto is left out: the 3D ladder walks it as Zigzag.

The cube pins in `rest_cube_plunge.rs` prove the fix of the report's
case, which `along_pass` alone fixes. The `dive_link` half is held by its
unit tests (`arc_link_tests.rs`). A cube pin for it alone was dropped: in
272 ring rest cases on the report's cube (three roughs, two rest tools,
four rest stepdowns, three entries), the arc check of `dive_link` never
decided alone.

**Why.** On a 30 mm cube with a step, after a 12.7 mm offset-rings rough,
the 6.35 mm offset-rings rest op with a plunge entry (stepdown 1) dived at
a spot 4.5 mm along the first pass at Z14 and fed back to the pass start.
The chord proof passed against the ring's points, but the ring is walked
on an arc about (15.24, 0) that bows past them, and the link crossed that
arc near (18.55, 0.2). `verify` read the link and the arc as a Crossing at
one depth and held the post. With a ramp entry the same dive spot and
link were posted. The spot is now 0.5 mm further along the pass, and the
post is not held.

**Dropped.**
- To fit the rings' arcs only after the entry is placed. The arc fit and
  its crossing proof (`ring_arcs`) run once per level and do not know the
  dive; moving them would change every ring level's path.
- To walk the crossed pass on its points. `LevelCtx` lends one set of
  arcs to the level's walks; a switch for each pass would be a new state
  that every walk reads.
- The verifier's full pair law (`crossed_pairs`) on the joined level for
  each candidate spot. It is exact, but `along_pass` asks up to 1200
  spots per level; the box-pruned law of the generators answers the same
  for a straight link against an arc at one depth.

**Not covered.** The keep-down link between two passes of a level
(`ladder.rs`, `Link::KeepDown`) still proves its chord against the
planned points only. No case of the probe in the PR crossed there. The
holds that the probe still reads, the same on `main`, are ramps of a rest
leg against ramps of its coarse leg (#7122). The verifier still holds the
post where one of them crosses.

**Cost to change later.** Low: one module, one filter in `along_pass`,
one check in `open_side` and one salt.
