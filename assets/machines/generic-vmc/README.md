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
- Bed link: `base.stl`, `column.stl`, `yrail_left/right.stl` (saddle
  ways), `zrail_left/right.stl` (head ways), `column_motor.stl` (Z
  servo), `pendant_arm.stl` + `pendant.stl` (control station)
- Saddle link: `saddle.stl`, `xrail_a/b.stl` (table ways),
  `nut_housing.stl` (X ballscrew nut)
- Table link: `table.stl` — six T-slots, 18 mm wide, cut the full length
- Head link: `head.stl`, `head_motor.stl` (Z-axis servo cap)
- Spindle link: `spindle.stl` (cartridge), `spindle_flange.stl`,
  `spindle_nose.stl`
- `generic-vmc.sc` — editable parametric CAD source of all the above
  (user parameters `TravelX`, `TravelY`, `TravelZ`)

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
sweeps its full 508 mm stroke with 12 mm of clearance to the column
way-rails and 32 mm to the bed edge, staying on its ways at both ends;
the table keeps at least 380 mm of rail engagement at the ends of its
1270 mm stroke; the spindle nose at Z -635 reaches 170 mm below the
table top (775 mm) and is XY-clear of the table by 395 mm; the head
bottom at Z -635 stays 90 mm above the table top.
