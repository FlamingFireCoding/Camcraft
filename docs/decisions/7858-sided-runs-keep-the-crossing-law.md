## #7858 - 2D Contour: only centre-line passes may cross; a run cut beside its line stays under crossing law (a)

**Decided (unattended, #7858).** This narrows #5811 (`5811-crossing-open-centerline.md`), which let every open run cross.

- Crossing law (a) stands down for a 2D Contour only when each crossing in its path is one centre-line pass over another. A centre-line pass is one whose tool centre rides the drawn or picked line itself.
- Sketch source: a chain with a Left or Right side is cut from beside. Every other open chain rides its line.
- Picked edges: a run on the part rides its line only when no part material stands beside it at any cut level. A run on the stock is always cut from beside.
- An operation can hold both kinds. Then the path is read: a crossing passes only if both passes, leads included, stay farther from every sided line than that line's own ride. In doubt the law stays in force.
- A closed ring in the operation keeps the law in force, as before.

**Why.** The stand-down was set for each operation without a closed ring, but a run cut beside its line holds a wall. Two such runs on the stock, whose passes cross near an inside corner, cut 2 mm into each other's wall, and the program posted with no warning. On a sketch, two sided chains whose leads cross in clear air posted too: the wall checks have nothing to say there.

**Dropped.**

- "No item is sided", as the review proposed. It is right for an all-sided operation, but a plus-shaped slot beside one sided chain posts today and would be refused.
- `false` for all picked edges. Edges under the lowest cut level are ridden on their own line, and two of those may cross.
- Move indices of the centre-line passes in `VerifyContext`. Later stages can insert moves, and a shifted index would excuse the wrong pass.

**Cost to change later:** low. One module (`machining2d::contour_open_cross`) and two call sites; `VerifyContext` did not change.
