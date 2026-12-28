## #8658 - 2D Contour beside a "Do not touch" item: each extra pass of a helix ends on a flat turn of its orbit

**What was decided.** Where #8529 cuts a ring's start, or the bore side's
helix, one stepdown at a time at a new place, each such pass with a helix
now flies its orbit one more time, flat on the pass's plane and in the
helix's own sense. The flat turn goes in right where the helix lands, while
the tool is still on the orbit at the plane; what the pass posted after the
landing (its link to the lead-in, its leads and ring) follows as it was.
The builder's `splice_after` puts the two arcs there. The level after the
pass then reads an orbit that is open down to its plane.

**Kept as main where it would cross (#8807).** Two flat feeds at one Z are
a pair law (a) can read as crossing; the sloped helix of main only grazed
the plane, so it made no such pair. Where a flat feed at the turn's Z runs
through the orbit's circle (the pass's own link to its lead-in, or a lead
or ring that a level before cut at that plane), the turn would add a
crossing pair, and `Warning::Crossing` holds the post. `flat_turn` thus
checks the turn by `crossed_pairs` and does not post it there: that pass
keeps main's helix, and the next level cuts what main cuts. On 76,050
probe paths (169 box places; helix radius 1, 3, 6, 10 and 14 mm; leads
Linear 3, Arc 2 and None; level links Clearance, Retract and Keep down;
five box tops; both helix senses) the head has no crossing pair main
lacks. Of the 573 paths that cut more than 4.05 mm on main, 270 now cut
one stepdown and 303 keep main's depth. The check reads the moves posted
so far; a later pass steps below the planes before it, and the probe found
none that comes back to the turn's Z.

**Why.** A helix lands on its plane with no flat turn. The floor under its
orbit thus slopes up toward the plane above it: half a turn from the
landing point it is half the helix's drop higher. A normal lower level flies
the same helix one stepdown lower, so it cuts one stepdown at each point. But
the next level's helix can cross an earlier band's orbit from the plunge
height. Then `start_plane::lifted_or_fed` feeds it straight down to the plane
of the pass first, and the helix starts there with a flatter turn. It then
cut 4.80 mm with a 4 mm stepdown at plunge height 1 (5.71 mm at plunge
height 3). On a flat floor the same flatter helix cuts one stepdown.

**Dropped.** A flat turn that leaves the orbit where its link to the
lead-in heads out of the circle (the link-only crossings, under half of
them): it posts a new link the "Do not touch" room checks never read. The
same pitch for the stand-in's helix (the drop of the lifted
helix from the plane of the pass): a helix cannot close on its start in less
than one turn, and `contour_bore.rs` is at the 400-line limit. A flat turn
in the stand-in of `start_plane`: that code is shared by every arm and
knows no orbit, and an opened level of a normal path does not need it. A
refusal: the part can be cut safely. A flat turn at the end of the pass,
with a flight back over the orbit (the first version of #8807): when the
pass had gone on to the lead-in, the tool crossed the "Do not touch" item
two more times than before (#8807's review, 174 probe paths).

**Also in the extra passes of #8835.** A Ramp or Plunge entry with a Helix
transition into a new column beside the item is cut one stepdown at a time
since #8835. Those extra passes go through `step_down` too, so each of them
now ends on the flat turn as well, with the same crossing check.

**Not changed here.** The stand-in's flatter helix after a normal level
with no extra pass (no case found in this issue's input).

**Saved projects.** The scoped salt `stamp_8658` takes a 2D Contour with a
"Do not touch" item whose rings can be entered by a helix on the bore side
(a Helix entry or a Helix transition, a side that is not Outside or a chain
row set to Inside). A cache of such a path made before this fix reads Stale
once. Each other operation keeps its stamp.

**Cost to change later.** Low. The flat turn is `flat_turn` in
`contour_avoid_flat_turn.rs`, and only `contour_avoid_start::step_down`
calls it.
`PathBuilder::splice_after` (`crates/cl/src/cl/path_splice.rs`) refuses
where a cycle or a compensated span reads a later move, where the
last cycle spans move `i` itself, or where `more` pushes a cycle or a
compensated span.
