# generic-vmc — open 3-axis VMC machine model

A generic 3-axis vertical machining centre for the CamCraft simulator,
written from scratch so the project ships no vendor geometry.

## Provenance (clean-room)

Every mesh in this folder is original geometry, authored from scratch in
the parametric CAD source `generic-vmc.sc` (SolidCraft design: six solid
bodies, user parameters `TravelX`, `TravelY`, `TravelZ`). No vendor
model, mesh, drawing or documentation was copied, adapted or traced. The
only references were public conventions:

- RS-274 / ISO 841 axis lettering and direction sense
- the moving-table architecture common to vertical machining centres
- CamCraft's own machine-model grammar (`assets/machines/AGENTS.md`)

All dimensions (2300 x 2000 mm bed, 1600 x 400 mm table, 1200 mm
column, travels X 1270, Y 508, Z 635 mm) are the author's own choice;
they carry no vendor claim and no trade dress. The travel values are
round metric numbers, not any maker's spec.

## Layout

- `generic-vmc.urdf` — kinematic tree (SI units; meshes scale 0.001)
- `base.stl`, `column.stl` — bed link (mm, world coordinates at machine
  zero)
- `saddle.stl` — saddle (Y slide)
- `table.stl` — table (X slide)
- `head.stl`, `spindle.stl` — head link (Z slide) and spindle link
- `generic-vmc.sc` — editable parametric CAD source of all the above

Use with `camcraft-sim check --machine ../generic-vmc.mch` (the `.mch`
sits one folder up and points here through its `urdf.file`).

## Poses and limits

Machine zero (X0 Y0 Z0) is the modeled pose: table centred on the
saddle, saddle mid-stroke on the bed, head at the top of the Z stroke
(machine Z0 = top of travel, `safe_retract 0.0`). Program X and Y bands
are the full stroke each way (`-L..L`, per the `.mch` travel law). Z0 is
the top of travel: a setup whose work origin sits below machine Z0
states that distance as the Z joint entry's `"zero"` in the `.mch`
(e.g. `"Z": { "joint": "z_head", "zero": -580.0 }` for a work origin
580 mm below machine zero).

Collision facts (computed, at the modeled extreme poses): the saddle
sweeps its full 508 mm stroke with 42 mm of clearance to the column face
and 42 mm to the bed edge; the spindle nose at Z -635 reaches 55 mm
below the table top and is XY-clear of the table by 235 mm.
