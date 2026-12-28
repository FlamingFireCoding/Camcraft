## #8664 - 2D Contour beside a "Do not touch" item: arcs are fitted again on the chords of an arc that touches

**What was decided.** Since #8600 a 2D Contour piece keeps each fitted arc that
is clear of the keep-out of a "Do not touch" item, and an arc that touches it
runs through its points. Now arcs are fitted again on those points, on each run
of chords that is not near the item. A new arc stays only if it is clear of the
keep-out and does not bring the path nearer to any item than the walk of #8600
is. The arcs that the walk of #8600 has stay as they are. A walk whose fitted
arcs are all clear is not changed.

**Why.** A piece that is cut by an item starts and ends at the keep-out. Its
first and its last arc thus often touch it, and they are long: on the input of
the issue (a 60 mm plate with a bowed wall of R40, an item on the bowed wall)
the bowed wall is one arc on each side of the item. Before this fix, since #8600,
that was 78 lines on each level (153 lines before #8600). With the fix each level posts 5 lines and 2 arcs.

**This changes one part of the decision of #8600.** Its list of dropped options
has "to fit the arcs again on each side of the item: a new fit can join points
in a different way, and gives no more than to keep the arcs that are clear". On
a bowed wall it gives more: the arc that touches is most of the wall. The first
reason is met here: each run is fitted alone, a fit that does not follow the
points of its run is not used, and each new arc has the tests below. The rest
of #8600 stays, also its rule for saved paths (last paragraph).

**Never nearer than the walk of #8600, item by item (#8738).** Two tests:

- **In the plane.** The gap is exact: the distance of each line and of each arc
  to each edge of the keep-out, with no sampling. It is taken for each item's
  own keep-out: a new arc stays only if, for each item, its gap to that item's
  keep-out is at least the walk's least gap to that same keep-out plus a margin.
  A chord that comes within that floor plus the arc tolerance is not fitted
  again. The margin covers the facets of the keep-out polygon: a large circle
  has 63 sides, so the polygon reaches up to about 0.00125 x the radius past the
  true keep-out over a flat side, and almost not at all in the middle of a facet
  (`AvoidSpec::keepout_slack`, a bound for the widest atom plus the standoff).
  The margin is the larger of 0.05 mm and that bound: it rises once the widest
  atom's radius plus the clearance plus the pad passes 39.96 mm.
- **In 3D.** The keep-out of a sloped or a stepped item reaches further out than
  the facets: the part of the item that is under the tip by less than the
  clearance is widened by the full radius of the tool, up to about 0.42 x the
  clearance too much. Then the place that is nearest in the plane is not the
  nearest one in 3D. (A pre-read of #8738 found this with a wedge: an arc on its
  upright side was 0.0099 mm nearer than the chords.) So each new arc is also
  tried with the full-tool verifier (`AvoidSpec::hits_named`), with the clearance
  set to the true gap that the walk itself has at its place nearest to the item.
  An arc that is nearer than that goes back to its chords.

An item that has no keep-out at a level is not in these tests: the tool clears
it there at each place. The full-tool verification of the item
(`finalize_avoid`) still runs on the whole path.

**Cost.** The keep-out of each item (`ItemKeepouts`) is built only when the
fitted walk of a piece touches the keep-out, once per Z, and kept for the other
pieces and rings at that Z; with one item it is the keep-out itself. The 3D test
runs only when an arc has passed the test in the plane.

The 3D gap is a bisection on the verifier's clearance. The verifier is slow for a
facet that is nearer than the clearance, and quick for one that is not. So the
search starts at the gap to the nearest facet alone, and each step with a hit
drops the facets that it did not hit. That is safe: each later step has a smaller
clearance than the last step with a hit, also one that goes up again, and a facet
with no hit at a clearance has none at a smaller one. The gap found is asked once
more of all the facets, and a new arc is always tried against all of them. Time
on one core (release build, `main` and this rule): a bowed plate with 4 clamps of
100 facets 0.35 s and 0.48 s, with 6 sloped clamps of 100 facets 0.46 s and
0.58 s; 24 items of 800 to 1,600 facets and 10 levels 33 to 60 s and 49 to 97 s
(at most 1.8 times).

**Repeated passes.** A piece that starts or runs where the levels above left
stock is cut one stepdown at a time (#8397). That proof reads the posted cuts to
0.02 mm (#8864). Beside a sloped item the piece ends at a different place on
each level, so the arcs of two levels can differ by up to the arc tolerance.
At the default tolerance (0.01 mm) that is inside 0.02 mm. At a tolerance above
0.02 mm the proof can fail, and the level above is then cut again: safe, but
longer. The walk of #8600 has the same effect where an arc of one level is
chords on the next one, and it has it more often: on a grid of upright
and sloped items the new arcs added such a pass on 4 paths and removed one on 53.

**Dropped.** Use this rule in place of the walk of #8600: that walk keeps an arc
that is nearer to an item than its chords, and also an arc that is further away,
so a walk without its arcs can be nearer to an item than `main`. To start from
that walk never is. Sample the arc for its gap: a sample can miss the nearest
point. One floor for all items (the first head of #8738): an arc beside a second
item was held to the least gap of the item that cuts the piece (about 0), so it
came up to the tolerance nearer to the second item. One floor per loop of the
keep-out: two items whose keep-outs merge into one loop share a floor again. One
floor per edge: an item is the union of its edges, so an arc nearer to one edge
than that edge's own least gap is still safe while another edge of the same item
is nearer; that rule sent every arc of a cut ring to chords.

**Saved paths.** No stamp salt, as #8600 decided for the same arcs (#8889): the
old path is in tolerance and clear of the item, and only longer. A saved 2D
Contour beside an item keeps its short lines until the user generates it again.

**Cost to change later.** Low. The rule is in `contour_avoid_arcs.rs` and
`contour_avoid_gap3.rs`, and only `safe_walk` calls it; the keep-outs per item
ride `AvoidSink` (`ItemKeepouts`), and `contour_avoid_emit.rs` only names the Z.
