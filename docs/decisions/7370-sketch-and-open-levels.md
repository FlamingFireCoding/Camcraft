## #7370 - A sketch contour, an open boundary and an open run read the stock along the plan, within two bounds

**Decision.** A 2D Contour on a DXF sketch, under an open boundary, or with open runs among its picks now reads the stock at the start along the plan (`LevelStock::new_source_along`), as the listed settings of picked closed rings do (PR #8237). It does so only where all of this holds. Each other job keeps the read over the box, and its moves.

| Bound | On | Off |
|---|---|---|
| Settings | the Contour row of `top_stock/along_list.rs`, with a Plunge entry too | each other value, and any stated transition |
| Depth of the first plan under Top Z | at most one stepdown and at most one tool radius | deeper |
| Parts | no move of the first plan cuts into a part of the setup | one does |
| Side | no ring that is cut from its inside | a sketch chain with side Inside; rings with open runs that resolve to Inside |
| Area controls | none; or the open boundary alone | offset, extension, any other boundary, Do not touch |

**Why the bounds.** A lower first level takes away the pass at Top, and faults of the generator then show under it. A comparison of generated jobs against `main` found, one bound at a time: new axial dives and new warnings under a stated transition; bites over the stepdown and `PlungeTooDeep` where the plan goes deep under Top; new gouge warnings on a drawing whose path cuts into the part. A loss of any kind narrowed the list. A Plunge entry is on here, because within these bounds the comparison found no loss for it, and the input of the issue has that entry.

**Measured.** Two runs of 30000 generated jobs each, this change against `main`, each move walked on a 0.25 mm height grid left by the operations ahead. The jobs: sketch circles, squares, hexagons, rounded and L outlines, open arcs and lines (mm and inch), open boundaries, open model runs, rings with runs; round, square and half-disc parts; flat and bull-nose tools of 2 to 12 mm; all four entries and level links; stepdowns 0.4 to 17 mm; depths under Top of 0.5 to 16.5 mm.

| Run | Same moves, notes and warnings | No level at Top now | Worse | Jobs lost |
|---|---|---|---|---|
| 1 | 29479 | 521 | 0 | 0 |
| 2 | 29456 | 544 | 0 | 0 |

"Worse" is: a deeper bite over the stepdown, a deeper straight descent or rapid into stock, a warning that `main` does not give, or no level at Top with stock over Top under the path. The zeros are for these jobs only; a rim thinner than a cell can be missed. With the sweep read switched to "no stock" on purpose, 558 of 8000 jobs were worse.

**Cost.** The read of the parts clips only the facets that stand over a move, in the box of its sweep. A drawn ring of 720 points beside a model of 320,000 facets takes 0.5 s, and 0.2 s with the read over the box (release build). Without this, 45,000 facets took more than 200 s.

**Stamp.** `stamp_7370` writes a second salt, when an operation that cuts is ahead, for a Contour of these settings on a sketch chain or layer, a picked edge chain, or an open boundary. Those caches read Stale once. The stamp does not know the depth of the plan or the tool kind, and a picked edge chain can be a closed ring, so it covers more than the read.

**Left.** 2D Offset, 2D Adaptive and Circular do not change. Deeper jobs, jobs with a stated transition, and the settings that are not listed keep the box read.
