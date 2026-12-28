## #9289 - The cutter's rapid law reads the true circle of a round stock

**What was decided.** Law (d) (`RapidInStock`) reads an upright round stock at
its true circle. The mesh of a round is a polygon of 32 sides with its corners
on the circle, so metal stands outside each side: 0.24 mm at 100 mm, 0.72 mm at
300 mm. A sample of the cutter in that sliver is in stock now.

- `RoundStock` (`verify/round_stock.rs`) finds the circle from the outline
  itself: one loop, with each side at 0.99 or more of the radius of the corners.
  `VerifyContext::analytic_stock` says that the stock is a declared shape, so a
  model that really is a polygon stays as it is.
- The cutter is read at samples, 22.5 degrees apart on its rim, so a contact
  between two of them was missed: by the calculation on #9316, almost 0.5 mm for
  a 50 mm cutter. The nearest point of a circle is known, so each ring gets one
  more sample toward the axis, and a rapid across one more station, the nearest
  to the axis. What remains is the gouge tolerance.
- The re-reads that clear a rapid by the solids under the tool read the mesh of
  the round made wider until it holds the circle. Without it, a low part under
  the tool cleared the same rapid again. They read the mesh itself beside it: on a
  round that leans, the wider solid alone has a flatter top and stands lower.
- The re-read of a rapid down on the grid of the cuts ahead is wider by one cell
  diagonal where the contact with the circle is thinner than that. The grid has a
  column only where its centre is in the round, so such a sliver read as air: with
  a cut ahead anywhere, a drill with one hole posted while it went 0.05 to 0.2 mm
  into uncut stock. A deeper dive, for example down an open bore, keeps its read.
- A stored path on a declared cylinder with a tip height under the top reads
  Stale one time (`stamp_9289`). For a drill, the plane that it rapids down to
  counts, also when its hop is over the stock. A path on a box keeps its stamp.

**Why.** The error is sideways only: the flat top of an upright round is exact.
So the footprint of the stock grows, and neither the radius of the tool nor a
height does. A tool in a channel that its own cuts opened, or level with the top
of the round, keeps its verdict. Because the circle is exact, a hop that is
clear by 0.05 mm at a corner of the mesh posts too.

**Considered and dropped.**

- The error in `model_excess`: that number also lowers the tool and tightens
  other laws, so it holds clear jobs (the table on #9258).
- The outline grown by the error on all sides: it holds a clear hop at each
  corner of the mesh.
- All corners at one radius, so that a round that leans is read as before: it
  posts leaning jobs that are in the metal, which the circle holds.
- More samples on the rim: slower for each stock, and a bound remains.
- A finer mesh for each round stock: it changes the simulation, the display and
  each stored stamp, and an error remains.
- The number read from the stock of the setup: with a carried stock it can be
  the stock of a different setup. The outline is what the law reads.

**Limits.** A round that lies on its side reads as before (#9335). A flat round that
leans by a few degrees is read as an upright one with the largest radius of its
shadow: that holds the metal, and it also holds a hop that is clear by less than
the difference (0.8 mm for 500 x 60 mm at 3 degrees). A tool that leans is read
again on the mesh (`rapids_posed`), as before. A rapid down at the rim, less than
one cell diagonal in the round, is held also where a cut ahead opened that place,
if the cut is not wider than the tool by about one and a half diagonals on each
side (0.8 mm for a 6 mm tool): the grid cannot prove that air (#9337). A round that comes
from a setup before with a cut there is judged as a box over its grid, so nothing
here reads its circle (#9336). The laws for a feed and
for the shank and the holder read the mesh as before too: the holder on a rapid is
#9258.

**Cost to change later.** Small: one module, one field and one salt.
