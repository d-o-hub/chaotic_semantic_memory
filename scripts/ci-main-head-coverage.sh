#!/usr/bin/env bash
# scripts/ci-main-head-coverage.sh — issue #1126.
#
# Does the current `main` head have a CI run? A push can arrive with no run
# created at all, and a `workflow_run` trigger cannot fire for a run that never
# existed.
#
# MEASURED 2026-12-07: `main`'s merge head `e82948c7` had three runs and none of
# them `CI` — two `CI auto retry` skips (event `workflow_run`) and one dynamic
# CodeQL run, which GitHub *displays* as "Push on main". Nothing in this
# repository noticed: scripts/ci-auto-retry-macos.sh only reruns the failed jobs
# of a run that exists (it ticked three times and printed `skipped`), and
# `.github/workflows/ci.yml` had no `workflow_dispatch`, so the head could not be
# re-verified by hand either. `scripts/goap-orchestrator.sh status` named the gap
# exactly: `ci-truth tip=e82948c7 state=unverified run=47810912801
# runs_on=19283c6e`.
#
# The decision:
#   covered    a `ci.yml` `push` run exists for the head            -> exit 0
#   recovered  a `ci.yml` `workflow_dispatch` run exists            -> exit 0
#              (one dispatch per head: the recovery run is its own guard, so a
#              scheduled tick never dispatches the same head twice)
#   missing    neither exists -> dispatch `ci.yml` on the branch, emit an
#              `::error::` annotation, exit 1.
#
# Qualification is by `.path` AND `.event`, never by display name: the CodeQL run
# for `e82948c7` is named "Push on main" and would satisfy a name test while
# proving nothing about the required contexts. A `pull_request` run of `ci.yml`
# for the same commit is also not coverage — those contexts run against a merge
# ref, not the tree that landed.
#
# Usage: scripts/ci-main-head-coverage.sh
# Env:   GH_TOKEN (auth), REPO (default $GITHUB_REPOSITORY), BRANCH (default main)
# Exit:  0 covered (with or without a recovery dispatch)
#        1 the head had no run and a dispatch was issued (loud: recovery started)
#        2 bad invocation, or a state the script cannot prove (it never guesses)
# Fixture: scripts/test-ci-main-head-coverage.sh

set -euo pipefail

REPO="${REPO:-${GITHUB_REPOSITORY:-}}"
BRANCH="${BRANCH:-main}"
readonly WORKFLOW_PATH=".github/workflows/ci.yml"
readonly WORKFLOW_NAME="ci.yml"
# The API page size. A head with this many runs cannot be proven uncovered from
# one page, so the script refuses instead of dispatching on a partial view.
readonly PAGE_SIZE=100

if [[ -z "${REPO}" ]]; then
    echo "error: REPO (or GITHUB_REPOSITORY) is required" >&2
    exit 2
fi
for tool in gh jq; do
    if ! command -v "${tool}" >/dev/null 2>&1; then
        echo "error: ${tool} not found; the coverage decision cannot run" >&2
        exit 2
    fi
done

# Every read is one captured document, and jq runs locally: the fixture can drive
# each state from a file instead of re-implementing gh's filter grammar.
head_doc="$(gh api "repos/${REPO}/commits/${BRANCH}" 2>&1)" || {
    echo "error: cannot resolve ${BRANCH} of ${REPO} (${head_doc})" >&2
    exit 2
}
head_sha="$(jq -er '.sha' <<< "${head_doc}" 2>/dev/null)" || {
    echo "error: unexpected commit document for ${BRANCH}: ${head_doc}" >&2
    exit 2
}
readonly HEAD_SHA="${head_sha}"
readonly SHORT_SHA="${HEAD_SHA:0:8}"

runs_doc="$(gh api "repos/${REPO}/actions/runs?head_sha=${HEAD_SHA}&per_page=${PAGE_SIZE}" 2>&1)" || {
    echo "error: cannot list runs for ${SHORT_SHA} (${runs_doc})" >&2
    exit 2
}
if ! total="$(jq -er '.total_count' <<< "${runs_doc}" 2>/dev/null)"; then
    echo "error: unexpected runs document for ${SHORT_SHA}: ${runs_doc}" >&2
    exit 2
fi
if [[ "${total}" -ge "${PAGE_SIZE}" ]]; then
    echo "error: ${SHORT_SHA} has ${total} runs; one page cannot prove the absence of a CI run" >&2
    exit 2
fi

# `select` on the same three fields for both verdicts, so a future workflow rename
# breaks one place, not two.
select_runs() { # select_runs <event>
    jq -r --arg path "${WORKFLOW_PATH}" --arg branch "${BRANCH}" --arg event "$1" \
        '[.workflow_runs[]
          | select(.path == $path and .event == $event and .head_branch == $branch)]
         | .[] | "\(.id) \(.status)/\(.conclusion // "-")"' <<< "${runs_doc}"
}

covered="$(select_runs push)" || {
    echo "error: unexpected runs document for ${SHORT_SHA}: ${runs_doc}" >&2
    exit 2
}
if [[ -n "${covered}" ]]; then
    echo "covered: ${SHORT_SHA} has a ci.yml push run"
    while read -r id state; do
        echo "  run ${id} ${state}"
    done <<< "${covered}"
    exit 0
fi

recovered="$(select_runs workflow_dispatch)"
if [[ -n "${recovered}" ]]; then
    echo "covered (recovered earlier): ${SHORT_SHA} has no ci.yml push run, but a dispatched recovery run exists"
    while read -r id state; do
        echo "  run ${id} ${state}"
    done <<< "${recovered}"
    exit 0
fi

# Nothing to retry and nothing to read: dispatch the workflow that was never
# created. `detect-changes` maps an empty `github.event.before` to mode=all, so
# the dispatch re-verifies the head by running every job rather than guessing
# which ones a dropped event would have selected.
if ! dispatch_out="$(gh workflow run "${WORKFLOW_NAME}" --ref "${BRANCH}" 2>&1)"; then
    echo "error: ${SHORT_SHA} has no ci.yml run and the dispatch failed (${dispatch_out})" >&2
    exit 2
fi
echo "::error title=main head has no CI run::${SHORT_SHA} has no ci.yml run for ${BRANCH} (the push event was dropped); dispatched ci.yml on ${BRANCH}. The next scheduled tick reports it as covered once that run exists."
exit 1
