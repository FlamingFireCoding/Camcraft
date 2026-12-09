## #6323 follow-up - Rotary Flow reads the setup's stock for its exit

Provenance: our own decision record; nothing of vendor binaries.

**Decided:** the Rotary Flow arm of `generate.rs` calls
`rotary_flow_over(.., stock_facets.as_deref(), ..)` in place of
`rotary_flow(..)`. The exit (after the last pass, and between bands) then
feeds out to the stock's radius plus one tool diameter and rapids from there
to clearance, the law of `6323-flow-exit-feed.md`. No new stock read is added:
`stock_facets` is the setup's stock mesh the arm already holds (the same
value `rotary_parallel_over_stated` and the plunge audit read), or the
carried in-process stock when an earlier op left one.

**How the radius is read:** the kernel takes the largest distance of any
stock vertex from `ax`, the line it turns the part about (never less than the
part's own radius). Distance from a line is convex, so over a polyhedron it
is largest at a vertex. That number is therefore the radius of the smallest
cylinder about the line that holds the whole stock mesh:

- cylinder stock coaxial with the line: its own radius;
- box stock, or any stock off the line: the farthest corner;
- no stock entity (or the stock is the op's own source): none, and the exit
  feeds all the way to clearance as before.

The tessellated cylinder's vertices stand on the stated radius, so the read
is never smaller than the stated stock. No rapid starts inside material
(Prime Directive). The 3+2 frame does not apply: a picked selection is
refused under a tilt, so the part and the stock share the world frame here.

**Readings (the reporter's `flowTest.camproj`, `cache_gz` removed):** d44.001
cylinder stock, 0.1 mm off the A line. Before: the last pass ends at
ball-centre radius 16.262 and one feed runs to 46.900 (clearance). After: a
feed to 25.275 (enclosing radius 22.100 + the 1/8 in ball's diameter 3.175),
then a rapid to 46.900. Verify reports no finding either way; the post is
still refused only by the #6324 arc-turns-A check (#6335 fixes it).

**Tests:** `crates/app/tests/rotary_field_parity/flow_stock_exit.rs`, in the
rotary directory suite: a coaxial cylinder (Lift and Spiral), a box 1 mm off
the line (farthest corner), and no stock (feed to clearance, unchanged).

**Dropped:** a separate stock read in the Rotary Flow arm (a second source of
the same mesh); the stock's AABB (`stock_aabb`) - its corners overstate a
cylinder and give no gain over the exact vertex read; passing the part as the
stock when the source is the stock (Rotary Flow takes picked chains, so this
case does not arise).

**Growth past 400 lines:** `generate.rs` gains two comment lines on the one
call it changes; the arm is #6091's and is not split here.
