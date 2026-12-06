## #5727 - The tag stage of `cut.yml` reads the counted review of the tag tip

**What was decided.** `cut.yml` stage `tag` refuses unless the release PR has
a counted clean review of exactly the gated tip. The new script
`.github/scripts/cut-review-check.sh <repo> <pr> <tip>` reads the reviews and
the plain comments of the PR and takes the newest one whose first line is
`<!-- pr-reviewer: <tip> -->` and whose account has write access
(`collaborators/<login>/permission` is `admin`, `maintain` or `write`). It
refuses when there is none, and when that newest one requests changes, says
"Needs changes before merge" or "Not built", has no `Findings:` line, has a
`Findings:` line with a BLOCKER count other than 0, or has no `Agent:` line.
Each `gh` error refuses. The check runs in a dry run too.

**Why.** A tag is never moved, so a tag on a tip without its review cannot be
undone. Until now the review was required in text only (`release.md` **The
release PR**, the `release-cut` skill), and the merger checked it by hand.
The tag stage already forces the head of the release PR to be the gated tip,
so only a marker of exactly that sha counts: class SAME or MECHANICAL cannot
occur between the review and the tag. A marker of an account without write
access is skipped and does not block: it is a pre-check (**Only
collaborators' reviews count**), and a refusal there would let any commenter
stop a cut.

**Considered and dropped.**
- Text only (the issue allows the maintainer to prefer it). Dropped: it keeps
  the one check of a cut that no machine reads, on the one step that cannot
  be undone.
- Reading the evidence rows of the review level (**Review tier**) in the
  workflow. Dropped: the rows are prose and a command table of a form that
  changes with the level, and a parser of them would refuse good reviews or
  pass bad ones. The merger still checks them (`release-cut` skill, step 4
  item 1).
- Requiring the `merge-ready` label. Dropped: the release PR has
  `held-for-merge` until the tag and can conflict with `main`, so the label
  is not a reliable record there.

**What the workflow does not read.** The evidence rows; whether the agent of
the `Agent:` line is independent of the change; whether a different account
edited the record (REST does not show the editor). These stay with the merger.

**Permissions.** No new permission. `pull-requests: read` covers the reviews
and the comments of a PR, and the permission read of a collaborator needs
`metadata: read`, which each workflow token has.

**Cost to change later.** One script and its test
(`.github/scripts/test-cut-review-check.sh`, run by `cargo test -p xtask
cut_scripts`). A change of the verdict words or of the `Findings:` line in
`.claude/agents/PR-reviewer.md` must change the script in the same PR: it
fails closed, so a new form refuses the tag until then.
