## #8658 - 2D Contour beside a "Do not touch" item: each extra pass of a helix ends on a flat turn of its orbit

**What was decided.** Where #8529 cuts a ring's start, or the bore side's
helix, one stepdown at a time at a new place, each such pass with a helix
now flies its orbit one more time, flat on the pass's plane. When the pass
has gone on from the orbit (its link to the lead-in, its ring), the tool
goes back over the orbit at the traverse plane. It rapids down to the plunge
height over the plane, where the helix has cut the column already. It feeds
down to the plane and then flies the circle in the helix's own sense. The
level after the pass then reads an orbit that is open down to its plane.

**Why.** A helix lands on its plane with no flat turn. The floor under its
orbit thus slopes up toward the plane above it: half a turn from the
landing point it is half the helix's drop higher. A normal lower level flies
the same helix one stepdown lower, so it cuts one stepdown at each point. But
the next level's helix can cross an earlier band's orbit from the plunge
height. Then `start_plane::lifted_or_fed` feeds it straight down to the plane
of the pass first, and the helix starts there with a flatter turn. It then
cut 4.80 mm with a 4 mm stepdown at plunge height 1 (5.71 mm at plunge
height 3). On a flat floor the same flatter helix cuts one stepdown.

**Dropped.** The same pitch for the stand-in's helix (the drop of the lifted
helix from the plane of the pass): a helix cannot close on its start in less
than one turn, and `contour_bore.rs` is at the 400-line limit. A flat turn
in the stand-in of `start_plane`: that code is shared by every arm and
knows no orbit, and an opened level of a normal path does not need it. A
refusal: the part can be cut safely.

**Not changed here.** The stand-in's flatter helix after a normal level
with no extra pass (no case found in this issue's input). The Arc entry
(#8537).

**Saved projects.** The scoped salt `stamp_8658` takes a 2D Contour with a
"Do not touch" item whose rings can be entered by a helix on the bore side
(a Helix entry or a Helix transition, a side that is not Outside or a chain
row set to Inside). A cache of such a path made before this fix reads Stale
once. Each other operation keeps its stamp.

**Cost to change later.** Low. The flat turn is `flat_turn` in
`contour_avoid_start.rs`, and only `step_down` calls it.
