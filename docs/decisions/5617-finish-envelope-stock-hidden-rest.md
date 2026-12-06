## #5617 - Cap milling hidden-rest verdicts to actual stock in the overhang recess

**What was decided.** Pass the setup's judged stock solid (`VerifyContext::stock_model`, gated by `stock_fidelity_known`) into the milling finish-envelope scan (`envelope_scan_with_stock`). For each hidden part top `hi` under an overhang whose open recess reaches `roof`, cast the same ray-parity column against the stock solid (`scan_hidden_stock::recess_thickness`) and cap that column's hidden rest to the total stock Z-thickness standing in `(hi, roof)`. Zero-width internal seams (`roof <= hi`) contribute zero thickness. When no stock solid is provided, when `stock_fidelity_known` is false, or when the stock column is open (`Crossings::Open`), no cap applies and the conservative ball-distance verdict stands.

**Why.** A top-down 3D Finish pass on an overhang part (such as an I-section bar whose stock only adds allowance on the top flange) previously reported the full distance from the swept ball down to the already-finished base under the overhang as blocking rest. Capping hidden rest to the stock solid's actual thickness inside `(hi, roof)` clears false refusals when no stock stands under the overhang while still blocking the post whenever raw block stock or a thin residual layer stands in the recess.

**What was considered and dropped.**
- *Excusing every overhang recess that a top-down milling pass does not enter* (mirroring `TurnedBand::excuses`): dropped because it would silently pass a finish operation even when uncut raw stock still fills the recess under the overhang.
- *Cropping `VerifyContext::model` to the operation's picked faces or Z bounds*: dropped because the gouge half of the finish envelope must still read the whole part solid to catch collisions with adjacent faces.

**Cost to change later.** Low. `VerifyContext::stock_model` defaults to `None`, `envelope_scan` is unchanged, and the stock-recess helper lives in one isolated module (`crates/sim/src/stock_sim/scan_hidden_stock.rs`).
