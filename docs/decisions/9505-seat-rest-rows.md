## #9505 - the small grip is read at the face of the steel (PR 1)

**Decided.**

- A contact is judged at the face: the outermost point of the stock at that
  steel. The flat part is read from the width at 0.0005, 0.002 and 0.008 mm
  behind it (`seat_check_face.rs`), with Aitken's delta-squared. A flat keeps its
  width; a bevel and a rounded corner are taken off; a contact that begins at a
  point has no flat. A flat of 0.015 mm or more is said with its length.
- A contact with no flat is a line only when the body behind is wide and holds a
  round of 0.9 mm at most 2 mm behind the point. A step of more than 0.02 mm ends
  the surface. A third width, over 1.0 mm at 2.0 mm, covers an edge of 30 degrees.
- The round of a model is a facet only when no point of it stands further from the
  circle than its own flat says.
- The jaws of a vise are read over the height too.
- A chuck counts only what is within 0.002 mm of the outermost stock at a jaw.
- A top whose two shadows are wide is looked over for a round of 0.9 mm. With
  none in it, the thickness of its thickest place is judged in that direction.
- No other finding changes: only `fixture_grip_small` is added or removed.

**Dropped.** To take off what the film adds from two depths: one formula is right
for a bevel and another for a rounded corner. Three depths give both.

**Limits, named.**

1. A flat with a bevel of 30 degrees or less at each side, each about as wide as
   the flat, is a round of 12 facets. Silent.
2. A round model under 12 facets or under 2 mm, and a narrow oval (tip radius
   under about 2.2 mm), can get a needless warning.
3. An edge under 30 degrees can get a needless warning.
4. A cut stock: a leg under one cell (0.625 mm) is lost before the seat check, and
   the fit closes on the wide part. Silent. It gets its own issue.
5. A cut stock: a contact under 0.03125 mm alone is "not known".
6. A cut stock: ribs that no column joins count as scrap; the length is too small.
7. A cut stock: a thin contact at an angle on a top is read in two directions only
   and can be silent.
8. A contact on a top over 10,000 mm2 is not looked over for a thin part. A thin
   part under 0.2 mm can fall between the places.

**Cost to change later.** Small: the constants are in `seat_check_face.rs`,
`seat_check_scan.rs` and `seat_check_region.rs`.
