## #4760 - Kernel Offset rings: a spiral for each piece of a centre area

**Decided:** when the cutter-centre area of kernel Offset rings is more
than one piece and has no island, the load stage plans each piece as the
spiral of a one-piece area (the same level law, level tree, walk and
traced revolutions as before), ending on the seam of that piece's wall
ring, which is cut next as one lap. The pieces are cut in the order of
their wall rings in the ordered guide set. The hop from one piece's wall
ring to the next piece's core is left to the link stage, as for the lobes
of one piece (a stay where proved, else a lift). The completeness guard
(the spiral leaves no area uncut that the rings cut) and the load reads
run on the whole plan, once. An island (a hole in the centre area), or an
empty area, still gives the named fallback "offset rings one by one"; the
reason text is now "the area has an island, or no piece".

**Why:** each piece's spiral is the one-piece plan on that piece alone, so
it keeps the stepover law and stays in its own piece, and a one-piece area
runs exactly the code it ran before (its piece is the area itself, its
wall ring is matched against its one loop as before), so one-piece output
is byte-identical. The wall-ring order of the guide is the order that the
order stage already chose for the rings of the pieces.

**Dropped:** ordering the pieces by the shortest hop between them (the
order stage owns the order; the guide order is its result); one spiral
that crosses from piece to piece (there is no area between the pieces to
cut through); a separate reason for the empty area (it was folded into the
old reason before, and stays folded).

**Cost to change later:** low. `spiral_piece.rs` holds the plan of one
piece; `spiral.rs` only splits the area, orders the pieces and joins their
cuts, marks and breaks.
