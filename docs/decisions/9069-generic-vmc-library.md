## #9069 - Register the clean-room generic 3-axis VMC (generic-vmc) in the machine library

**What was decided.**

- The machine model poses X and Y at mid-stroke: the table sits centred
  on the saddle and the saddle mid-stroke on the bed. The `.mch` keeps
  the travel law of `assets/machines/AGENTS.md`: the full stroke each
  way (`-L..L`), so a program is judged over the whole stroke and the
  modeled pose is only the URDF joint zero, never the limit band.
- Machine Z0 is the top of travel (`safe_retract: 0.0`, as every shipped
  Tormach file and `vmc.mch`). The work origin sits below machine Z0 on
  a real set-up, so the Z joint entry's `"zero"` in the `.mch` `urdf`
  block is the work-origin knob: a set-up states its distance below
  machine zero there (the check run for this PR uses `--wcs G54=0,400,-580`
  with the Z joint zero at 0; a `.mch` that bakes in one work origin
  would refuse every other set-up, so the shipped file states `zero: 0`
  and the WCS comes from the check's `--wcs`).
- The library entry is named "Generic VMC 3-axis (URDF model)" so the
  picker shows both what it is and what makes it different from
  "VMC 3-axis" (the plain default, no URDF).
- The URDF folder ships inside `assets/machines/generic-vmc/` and needs
  no packaging change: `xtask/src/release_pack.rs` copies
  `assets/machines` whole (`ASSET_DIRS`), so the URDF and STLs ride the
  existing staging. Only the `.mch` text is compiled in (`embedded()`),
  which is the existing law: the URDF and meshes are read from disk
  beside the `.mch`.
- `preview.png` ships in the folder: it is the rendered preview of the
  model, refreshed with the detailed second pass (below). Nothing reads
  it in code yet; it documents the model for the PR and future machine
  previews.

**Why.**

- Mid-stroke X/Y gives the collision sweep its worst-case reach in both
  directions with one pose, and matches the `.mch` travel law (a
  machine-frame band like `-500..0` refuses legal programs, #457).
- Z0 at top of travel follows the shipped `safe_retract: 0.0` law and
  keeps the model honest about what the file can know: the file cannot
  know the work offset, so the work origin is a set-up fact, not a
  machine fact.
- The registration itself is one `MACHINES` line plus one `embedded()`
  line, per `assets/machines/AGENTS.md` "Registering a library machine".
- The model went through a second, detailed pass before the PR: the six
  first-pass bodies gained way rails (Y and Z rails on the bed, X rails
  on the saddle), servo motor housings (column, X nut housing, head), a
  pendant arm and pendant, a spindle flange and nose, and a table with
  six T-slots cut in - 19 meshes over the four links (bed, saddle,
  table, head/spindle). The kinematics, frames, travels and the `.mch`
  `urdf` block are unchanged, and the detail parts only touch their
  carrier body at machine zero, so no clearance reading moved (0
  overlaps; the sim checks pass as before).

**What was considered and dropped.**

- Baking the G54 work origin into the `.mch` as a `zero` offset:
  dropped, it would tie the machine file to one set-up.
- A `body` per part (#2591) instead of a URDF: dropped, the URDF block
  (#3638) is the newer law and `urdf` and per-part `body` refuse together.
- Shipping the first-pass six-body model: dropped in favour of the
  detailed second pass (T-slots, way rails, servo housings, pendant);
  same kinematics and frames, so the `.mch` and the pins did not move.

**What it would cost to change later.**

- Re-posing X/Y away from mid-stroke changes the URDF joint zeros only;
  the `.mch` travel bands do not move. A different Z0 convention changes
  every stated `zero` and the README's pose section.
