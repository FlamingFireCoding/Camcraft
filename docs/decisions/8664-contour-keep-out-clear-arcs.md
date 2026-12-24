## #8664 - 2D Contour beside a "Do not touch" item: each clear arc stays an arc

**What was decided.** When one fitted arc of a 2D Contour piece touches the
keep-out of a "Do not touch" item, `safe_walk` no longer turns every arc of
that piece into its chords. A chord that comes near the keep-out stays a
line. Arcs are fitted again on each run of the other chords. Then each arc
that touches the keep-out, or that comes nearer to it than the piece's own
least chord gap plus 0.05 mm, goes back to its chords. All other arcs stay.
"Near" means within that least gap plus 0.05 mm and the arc tolerance. A
walk whose fitted arcs are all clear is not changed.

**Why.** A piece that is cut by an item starts and ends at the keep-out. Its
first fitted arc thus often touches it, and the old rule posted the whole
piece as points. On the input of the issue (a 60 mm plate with a bowed wall
of R40, an item on the bowed wall) each level posted 153 lines and no arc
on main. With the fix each level posts 5 lines and 2 arcs.

**Never nearer than main.** The gap is exact: the distance of each chord
and of each arc to each edge of the keep-out's loops, with no sampling. An
arc is kept only if its gap is at least the piece's least chord gap plus
0.05 mm. Thus a kept arc is never the nearest place of the piece to the
item, and the path keeps main's least clearance. The 0.05 mm covers the
polygon error of the keep-out region against the item. The full-tool
verification of the item (`finalize_avoid`) still runs on the whole path.

**Dropped.** Keep an arc where it is clear only: an arc bows to the air side
of its chords, and beside an item it can come up to the tolerance nearer to
the item than main's chords. Sample the arc for its gap: a sample can miss
the nearest point.

**Saved projects.** A 2D Contour with a "Do not touch" item takes a scoped
salt in its stamp (`stamp_8664.rs`, called in `stamp_salts.rs`). A path
saved before this fix can hold the short lines, so it reads Stale one time.
Each such contour is salted: only the full plan shows which piece's arcs
touch the keep-out. Dropped: a new `GENERATOR_OUTPUT_VERSION`, because it
makes each saved path of each operation Stale.

**Cost to change later.** Low. The rule is in `contour_avoid_arcs.rs`, and
only `safe_walk` calls it.
