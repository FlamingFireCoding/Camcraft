## #8664 - 2D Contour beside a "Do not touch" item: each clear arc stays an arc

**What was decided.** When one fitted arc of a 2D Contour piece touches the
keep-out of a "Do not touch" item, `safe_walk` no longer turns every arc of
that piece into its chords. A chord that comes near the keep-out stays a
line. Arcs are fitted again on each run of the other chords. Then each arc
that touches the keep-out, or that comes nearer to it than the piece's own
least chord gap plus the margin, goes back to its chords. All other arcs
stay. "Near" means within that least gap plus the margin and the arc
tolerance. The margin is 0.05 mm, or more for a wide tool (below). A
walk whose fitted arcs are all clear is not changed.

**Why.** A piece that is cut by an item starts and ends at the keep-out. Its
first fitted arc thus often touches it, and the old rule posted the whole
piece as points. On the input of the issue (a 60 mm plate with a bowed wall
of R40, an item on the bowed wall) each level posted 153 lines and no arc
on main. With the fix each level posts 5 lines and 2 arcs.

**Never nearer than main, item by item (#8738).** The gap is exact: the
distance of each chord and of each arc to each edge of the keep-out, with no
sampling. It is taken for each item's own keep-out: an arc is kept only if,
for each item, its gap to that item's keep-out is at least the piece's least
chord gap to that same keep-out plus the margin. Thus a kept arc is never
the nearest place of the piece to any item, and the path keeps main's least
clearance to each item, not only to all items together. The margin covers
the polygon error of the keep-out region against the item: a point's true
gap is at least its gap to the polygon and at most that plus the error.
That error grows with the radius of the flute, shank or holder that reaches
the item: a large circle has 63 sides, so the polygon reaches up to about
0.00125 x the radius past the true keep-out over a flat side, and almost
not at all in the middle of a facet (`AvoidSpec::keepout_slack`, a bound
for the widest atom plus the standoff). The margin is the larger of
0.05 mm and that bound: it rises once the widest atom's radius plus the
clearance plus the pad passes 39.96 mm, so a large clearance raises it too
(a pre-read found, with a fixed 0.05 mm and a holder of R64, an arc
0.2505 mm from the item where main's nearest chord was 0.2772 mm). Below
that sum the path is the same to the byte. Dropped: the true gap to the item (an exact offset of each atom
in place of the polygon), a second geometry for one comparison. The full-tool
verification of the item (`finalize_avoid`) still runs on the whole path.
The keep-out of each item (`ItemKeepouts`) is built only when the fitted
walk of a piece touches the keep-out, once per Z, and kept for the other
pieces and rings at that Z; with one item it is the keep-out itself.

**Cost.** Built on every ring and level, the keep-outs per item cost 16 to
26 % more time with 8 to 32 items (release, Outside ring R40 at 256
facets, stepdown 1, 11 levels, one cylinder item cutting the ring: 24
items × 400 facets took 104.4 s against 84.0 s on main). Built only when
needed, the same inputs take main's time again (83.9 s; 8 × 64 facets
4.11 s against 4.80 s; 32 × 16 facets 3.60 s against 4.21 s), with the
same path to the byte. A job where a piece on each level needs them still
builds each item's keep-out once per Z.

**Dropped.** Keep an arc where it is clear only: an arc bows to the air side
of its chords, and beside an item it can come up to the tolerance nearer to
the item than main's chords. Sample the arc for its gap: a sample can miss
the nearest point. One floor for all items (the first head of #8738): an
arc beside a second item was held to the least chord gap of the item that
cuts the piece (about 0), so it came up to the tolerance nearer to the
second item than main (0.0067 mm in the pre-review). One floor per loop of
the keep-out: two items whose keep-outs merge into one loop share a floor
again (our probe found such a case on a wavy wall, 0.0004 mm). One floor
per edge: an item is the union of its edges, so an arc nearer to one edge
than that edge's own least chord gap is still safe while another edge of
the same item is nearer; that rule sent every arc of a cut ring to chords.

**Saved projects.** A 2D Contour with a "Do not touch" item takes a scoped
salt in its stamp (`stamp_8664.rs`, called in `stamp_salts.rs`). A path
saved before this fix can hold the short lines, so it reads Stale one time.
Each such contour is salted: only the full plan shows which piece's arcs
touch the keep-out. Dropped: a new `GENERATOR_OUTPUT_VERSION`, because it
makes each saved path of each operation Stale.

**Cost to change later.** Low. The rule is in `contour_avoid_arcs.rs`, and
only `safe_walk` calls it; the keep-outs per item ride `AvoidSink`
(`ItemKeepouts`), and `contour_avoid_emit.rs` only names the Z.
