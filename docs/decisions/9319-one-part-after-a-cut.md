## #9319 - After an earlier setup, a copy stands on the first part only when that part meets itself

**Decided:** A copy of a pattern folder that is nearer than the uncut block is wide counted as one on the first plate, with air past the edge of it. An earlier setup can make the part narrower, and then two parts fit there. Now the part as the earlier setups left it is laid over itself with the shift of the copy (`rest::one_part`). Where a patch of the two is solid at one height, they cannot be two parts, and the copy stands on the first one. Else the copy can have a block of its own, uncut.

- One owner for two readers: the program ahead (`rest::copies`) and the rapids at a copy (`operation::rapid_copies`). The law of the holder (`operation::rapid_stack`) stays stricter: after a cut of an earlier setup it takes no copy as one on the first part.
- An operation of an earlier setup that is in a folder is laid on the part at each of its copies, on or off. So a copy that goes on or off changes no proof, and the part is never read larger than it is.
- With no cut in an earlier setup the rule of #9212 stays: the uncut block is the proof.
- The patch is 1 mm to each side, and 0.5 mm high. The column body holds more than the true part at an edge, so one column is no proof.
- What an earlier setup cut beside such a copy does not count there. Two uncut blocks could not stand that near in that setup, so it cut the first part. This is only for a copy that is nearer than the uncut block; further away it counts as before. Its moves still count for the limit of the work, so a program that was too much to read stays so. That is by reading: no job of ours showed a difference.
- An earlier operation that has no path, or no width that the body can read, ends the proof, and so does too much work.

**Why:** The Prime Directive. A tap with a copy 26 away, and a drill at the first place only, went into solid at copy 2, and the program posted.

**What is out of date:** Each member of a folder that is posted at more than its own place, once, as #9281 says. The operations that the proof reads are in its stamp, so a member is made again when one of them changes.

**Considered and dropped:**

- To give each copy a block of its own as soon as an earlier setup cut. A plate that Setup1 only faced or drilled is one plate, and each job on it would be refused.
- To read the second part as cut like the first one. The program does not say it, and an uncut block can stand there.

**Limits:** A column of the body has one bottom and one top. A part like a lying fork, with a gap between its two arms, reads as solid there, and a tongue of a second part that fits in that gap is not seen. The same holds for a slot under an edge. A part that surely fits in the gap of another one counts as a second part.

**Cost to change later:** one module, one reading in the simulation and one mark in the stamp. No stored field and no file format changes.
