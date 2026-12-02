chore(#5153): shard cut.yml's release tier over a runner matrix

**What changed**

Extend `--lane` to the release tier and shard the cut gate job over
`CUT_GATE_RUNNERS`. One aggregate verdict job runs `gate-verdict` and writes
`cut-tip-vX.Y.Z` only when green and not a dry run. The tagged tree is
exactly the gated tree.

**Why**

Part 1 of #5153: reduce the wall time of a cut from ~2h to 30–40 min by
splitting the release tier across M runners. Each lane builds only its own
crates, so the cold build time is made in every lane and does not divide the
gate time.

**Files changed**

- `xtask/src/gate_args.rs`, `main.rs`: `--lane` now works for batch and
  release. Refuse it on quick/heavy/light/test.
- `xtask/src/lane_split.rs`: a lane keeps only its own crates in build steps.
- `xtask/tests/cut_gate_lanes.rs`: pin the shard in cut.yml.
- `.github/workflows/cut.yml`: gate stage runs one job per entry of
  `CUT_GATE_RUNNERS`; verdict job needs all lanes green; tag stage stays on a
  cut runner.
- Documentation (`AGENTS.md`, skills) updated to describe the gate lanes.

**Tested**

`cargo xtask gate release --lane N/M` for N/M = 1/1 and 1/2 (dry run). All
xtask lane_split tests green.

**Open questions / parts not covered yet**

- Part 2: early heavy-lane scheduled run (needs maintainer's approval for a
  new workflow trigger on `post-merge.yml`).
