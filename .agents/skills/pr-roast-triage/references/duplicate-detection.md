# Duplicate detection — same base blob, same hunk

Bot swarms file near-identical PRs. Compare, don't assume:

```bash
gh pr diff <a> --name-only
gh pr diff <b> 2>/dev/null | sed -n '1,80p'   # same base hash? same function?
```

Same file + same base blob + same effect = duplicates. Keep exactly one:

1. Green CI beats mergeable-but-red.
2. Fewest unrelated files (no `export.json` timestamp, no lockfile churn).
3. Backward-compat wrapper kept beats private-fn signature break.
4. Newest branch (rebases cleanest onto latest main).

Close the losers with reason `superseded by #<keeper>`.

**A live duplicate can hold coverage the keeper lacks — fold, then dominate.** Diff the rival's *test*
files, not just its source: #834 proved the SIGTERM path on `csm mcp serve --transport streamable-http`
while the keeper #836 covered only `watch`. Take that dimension into the keeper's harness and say the
competitor supplied it; two agents reaching the same design independently is the cheapest confirmation.

**Closed predecessors are duplicates too — and `gh pr list` cannot see them.** A bot re-files the same
finding under a new task id, so grep the roast records for the *symbol* before writing a fresh verdict:

```bash
grep -rn '<symbol_or_function>' plans/PR_ROAST_*.md
```

If the idea was already measured and closed (this happened to `HVec10240::permute`'s zero-shift branch:
#800 measured → closed no-impact, #814 re-filed the same 3 lines with no evidence), the resubmission
inherits the old verdict. Close it citing the recorded numbers; do not re-litigate. Rule 17: a
resubmission must bring the evidence the earlier roast demanded, not restate the claim — and check the
claim's *mechanism* sentence against the code, since both PRs asserted a zero-copy win that a by-value
`-> Self` return rules out.
A predecessor closed **without** a valid measurement passes on the *demand*, not a verdict — and a predecessor closed
**with** one still does not export its *framing*: #956 inherited #900's `csm-chaos is invisible to CI` headline long
after `ci.yml` grew a `cargo test -p csm-chaos` job. Re-measure every environment claim before reusing it (grep the
workflow, the profile, the default-members).

- **An empty branch is a resubmission to catch by content (2026-10-09, #860).** `gh pr diff` + `changed_files: 0` +
  empty `git diff <merge-base>..<head> --stat` = the PR merges nothing.
