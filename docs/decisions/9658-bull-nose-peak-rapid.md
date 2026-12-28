## #9658 - Lower each cut column by the cutter profile at its radial offset

**Decided.** `Rest` computes `Cutter::judged(cx.tool, cx.cutter)` once in `Rest::new` and replaces `Rest::clears` with `Rest::clears_at(&self, c: &Cut, q: Point2) -> Option<f64>`, returning `Some(c.2 + self.cutter.lift_at(d.min(r)))`. `rapids_capsule::{highest, along_cut}` use the same profile lift over the square's worst-case radial offset from the prior chord, clamped to `cx.tool.radius`.

**Why.** Every rest-column query (`surface_under`, `less_partial`, `surface_steps`, `hidden`, `hidden_span`) and quadtree pruning in `rapids_capsule` assumed each cutting chord cleared its full tool-radius disc down to tip Z `c.2`. A ball nose or corner-radius bull nose leaves an uncut peak between adjacent rings or passes up to `c.2 + cutter.lift_at(dist)`. On Circular jobs with Retract links below that peak (`#9658`), `Verify` reported ok and the program posted a rapid through solid stock. When `cx.cutter` is `None`, `Cutter::judged` yields `Cutter::flat` where `lift_at == 0.0`, preserving flat-tool behavior.

**Details.**

- `surface_under` keeps `best = top`, walks z-ascending chords from `CutIndex::near`, updates `best = best.min(z)` from `clears_at`, and breaks once `c.2 >= best` (valid because `lift_at >= 0.0`, even though `c.2 + lift_at` is no longer monotone with `c.2`).
- `surface_steps` collects `(move_idx, z)` from `clears_at`, sorts by `(move_idx asc, z asc)`, and retains only strictly decreasing heights below `stock_top_z` so `Steps::before(upto)` matches `surface_before(q, upto)`.
- `hidden::uncut` (with its `c.2 <= top` early exit), `hidden_in_annulus` (`partial` scan), and `hidden_span::hidden_column` read `clears_at`.
- `rapids_capsule::highest` bounds the cut height over a square of half-diagonal `hd` using `(dist(p, chord) + hd).min(tool_r)` (`hd == 0.0` at a point probe); `along_cut` bounds it by `(dist(p, chord) + hd).min((d_seg + hd).min(d) + margin).min(tool_r)`. Clamping to `cx.tool.radius` avoids `probe_outline::rise_to`'s `> radius + 1e-9` fallback to `0.0` when `r = tool.radius + gouge_tol`.

**Considered and dropped.**

- Lifting `Cut` Z globally by corner radius in `move_cuts`: false positives everywhere inside the flat/center zone, because lift depends on radial distance to each queried column `q`.
- Splitting moves into annular band chords: multiplies `CutIndex` memory/time and still leaves steps across curved ball/bull profiles.
- Changing `Rest::new` signature: unnecessary churn across 22 call sites when `cx.cutter` and `cx.tool` are already in `VerifyContext`.

**Limits.** `island_holds` still slices model islands at the chord tip plane `c.2`, matching `Rest::island_threshold`. `Clearance` / `Sweep` / `Finish` laws already read `Rest::surface_before` or `Rest::surface_steps` and inherit this fix automatically. Reversible within `crates/sim/src/verify/{rest,hidden,hidden_span,rapids_capsule}.rs`.
