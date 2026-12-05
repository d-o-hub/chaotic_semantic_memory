#!/usr/bin/env bash
# Fixture for scripts/ci-auto-retry-macos.sh (issue #1113).
#
# The retry decision is inline-workflow-adjacent automation, so no Rust test and
# no `--lib` mutant can see it: the mutation surface does not contain the
# workflow, and CI only exercises the script when a macOS job is actually
# cancelled. The replay here is the gate, on the same pattern as
# test-verify-release-step.sh: the live script is run under a stubbed `gh`, and
# every case states the exact run/job documents it is testing instead of
# hoping the API answer matches.
#
# Cases pin the four properties the rerun decision needs:
#   signature   every non-success job is a cancelled `Build CLI (macos-*)` build
#               (`skipped` jobs are the workflow's own path selection and ignored);
#   one-shot    a job with `run_attempt > 1` means the flake already survived one
#               retry, so a second one stays red for a human;
#   scope       `conclusion == failure` plus either this repo's own `push` to
#               `main`, or a `pull_request` run whose head lives in this
#               repository — fork-head PR runs, other events and foreign repos
#               do not qualify (measured 2026-12-04, PR #1115: 2 of 3 PR-head
#               runs red'd on the flake and needed manual recovery);
#   failure     a genuinely failed job (compile error, red step) is never retried.
#
# No network: `gh` is stubbed on PATH and answers each endpoint from a fixture
# file; the rerun POST is recorded, so the negative cases can assert its absence.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/ci-auto-retry-macos.sh"
WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

STUBS="${WORK}/stubs"
CALLS="${WORK}/calls"
mkdir -p "${STUBS}"
export CALLS
export TEST_DIR="${WORK}"

REPO="d-o-hub/chaotic_semantic_memory"
export REPO

cat > "${STUBS}/gh" <<'STUB'
#!/usr/bin/env bash
printf 'gh %s\n' "$1 $2" >> "${CALLS}"
case "${2}" in
  */actions/runs/[0-9]*)
    if [[ "${2}" == *"/jobs"* ]]; then
      cat "${GH_JOBS_FILE:-${TEST_DIR}/jobs_ok.json}"
    else
      cat "${GH_RUN_FILE:-${TEST_DIR}/run_ok.json}"
    fi
    exit "${GH_API_RC:-0}"
    ;;
  *)
    # `gh run rerun <id> --failed`
    printf 'rerun\n' >> "${CALLS}"
    exit "${GH_RERUN_RC:-0}"
    ;;
esac
STUB
chmod +x "${STUBS}/gh"

run_case() { # run_case <label> <expected-rc>
    local label="$1" expected="$2"
    : > "${CALLS}"
    local status=0
    PATH="${STUBS}:${PATH}" bash "${SUBJECT}" 47082865939 \
        >"${WORK}/out.log" 2>&1 || status=$?
    if [[ "${status}" -eq "${expected}" ]]; then
        ok "${label}: exit ${status}"
    else
        no "${label}: exited ${status}, expected ${expected}"
        cat "${WORK}/out.log"
    fi
}

rerun_recorded() {
    grep -qx 'rerun' "${CALLS}"
}

# ---------------------------------------------------------------- documents
# run_ok: the triggering event payload the workflow would see, replayed as the
# run document the script reads. jobs_ok: every job green or skipped.
cat > "${WORK}/run_ok.json" <<'JSON'
{"status": "completed", "conclusion": "failure", "event": "push",
 "head_branch": "main", "repository": {"full_name": "d-o-hub/chaotic_semantic_memory"}}
JSON
cat > "${WORK}/jobs_ok.json" <<'JSON'
{"jobs": [
  {"name": "lint", "conclusion": "success", "run_attempt": 1},
  {"name": "test", "conclusion": "success", "run_attempt": 1},
  {"name": "Build CLI (linux-x64)", "conclusion": "success", "run_attempt": 1},
  {"name": "Build CLI (macos-x64)", "conclusion": "cancelled", "run_attempt": 1},
  {"name": "Build CLI (macos-arm64)", "conclusion": "cancelled", "run_attempt": 1},
  {"name": "miri", "conclusion": "skipped", "run_attempt": 1},
  {"name": "mutation-test", "conclusion": "skipped", "run_attempt": 1}
]}
JSON

echo "== the flake signature is retried =="
run_case "cancelled macos jobs only" 0
if rerun_recorded; then
    ok "the failed jobs were rerun"
else
    no "the failed jobs were rerun"
fi
if grep -qF 'runner flake signature' "${WORK}/out.log"; then
    ok "the log names the signature"
else
    no "the log names the signature"
fi

# ------------------------------------------------------------ signature: one bad job
cat > "${WORK}/jobs_failed_step.json" <<'JSON'
{"jobs": [
  {"name": "lint", "conclusion": "failure", "run_attempt": 1},
  {"name": "Build CLI (macos-x64)", "conclusion": "cancelled", "run_attempt": 1}
]}
JSON
GH_JOBS_FILE="${WORK}/jobs_failed_step.json" run_case "a red lint job is not retried" 1
if rerun_recorded; then
    no "a real failure never reaches the rerun"
else
    ok "a real failure never reaches the rerun"
fi
if grep -qF 'not a cancelled macOS CLI build' "${WORK}/out.log"; then
    ok "the refusal names the failing job class"
else
    no "the refusal names the failing job class"
fi

# ------------------------------------------------------------ signature: already retried
cat > "${WORK}/jobs_retried.json" <<'JSON'
{"jobs": [
  {"name": "lint", "conclusion": "success", "run_attempt": 1},
  {"name": "Build CLI (macos-x64)", "conclusion": "cancelled", "run_attempt": 2}
]}
JSON
GH_JOBS_FILE="${WORK}/jobs_retried.json" run_case "a run that already retried once" 1
if rerun_recorded; then
    no "the one-shot guard still allowed a second rerun"
else
    ok "the one-shot guard stopped the second rerun"
fi
if grep -qF 'already retried once' "${WORK}/out.log"; then
    ok "the refusal says why"
else
    no "the refusal says why"
fi

# ------------------------------------------------------------ signature: no macos job cancelled
cat > "${WORK}/jobs_no_macos.json" <<'JSON'
{"jobs": [
  {"name": "lint", "conclusion": "failure", "run_attempt": 1},
  {"name": "Build CLI (linux-x64)", "conclusion": "cancelled", "run_attempt": 1}
]}
JSON
GH_JOBS_FILE="${WORK}/jobs_no_macos.json" run_case "a cancelled linux job is not the flake" 1
if grep -qF 'not a cancelled macOS CLI build' "${WORK}/out.log"; then
    ok "the refusal names the job that failed"
else
    no "the refusal names the job that failed"
fi

# ------------------------------------------------------------ scope: same-repo PR runs qualify
cat > "${WORK}/run_pr.json" <<'JSON'
{"status": "completed", "conclusion": "failure", "event": "pull_request",
 "head_branch": "fix/somewhere",
 "repository": {"full_name": "d-o-hub/chaotic_semantic_memory"},
 "head_repository": {"full_name": "d-o-hub/chaotic_semantic_memory"}}
JSON
GH_RUN_FILE="${WORK}/run_pr.json" run_case "a same-repo PR-head run is retried" 0
if rerun_recorded; then
    ok "the same-repo PR run's failed jobs were rerun"
else
    no "the same-repo PR run's failed jobs were rerun"
fi

# ------------------------------------------------------------ scope: not this repo's main push
cat > "${WORK}/run_fork.json" <<'JSON'
{"status": "completed", "conclusion": "failure", "event": "pull_request",
 "head_branch": "fix/somewhere",
 "repository": {"full_name": "d-o-hub/chaotic_semantic_memory"},
 "head_repository": {"full_name": "someone/else"}}
JSON
GH_RUN_FILE="${WORK}/run_fork.json" run_case "a fork-head PR run is out of scope" 1

cat > "${WORK}/run_push_branch.json" <<'JSON'
{"status": "completed", "conclusion": "failure", "event": "push",
 "head_branch": "feature/elsewhere", "repository": {"full_name": "d-o-hub/chaotic_semantic_memory"}}
JSON
GH_RUN_FILE="${WORK}/run_push_branch.json" run_case "a push to a non-main branch is out of scope" 1

cat > "${WORK}/run_success.json" <<'JSON'
{"status": "completed", "conclusion": "success", "event": "push",
 "head_branch": "main", "repository": {"full_name": "d-o-hub/chaotic_semantic_memory"}}
JSON
GH_RUN_FILE="${WORK}/run_success.json" run_case "a green run is out of scope" 1

cat > "${WORK}/run_foreign.json" <<'JSON'
{"status": "completed", "conclusion": "failure", "event": "push",
 "head_branch": "main", "repository": {"full_name": "someone/else"}}
JSON
GH_RUN_FILE="${WORK}/run_foreign.json" run_case "a foreign repository is out of scope" 1

if [[ "$(grep -c 'gh api' "${CALLS}")" -eq 1 ]] && [[ "$(grep -c '/jobs' "${CALLS}")" -eq 0 ]]; then
    ok "out-of-scope cases stop after the one run probe"
else
    no "out-of-scope cases must not reach the job list"
fi

# ------------------------------------------------------------ unreadable run: fail closed
GH_API_RC=1 GH_RUN_FILE="${WORK}/run_ok.json" run_case "an unreadable run fails closed" 2
if grep -qF 'unreadable' "${WORK}/out.log"; then
    ok "the failure names the unreadable input"
else
    no "the failure names the unreadable input"
fi

# ------------------------------------------------------------ the workflow wiring
# The replay above cannot see the job wiring, and `gh pr checks`-style rows are
# the only evidence a run ever had: the workflow must carry the scope filter
# (this repo's own main-push CI failure), the one job that owns the rerun, and
# `persist-credentials: false` on its checkout — the same property the release
# path locks.
WORKFLOW="${REPO_ROOT:-${SCRIPT_DIR}/..}/.github/workflows/ci-auto-retry.yml"
if [[ -f "${WORKFLOW}" ]]; then
    python3 - "${WORKFLOW}" <<'PY'
import sys, yaml
doc = yaml.safe_load(open(sys.argv[1], encoding='utf-8'))
on = doc.get(True, doc.get('on')) or {}
wr = (on.get('workflow_run') or {})
job = (doc.get('jobs') or {}).get('retry') or {}
steps = job.get('steps') or []
checks = []
triggers = (wr.get('workflows') == ['CI'] and 'completed' in (wr.get('types') or []))
checks.append(('triggers on CI completion', triggers))
gate = str(job.get('if', ''))
checks.append(("the job filters to this repo's own failed main-push or same-repo PR CI",
               "conclusion == 'failure'" in gate and "event == 'push'" in gate
               and "head_branch == 'main'" in gate
               and "event == 'pull_request'" in gate
               and "head_repository.full_name == github.repository" in gate))
checkouts = [s for s in steps if str(s.get('uses', '')).startswith('actions/checkout@')]
checks.append(('the job checks out the script it runs', len(checkouts) == 1))
checks.append(('the checkout keeps no credential',
               bool(checkouts) and (checkouts[0].get('with') or {}).get('persist-credentials') is False))
runstep = [s for s in steps if 'ci-auto-retry-macos.sh' in str(s.get('run', ''))]
checks.append(('exactly one step runs the decision script', len(runstep) == 1))
ok_all = all(ok for _, ok in checks)
for name, ok in checks:
    print('%s\t%s' % ('PASS' if ok else 'FAIL', name))
sys.exit(0 if ok_all else 1)
PY
    wiring_status=$?
    if [[ ${wiring_status} -eq 0 ]]; then
        ok "workflow wiring: scope filter, checkout, one script step"
    else
        no "workflow wiring assertions failed (exit ${wiring_status})"
    fi
else
    no "the workflow file is missing: ${WORKFLOW}"
fi

printf '\n----\n'
printf 'ci-auto-retry fixture: %s case(s), %s failure(s)\n' "${RUNS}" "${FAILED}"
if [[ "${FAILED}" -gt 0 ]]; then
    exit 1
fi
exit 0
