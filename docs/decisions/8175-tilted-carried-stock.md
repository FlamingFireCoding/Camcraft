## #8175 - Tilted and rotary stock reads stand on the carried stock

**What was decided.** The three stock reads that the review of #7881 named
now read `setup_stock::effective_stock_facets`, the same stock that the
upright heights read since #7859/#7741 (`resolve_height` reads
`effective_stock_aabb`):

- `tilt_heights::fold_height`, Top/Bottom of Stock of a tilted operation;
- `OpFrame::height_z_local`, the same two references in the frame seam;
- `radial_heights::radial_context_by`, the stock radius and the stock
  stations of the rotary kinds.

In a `FromPrevious` setup these read the carried origin stock, moved into
the setup's frame. They do not read the setup's own unused block. In a setup
with its own stock they read the same entity as before (`setup::stock_entity`).

**Why.** The sim and the upright heights already stand on the carried stock.
A tilted operation took its heights from the old copied block. The review
probe got local heights of 29..40 with a 100x100 carried stock. The post was
blocked (`RapidInStock`, `FirstTraverseLow`), so nothing gouged, but the
heights were wrong.

**Considered and dropped.**

- A new helper on `OpFrame` that takes a setup and gives the stock's local
  box. This is one more name for one call. The facets helper exists, and the
  frame already has `aabb_local_of`.
- Fixing the other two reads of the setup's own stock entity in this PR:
  the tilted Heights display bounds (`crates/ui/src/height_display.rs`,
  `bounds_fresh`) and the stock envelope of an open chain pick
  (`operation/selection.rs`). The review did not name them, and they need
  their own probes. The PR body lists them.

**Behaviour change for a refused carry.** A `FromPrevious` setup whose carry
is refused now has no stock for these reads (`effective_stock_facets` gives
`None`). This is the same as the upright read. Before, the tilted fold and
the radial context read the own block in that case.

**Cost to change later.** Low. Each read is one call. Pinned by
`f0_setup_stock_source::carried_heights::a_tilted_op_in_a_from_previous_setup_reads_the_carried_stock_heights`
and `..::a_rotary_op_in_a_from_previous_setup_reads_the_carried_stock_radius`
(`files_s`).
