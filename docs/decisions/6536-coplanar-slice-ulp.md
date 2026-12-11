# Decision 6536: Snap sub-nanometre Z scatter onto the slice plane in `slice_with`

- **Issue:** #6536
- **Date:** 2026-12-11
- **Status:** Accepted

## Context

`slice::slice_with` (`crates/geometry/src/geometry/slice.rs`) intersects mesh triangles with a horizontal plane `Z = z` using the half-open edge straddle rule `lo.z < z && hi.z >= z`.

When a flat horizontal face at `Z = z` undergoes a rigid quaternion alignment (e.g. a 90° `part_alignment` on a box with non-dyadic dimensions such as `10.1 mm`) or STEP tessellation, its coplanar vertices scatter by `±1 ULP` (`~1e-15..1e-12 mm`) around `z`. On the raw `f64` Z coordinates, the half-open rule splits the horizontal face across the plane: horizontal face triangles straddling `z - 1 ULP` to `z + 1 ULP` emit phantom diagonal chords across the face interior, while wall edges whose top corner rounded below `z` are dropped. The surviving wall edges plus the phantom chord close into a valid-looking, silently truncated sub-polygon (for `[0, 10.1] × [0, 12.3] × [0, 17.3]` rotated by `[-0.5, -0.5, -0.5, 0.5]`, a 3-edge right triangle with one quarter of the true area). Because `slice_of` returns `Ok(non_empty)`, `material::section`'s `z - SLICE_NUDGE` retry (#241) never triggers; `2D Chamfer` refuses the sharp box as `partly_bevelled`, and 2D milling operations silently receive the truncated outline.

## Decision

Inside `slice_with`, map each vertex's Z coordinate through a pure vertex-only snap before the edge straddle test:

```rust
let z_snap = (z.abs() * 1e-12).clamp(1e-10, 1e-8);
let snap_z = |vz: f64| if (vz - z).abs() <= z_snap { z } else { vz };
```

When `hi_z == z`, emit `Point2::new(hi.x, hi.y)` directly instead of interpolating `lo + 1.0 * (hi - lo)`.

## Consequences

- **Topology preserved:** `snap_z` depends only on `vz` and the constant `z`, so shared corners snap identically across every incident triangle of a closed manifold mesh.
- **No phantom face chords:** Coplanar horizontal faces with ULP scatter collapse cleanly onto `z`, emitting zero interior chords while every wall edge meeting the face from below emits its full boundary.
- **Scale separation:** `z_snap` (`0.1 nm` to `10 nm`) is at least `100×` smaller than `material_above`'s `1 µm` (`1e-6 mm`) probe and the `1 µm` chord-welding grid, and `100,000×` smaller than `SLICE_NUDGE` (`1e-3 mm`), while covering `f64` rotation and STEP scatter across the workspace coordinate range.
- **Half-open contract preserved:** `z = z_max` still returns the full top outline and `z = z_min` still returns empty.
