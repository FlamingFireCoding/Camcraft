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

The question is the generators' crossing law for moves not yet posted
(`seg_crosses_prior`) at the level's plane. A scoped salt (`stamp_8650`)
makes a cache of an Offset rings, Waterline or Adaptive 3D Pocket off the
shell read Stale once. Auto is left out: the 3D ladder walks it as Zigzag.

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

**Cost to change later.** Low: one module, one filter in `along_pass`
and one salt.
