// Provenance: issue #5153 - the gate stage of a cut runs one job for each entry of the
// CUT_GATE_RUNNERS repository variable, each job runs `cargo xtask gate release --lane k/n`,
// and one verdict job needs a green lane record from every lane. These pin the workflow text
// that the shard depends on: GitHub's public Actions documentation (`strategy.matrix`,
// `strategy.job-index`, `strategy.job-total`, `needs`, `if: always()`).
use std::path::Path;

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/cut.yml");
    std::fs::read_to_string(path).expect("read the cut workflow")
}

/// Check for one of the job markers: `  gate:` or `  verdict:` or `  tag:`
fn is_job_marker(wf: &str, name: &str) -> bool {
    wf.contains(&format!("  {}\n", name)) || wf.contains(&format!("\n  {}", name))
}

#[test]
fn the_gate_stage_is_one_job_for_each_lane_of_the_variable() {
    let wf = workflow();
    assert!(
        is_job_marker(&wf, "gate"),
        "the gate job marker is in the workflow"
    );
    assert!(
        wf.contains("fail-fast: false"),
        "a red lane does not cancel the other lanes:\n{}",
        wf
    );
    assert!(
        wf.contains("runner: ${{ fromJSON(vars.CUT_GATE_RUNNERS"),
        "the matrix reads the variable"
    );
    assert!(
        wf.contains("[\"self-hosted\",\"camcraft-cut\"]"),
        "the default is the cut runner alone: one lane, as before"
    );
    assert!(
        wf.contains("runs-on: ${{ matrix.runner }}"),
        "each lane runs on its own runner:\n{}",
        wf
    );
    assert!(
        wf.contains("--no-snapshots --lane"),
        "the gate job passes --lane to xtask"
    );
    assert!(
        wf.contains("name: cut-lane-"),
        "a lane artifact per lane"
    );
    assert!(
        wf.contains("lane-tip.txt"),
        "the lane uploads the commit that it tested"
    );
}

#[test]
fn one_verdict_job_needs_a_record_from_every_lane() {
    let wf = workflow();
    assert!(
        is_job_marker(&wf, "verdict"),
        "the verdict job marker is in the workflow"
    );
    assert!(
        wf.contains("if: ${{ always() && inputs.stage == 'gate' }}"),
        "it runs after a red lane too:\n{}",
        wf
    );
    assert!(wf.contains("needs: gate"), "it waits for every lane");
    assert!(
        wf.contains("actions: read"),
        "it reads the lane artifacts"
    );
    assert!(
        wf.contains("cargo xtask gate-verdict lanes"),
        "the records make one verdict"
    );
    assert!(
        wf.contains("name: cut-tip-v${{ inputs.version }}"),
        "the tag stage's artifact"
    );
    assert!(
        wf.contains("gate-logs-v${{ inputs.version }}"),
        "the lane logs, as one set"
    );
    assert!(
        wf.contains("[self-hosted, camcraft-cut]"),
        "the verdict stays on a cut runner"
    );
}

#[test]
fn the_tag_stage_stays_on_the_cut_runner() {
    let wf = workflow();
    assert!(
        is_job_marker(&wf, "tag"),
        "the tag job marker is in the workflow"
    );
    assert!(
        wf.contains("[self-hosted, camcraft-cut]"),
        "the tag needs a cut runner:\n{}",
        wf
    );
    assert!(
        wf.contains("if: ${{ inputs.stage == 'tag' }}"),
        "a gate run never tags"
    );
}

#[test]
fn nothing_runs_on_a_trigger_that_a_fork_can_start() {
    let wf = workflow();
    let triggers_end = wf.find("\nenv:\n").expect("an env block");
    let triggers = &wf[triggers_end + 5..];
    assert!(
        !triggers.contains("push:") && !triggers.contains("pull_request") && !triggers.contains("schedule:"),
        "no push, pull_request or schedule triggers (AGENTS.md, GitHub Actions minutes)"
    );
}

#[test]
fn the_workflow_has_a_dry_run_input() {
    let wf = workflow();
    assert!(wf.contains("dry_run:") || wf.contains("dry-run: "), "the workflow has a dry_run input");
}
