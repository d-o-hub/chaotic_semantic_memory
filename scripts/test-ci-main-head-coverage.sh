#!/usr/bin/env bash
# Fixture for scripts/ci-main-head-coverage.sh (issue #1126).
#
# The decision is workflow-adjacent automation, so no Rust test and no `--lib`
# mutant can see it: CI only exercises it on the schedule tick after a push event
# was dropped. The replay here is the gate — the live script runs under a stubbed
# `gh`, and every case states the exact commit/runs documents it tests.
#
# Cases pin the properties the decision needs:
#   covered     a ci.yml `push` run for the head, whatever its conclusion
#               (redness is the retry path's business, existence is this one's);
#   qualified   by `.path` AND `.event` AND `.head_branch` — the dynamic CodeQL
#               run GitHub displays as "Push on main" (measured 2026-12-07 on
#               e82948c7), a `pull_request` run of the same commit and another
#               branch's run are all not coverage;
#   one-shot    an existing `workflow_dispatch` run is the guard: a recovered
#               head is a quiet pass, never a second dispatch;
#   loud        a head with no run dispatches once and exits 1 with an
#               `::error::` annotation (a silent pass would hide the gap again);
#   fail-closed an unreadable commit, an unreadable runs list, a saturated page
#               and a failed dispatch exit 2 and dispatch nothing.
#
# No network: `gh` is stubbed on PATH and answers from fixture files; dispatches
# are recorded, so the negative cases can assert their absence.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/ci-main-head-coverage.sh"
WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

STUBS="${WORK}/stubs"
ONLY_JQ="${WORK}/only-jq"
CALLS="${WORK}/calls"
mkdir -p "${STUBS}" "${ONLY_JQ}"
ln -s "$(command -v jq)" "${ONLY_JQ}/jq"
export CALLS
export TEST_DIR="${WORK}"

REPO="d-o-hub/chaotic_semantic_memory"
export REPO
HEAD_SHA="3df17c9db0bf44137a86810e1bc81e83c39031f4"
export HEAD_SHA

cat > "${STUBS}/gh" <<'STUB'
#!/usr/bin/env bash
printf 'gh %s\n' "$*" >> "${CALLS}"
case "$1" in
  api)
    case "$2" in
      */commits/*)
        if [[ "${GH_COMMITS_RC:-0}" -ne 0 ]]; then
          echo "HTTP 502: server error"
          exit "${GH_COMMITS_RC}"
        fi
        cat "${TEST_DIR}/commit.json"
        ;;
      */actions/runs*)
        if [[ "${GH_RUNS_RC:-0}" -ne 0 ]]; then
          echo "HTTP 503: service unavailable"
          exit "${GH_RUNS_RC}"
        fi
        cat "${GH_RUNS_FILE:-${TEST_DIR}/runs_push.json}"
        ;;
      *)
        echo "unexpected api path: $2" >&2
        exit 2
        ;;
    esac
    ;;
  workflow)
    printf 'dispatch %s\n' "$*" >> "${CALLS}"
    if [[ "${GH_DISPATCH_RC:-0}" -ne 0 ]]; then
      echo "could not create workflow dispatch event: HTTP 403"
      exit "${GH_DISPATCH_RC}"
    fi
    ;;
  *)
    echo "unexpected gh command: $*" >&2
    exit 2
    ;;
esac
STUB
chmod +x "${STUBS}/gh"

# ---- documents -------------------------------------------------------------
cat > "${WORK}/commit.json" <<JSON
{ "sha": "${HEAD_SHA}" }
JSON

# One covered head: a ci.yml push run, plus the noise a real head carries.
cat > "${WORK}/runs_push.json" <<JSON
{
  "total_count": 2,
  "workflow_runs": [
    { "id": 1, "name": "CI", "path": ".github/workflows/ci.yml", "event": "push",
      "head_branch": "main", "status": "completed", "conclusion": "success" },
    { "id": 2, "name": "CI auto retry", "path": ".github/workflows/ci-auto-retry.yml",
      "event": "workflow_run", "head_branch": "main", "status": "completed", "conclusion": "skipped" }
  ]
}
JSON

# The measured 2026-12-07 shape: no CI run at all. The CodeQL run's display name
# is "Push on main", which is exactly why the decision filters on path and event.
cat > "${WORK}/runs_dropped.json" <<JSON
{
  "total_count": 3,
  "workflow_runs": [
    { "id": 11, "name": "CI auto retry", "path": ".github/workflows/ci-auto-retry.yml",
      "event": "workflow_run", "head_branch": "main", "status": "completed", "conclusion": "skipped" },
    { "id": 12, "name": "CI auto retry", "path": ".github/workflows/ci-auto-retry.yml",
      "event": "workflow_run", "head_branch": "main", "status": "completed", "conclusion": "skipped" },
    { "id": 13, "name": "Push on main", "path": "dynamic/github-code-scanning/codeql",
      "event": "dynamic", "head_branch": "main", "status": "completed", "conclusion": "success" }
  ]
}
JSON

# A recovery dispatch already exists: covered, and no second dispatch.
cat > "${WORK}/runs_recovered.json" <<JSON
{
  "total_count": 2,
  "workflow_runs": [
    { "id": 21, "name": "CI", "path": ".github/workflows/ci.yml", "event": "workflow_dispatch",
      "head_branch": "main", "status": "completed", "conclusion": "success" },
    { "id": 22, "name": "CI auto retry", "path": ".github/workflows/ci-auto-retry.yml",
      "event": "workflow_run", "head_branch": "main", "status": "completed", "conclusion": "skipped" }
  ]
}
JSON

# Same commit, but the ci.yml run is a pull_request one: a merge-ref run, not the
# tree that landed.
cat > "${WORK}/runs_pr_event.json" <<JSON
{
  "total_count": 1,
  "workflow_runs": [
    { "id": 31, "name": "CI", "path": ".github/workflows/ci.yml", "event": "pull_request",
      "head_branch": "main", "status": "completed", "conclusion": "success" }
  ]
}
JSON

# A ci.yml push run for a different branch that happens to point at this commit.
cat > "${WORK}/runs_other_branch.json" <<JSON
{
  "total_count": 1,
  "workflow_runs": [
    { "id": 41, "name": "CI", "path": ".github/workflows/ci.yml", "event": "push",
      "head_branch": "feat/somewhere", "status": "completed", "conclusion": "success" }
  ]
}
JSON

# Covered and red: existence is the question here, the retry helper owns redness.
cat > "${WORK}/runs_push_red.json" <<JSON
{
  "total_count": 1,
  "workflow_runs": [
    { "id": 51, "name": "CI", "path": ".github/workflows/ci.yml", "event": "push",
      "head_branch": "main", "status": "completed", "conclusion": "failure" }
  ]
}
JSON

# A saturated page cannot prove the absence of a CI run.
cat > "${WORK}/runs_saturated.json" <<JSON
{
  "total_count": 100,
  "workflow_runs": [
    { "id": 61, "name": "CI auto retry", "path": ".github/workflows/ci-auto-retry.yml",
      "event": "workflow_run", "head_branch": "main", "status": "completed", "conclusion": "skipped" }
  ]
}
JSON

# ---- runner ----------------------------------------------------------------
BASH_BIN="$(command -v bash)"

run_case() { # run_case <label> <expected-rc> <runs file> [extra KEY=value...]
    local label="$1" expected="$2" runs_file="$3"
    shift 3
    : > "${CALLS}"
    local status=0
    PATH="${STUBS}:${PATH}" GH_RUNS_FILE="${runs_file}" \
        env "$@" "${BASH_BIN}" "${SUBJECT}" >"${WORK}/out.log" 2>&1 || status=$?
    if [[ "${status}" -eq "${expected}" ]]; then
        ok "${label}: exit ${status}"
    else
        no "${label}: exited ${status}, expected ${expected}"
        cat "${WORK}/out.log"
    fi
}

dispatch_count() { grep -c '^dispatch' "${CALLS}" || true; }

echo "== a head with a ci.yml push run is covered =="
run_case "covered head" 0 "${WORK}/runs_push.json"
if [[ "$(dispatch_count)" -eq 0 ]]; then
    ok "a covered head dispatches nothing"
else
    no "a covered head dispatched: $(grep '^dispatch' "${CALLS}")"
fi

run_case "covered but red" 0 "${WORK}/runs_push_red.json"
if grep -q 'run 51 completed/failure' "${WORK}/out.log"; then
    ok "the red push run is reported with its conclusion"
else
    no "the red push run's state is not reported: $(cat "${WORK}/out.log")"
fi

echo "== the measured 2026-12-07 shape dispatches once and fails loudly =="
run_case "dropped push event" 1 "${WORK}/runs_dropped.json"
if [[ "$(dispatch_count)" -eq 1 ]]; then
    ok "exactly one dispatch for the uncovered head"
else
    no "expected one dispatch, got $(dispatch_count)"
fi
if grep -q '^dispatch workflow run ci.yml --ref main$' "${CALLS}"; then
    ok "the dispatch names ci.yml on main"
else
    no "the dispatch shape is wrong: $(grep '^dispatch' "${CALLS}")"
fi
if grep -q "::error" "${WORK}/out.log" && grep -q "${HEAD_SHA:0:8}" "${WORK}/out.log"; then
    ok "the annotation is an error and names the head"
else
    no "the annotation does not name the head: $(cat "${WORK}/out.log")"
fi

echo "== an earlier recovery dispatch is the one-shot guard =="
run_case "recovery already dispatched" 0 "${WORK}/runs_recovered.json"
if [[ "$(dispatch_count)" -eq 0 ]]; then
    ok "a recovered head is a quiet pass, never a second dispatch"
else
    no "a recovered head dispatched again: $(grep '^dispatch' "${CALLS}")"
fi

echo "== coverage is qualified by path, event and branch =="
run_case "pull_request run of the same commit" 1 "${WORK}/runs_pr_event.json"
if [[ "$(dispatch_count)" -eq 1 ]]; then
    ok "a merge-ref run is not coverage"
else
    no "a pull_request run was accepted as coverage"
fi

run_case "another branch's push run" 1 "${WORK}/runs_other_branch.json"
if [[ "$(dispatch_count)" -eq 1 ]]; then
    ok "a run for another branch is not coverage"
else
    no "another branch's run was accepted as coverage"
fi

echo "== unprovable states fail closed and dispatch nothing =="
run_case "saturated run page" 2 "${WORK}/runs_saturated.json"
if [[ "$(dispatch_count)" -eq 0 ]]; then
    ok "a saturated page refuses instead of dispatching on a partial view"
else
    no "a saturated page dispatched: $(grep '^dispatch' "${CALLS}")"
fi

run_case "unreadable runs list" 2 "${WORK}/runs_push.json" GH_RUNS_RC=1
if [[ "$(dispatch_count)" -eq 0 ]]; then
    ok "an unreadable runs list dispatches nothing"
else
    no "an unreadable runs list dispatched: $(grep '^dispatch' "${CALLS}")"
fi

run_case "unreadable head" 2 "${WORK}/runs_push.json" GH_COMMITS_RC=1
if [[ "$(dispatch_count)" -eq 0 ]]; then
    ok "an unreadable head dispatches nothing"
else
    no "an unreadable head dispatched: $(grep '^dispatch' "${CALLS}")"
fi

run_case "dispatch refused" 2 "${WORK}/runs_dropped.json" GH_DISPATCH_RC=1
if grep -q 'dispatch failed' "${WORK}/out.log"; then
    ok "a refused dispatch is a precondition failure that names the error"
else
    no "a refused dispatch is silent: $(cat "${WORK}/out.log")"
fi

echo "== preconditions =="
: > "${CALLS}"
status=0
env -u GITHUB_REPOSITORY PATH="${STUBS}:${PATH}" REPO="" "${BASH_BIN}" "${SUBJECT}" \
    >"${WORK}/out.log" 2>&1 || status=$?
if [[ "${status}" -eq 2 ]] && grep -q 'REPO' "${WORK}/out.log"; then
    ok "an unset REPO is a precondition failure (exit 2)"
else
    no "an unset REPO exited ${status}: $(cat "${WORK}/out.log")"
fi

: > "${CALLS}"
status=0
env PATH="${ONLY_JQ}" REPO="${REPO}" "${BASH_BIN}" "${SUBJECT}" >"${WORK}/out.log" 2>&1 || status=$?
if [[ "${status}" -eq 2 ]] && grep -q 'gh not found' "${WORK}/out.log"; then
    ok "a missing gh is a precondition failure (exit 2)"
else
    no "a missing gh exited ${status}: $(cat "${WORK}/out.log")"
fi

echo
echo "----"
echo "ci-main-head-coverage fixture: ${RUNS} case(s), ${FAILED} failure(s)"
[[ "${FAILED}" -eq 0 ]]
