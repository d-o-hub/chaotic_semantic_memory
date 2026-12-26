#!/usr/bin/env bash
# scripts/ci-auto-retry-macos.sh — issue #1113.
#
# Decide whether a failed CI run is the hosted-macOS runner flake, and rerun its
# failed jobs when it is.
#
# THE FLAKE (measured on 2026-12-02/03): three main push runs failed with every
# code job green and only `Build CLI (macos-*)` jobs `cancelled` with
# `steps: []` — the runner never picked the job up. actions/runner#4833: a
# queued hosted job is given up on after ~15 minutes of runner acquisition
# (github/docs#46930: queue time is not `timeout-minutes`, which is 45 here),
# and macOS capacity is the constrained pool. A red main holds every
# `workflow_run` consumer, including auto-release's `ship`, so the next release
# waited on a manual `gh run rerun --failed`.
#
# Measured 2026-12-04 (PR #1115): 2 of 3 PR-head CI runs red'd on the same
# flake (macos-x64, then macos-arm64, each `cancelled` with `steps: []`), and
# each needed a manual recovery, so the scope now also covers pull_request
# runs whose head lives in this repository. Fork heads stay refused:
# auto-retrying a foreign head stretches the trust boundary this script draws.
#
# SUPERSEDED FOR `main` (issue #1189, 2026-12-25): the two `Build CLI
# (macos-*)` entries left `ci.yml`'s matrix for the nightly
# `.github/workflows/cli-macos-nightly.yml`, so no `main` push run can carry a
# macOS CLI job and this script's `main` scope is now historical — the flake it
# softens cost 3 of 11 completed push runs before the move. The decision logic
# stays exactly as it is: it is still the qualifier for in-repo PR heads (the
# scope #1115 added), and a rerun of an older `main` run is still evaluated
# correctly. The nightly workflow is not watched from here: nothing gates on it,
# so its own next tick is the retry.
#
# Qualification (ALL must hold; anything else exits 1 with a reason and reruns
# nothing):
#   - the run is `completed/failure` and either this repository's own `push` to
#     `main`, or a `pull_request` run whose head lives in this repository
#     (fork-head PR runs, foreign repos and every other event are refused);
#   - every non-success job is a `Build CLI (macos-*)` job with conclusion
#     `cancelled` — the flake signature. A real failure never matches, and the
#     workflow's own `skipped` jobs (path selection) are ignored;
#   - no job carries `run_attempt > 1`: one retry per run, so the loop
#     terminates and a second flake stays red for a human.
#
# Usage: scripts/ci-auto-retry-macos.sh <run-id>
# Env:   GH_TOKEN (auth), REPO (default $GITHUB_REPOSITORY)
# Exit:  0 the run qualified and the failed jobs were rerun
#        1 the run does not qualify (no rerun; the reason is printed)
#        2 bad invocation or a precondition the script cannot work around
# Fixture: scripts/test-ci-auto-retry-macos.sh

set -euo pipefail

REPO="${REPO:-${GITHUB_REPOSITORY:-}}"

usage() {
    echo "usage: $0 <run-id>" >&2
}

if [[ $# -ne 1 ]] || [[ -z "${1}" ]]; then
    usage
    exit 2
fi
if [[ -z "${REPO}" ]]; then
    echo "error: REPO (or GITHUB_REPOSITORY) is required" >&2
    exit 2
fi
if ! command -v gh >/dev/null 2>&1; then
    echo "error: gh not found; the retry decision cannot run" >&2
    exit 2
fi

RUN_ID="$1"
readonly RUN_ID

# Every read goes through one shape per endpoint, so a stubbed gh (the fixture)
# can answer each state exactly and the caller can count calls.
run_doc="$(gh api "repos/${REPO}/actions/runs/${RUN_ID}" 2>&1)" || {
    echo "run ${RUN_ID}: unreadable (${run_doc})" >&2
    exit 2
}

# `--jq` is avoided on purpose: jq runs locally against the captured document, so
# the fixture can drive every state from files instead of re-implementing gh's
# filter grammar.
# `jq -e` fails on a `false` output; do NOT pipe the boolean into a literal
# ("ok"): `false | "ok"` is `"ok"`, so the scope check would pass every run
# (caught by this script's own fixture, not by review).
verdict="$(jq -e '
    (.status == "completed" and .conclusion == "failure")
    and (
        (.event == "push" and .head_branch == "main")
        or (.event == "pull_request" and .head_repository.full_name == $repo)
    )
    and (.repository.full_name == $repo)
' --arg repo "${REPO}" <<< "${run_doc}")" || verdict="no"

if [[ "${verdict}" != "true" ]]; then
    echo "run ${RUN_ID}: not a failed main-push or same-repo PR CI run of ${REPO}; no rerun"
    exit 1
fi

jobs_doc="$(gh api "repos/${REPO}/actions/runs/${RUN_ID}/jobs?per_page=100" 2>&1)" || {
    echo "run ${RUN_ID}: jobs unreadable (${jobs_doc})" >&2
    exit 2
}

# Three counts, each a parse-safe jq program on the captured document. A single
# jq program chaining `as` bindings over a parenthesised array with `and`
# inside `select` does not survive this jq's parser (measured on 1.8.2:
# "syntax error, unexpected INVALID_CHARACTER" at the second string literal),
# and the counts are independent facts anyway, so one jq call per count loses
# nothing and cannot disagree with itself.
bad_count="$(jq -r '[.jobs[] | select(.conclusion != "success" and .conclusion != "skipped")] | length' <<< "${jobs_doc}")"
retried_count="$(jq -r '[.jobs[] | select(.run_attempt > 1)] | length' <<< "${jobs_doc}")"
macos_cancelled="$(jq -r '[.jobs[] | select(.conclusion == "cancelled") | select(.name | startswith("Build CLI (macos-"))] | length' <<< "${jobs_doc}")"

if [[ "${bad_count}" -eq 0 ]]; then
    echo "run ${RUN_ID}: no rerun — run already green; nothing to retry"
    exit 1
fi
if [[ "${retried_count}" -gt 0 ]]; then
    echo "run ${RUN_ID}: no rerun — already retried once; a second flake stays red for a human"
    exit 1
fi
if [[ "${bad_count}" -ne "${macos_cancelled}" ]]; then
    echo "run ${RUN_ID}: no rerun — a failed job is not a cancelled macOS CLI build"
    exit 1
fi
if [[ "${macos_cancelled}" -eq 0 ]]; then
    echo "run ${RUN_ID}: no rerun — no cancelled macOS CLI job in the run"
    exit 1
fi

echo "run ${RUN_ID}: hosted-macOS runner flake signature (${macos_cancelled} cancelled); rerunning the failed jobs"
gh run rerun "${RUN_ID}" --failed
