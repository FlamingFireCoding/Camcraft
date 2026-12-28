# #5172, #225: one spindle speed on the operation page

**Chosen.** The Tool group of the operation page is one block: the tool, its number and size, the
door to the library, one spindle speed with the surface speed beside it, the coolant and the feed.
The speed field shows what the program commands (`posted_rpm_in`). A number that is typed there is
the operation's own. The field of the tool's speed is gone from the page; the tool library has it.

**Why.** Two fields with almost one name stood under each other. The first one wrote the tool and so
each other operation of it. A user who wants another speed for one cut could type it in the wrong
field. Before a start a machinist reads the tool, S, F and the coolant: they stand together now.

**Kinds without a field.** A tapping cycle refuses a speed of the operation, so the page shows the
speed of the tool with a link to it. A turning operation at constant surface speed shows G96 with its
limit; "Use fixed rpm" gives the field. The surface speed of a fixed turning speed is read at the
swing of the stock, not at the size of the insert.

**The number of the tool** is the one of the program. Where the post would refuse it (two tools with
one number, a pocket that the machine keeps, a number past the tool table) the line has none.

**Dropped.** A second field for the speed of the tool; the rows "Surface speed (Vc)", "Suggested",
"Suggested spindle speed" and "Suggested feed" (one line with a mark, its details on hover).
