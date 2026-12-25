#!/usr/bin/env bash
# Fixture for scripts/fuzz-run.sh (issue #1195).
#
# The subject is the whole of the Fuzz workflow's target selection and run loop.
# It has no other sensor: `.github/workflows/*.yml` is outside the Rust test
# surface, outside the mutation profile, and its steps only run on a push, a PR or
# a weekly schedule — which is how the shipped version reported green while
# fuzzing nothing (a depth-1 clone made the base diff fail, `|| true` turned that
# into "no targets changed", and `timeout` 124 was counted as a completed run even
# when compilation had eaten the budget).
#
# Every case therefore drives the real script against a temporary git repository
# and a stubbed `cargo fuzz`, and asserts both directions: what must run, and that
# nothing green ever comes back with zero executions.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
SUBJECT="${SCRIPT_DIR}/fuzz-run.sh"
WORKFLOW="${REPO_ROOT}/.github/workflows/fuzz.yml"

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

if [[ ! -f "${SUBJECT}" ]]; then
    echo "FAIL: ${SUBJECT} is missing" >&2
    exit 1
fi

# ---------------------------------------------------------------- stub `cargo`
# The stub answers by argv and by environment, so every branch the subject can
# take is reachable: discovery failure, empty discovery, a build that fails or
# takes longer than the watchdog, a run that finishes, a run that overruns, and a
# crash. STUB_LOG records every invocation, which is how "did it actually execute
# anything" is answered instead of trusting an exit code.
STUB_BIN="${WORK}/bin"
mkdir -p "${STUB_BIN}"
cat >"${STUB_BIN}/cargo" <<'STUB'
#!/usr/bin/env bash
set -uo pipefail
printf '%s\n' "$*" >>"${STUB_LOG:?}"
if [[ "${1:-}" != "fuzz" ]]; then
    echo "stub: unexpected argv: $*" >&2
    exit 90
fi
case "${2:-}" in
    list)
        case "${STUB_LIST_MODE:-ok}" in
            fail) echo "error: could not read the fuzz manifest" >&2; exit 101 ;;
            empty) exit 0 ;;
        esac
        cat "${STUB_TARGETS:?}"
        ;;
    build)
        sleep "${STUB_BUILD_SLEEP:-0}"
        if [[ "${STUB_BUILD_RC:-0}" != "0" ]]; then
            echo "stub: the target did not compile" >&2
        fi
        exit "${STUB_BUILD_RC:-0}"
        ;;
    run)
        if [[ "${STUB_RUN_SLEEP:-0}" != "0" ]]; then
            exec sleep "${STUB_RUN_SLEEP}"
        fi
        exit "${STUB_RUN_RC:-0}"
        ;;
    *)
        echo "stub: unexpected subcommand ${2:-}" >&2
        exit 91
        ;;
esac
STUB
chmod +x "${STUB_BIN}/cargo"

# ------------------------------------------------------------- temporary repos
TARGETS_FILE="${WORK}/targets.txt"
printf 'hvec_from_bytes\nreservoir_step\n' >"${TARGETS_FILE}"
STUB_LOG="${WORK}/cargo-argv.log"
SUMMARY_FILE="${WORK}/step-summary.md"
export STUB_TARGETS="${TARGETS_FILE}" STUB_LOG SUMMARY_FILE
: >"${STUB_LOG}"

REPO=""
BASE_SHA=""
HEAD_SHA=""

reset_stub_env() {
    STUB_LIST_MODE=ok
    STUB_BUILD_SLEEP=0
    STUB_BUILD_RC=0
    STUB_RUN_SLEEP=0
    STUB_RUN_RC=0
    export STUB_LIST_MODE STUB_BUILD_SLEEP STUB_BUILD_RC STUB_RUN_SLEEP STUB_RUN_RC
    printf 'hvec_from_bytes\nreservoir_step\n' >"${TARGETS_FILE}"
    : >"${STUB_LOG}"
    : >"${SUMMARY_FILE}"
}

mk_repo() {
    REPO="${WORK}/repo"
    rm -rf "${REPO}"
    mkdir -p "${REPO}/fuzz/fuzz_targets"
    git init -q -b main "${REPO}"
    git -C "${REPO}" config user.email fixture@example.invalid
    git -C "${REPO}" config user.name fixture
    git -C "${REPO}" config commit.gpgsign false
    printf 'x\n' >"${REPO}/fuzz/fuzz_targets/hvec_from_bytes.rs"
    printf 'x\n' >"${REPO}/fuzz/fuzz_targets/reservoir_step.rs"
    printf 'x\n' >"${REPO}/fuzz/Cargo.toml"
    printf 'x\n' >"${REPO}/fuzz/Cargo.lock"
    printf 'x\n' >"${REPO}/Cargo.toml"
    printf 'x\n' >"${REPO}/Cargo.lock"
    git -C "${REPO}" add -A
    git -C "${REPO}" commit -qm "base"
    BASE_SHA="$(git -C "${REPO}" rev-parse HEAD)"
    HEAD_SHA="${BASE_SHA}"
}

commit() {
    git -C "${REPO}" add -A
    git -C "${REPO}" commit -qm "$1"
    HEAD_SHA="$(git -C "${REPO}" rev-parse HEAD)"
}

STATUS=0
OUT=""

run_subject() {
    STATUS=0
    OUT="$(PATH="${STUB_BIN}:${PATH}" GITHUB_STEP_SUMMARY="${SUMMARY_FILE}" \
        bash "${SUBJECT}" --repo-root "${REPO}" "$@" 2>&1)" || STATUS=$?
}

ran_any_target() {
    grep -q '^fuzz run ' "${STUB_LOG}"
}

ran_target() {
    grep -q "^fuzz run $1 " "${STUB_LOG}"
}

assert_status() { # assert_status <label> <expected-status>
    if [[ "${STATUS}" -eq "$2" ]]; then
        ok "$1 exits $2"
    else
        no "$1 exited ${STATUS}, expected $2"
        printf '%s\n' "${OUT}"
    fi
}

assert_contains() { # assert_contains <label> <needle>
    if [[ "${OUT}" == *"$2"* ]]; then
        ok "$1"
    else
        no "$1 (output did not contain '$2')"
        printf '%s\n' "${OUT}"
    fi
}

# ===========================================================================
echo "== a changed target selects exactly that target =="
reset_stub_env
mk_repo
printf 'x\n' >>"${REPO}/fuzz/fuzz_targets/reservoir_step.rs"
commit "touch reservoir_step"
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "changed target run" 0
if ran_target reservoir_step && ! ran_target hvec_from_bytes; then
    ok "only the changed target was built and run"
else
    no "the change set did not select exactly reservoir_step"
    cat "${STUB_LOG}"
fi
assert_contains "the selection is printed" "changed targets: reservoir_step"

# ===========================================================================
echo "== a base commit missing from the clone selects the full list, never a skip =="
reset_stub_env
run_subject --mode pr --base 0123456789012345678901234567890123456789 --head "${HEAD_SHA}"
assert_status "missing base" 0
assert_contains "the fallback names the missing commit" "is not present in this checkout"
assert_contains "the fallback says it runs everything" "full target list"
if ran_target hvec_from_bytes && ran_target reservoir_step; then
    ok "a missing base still executed every target"
else
    no "a missing base fuzzed nothing and reported green"
    cat "${STUB_LOG}"
fi

# ===========================================================================
echo "== an absent base/head argument is uncertain selection too =="
reset_stub_env
run_subject --mode pr --head "${HEAD_SHA}"
assert_status "no base supplied" 0
assert_contains "the fallback names the missing range" "no event base/head commit"
if ran_target hvec_from_bytes && ran_target reservoir_step; then
    ok "no base argument still executed every target"
else
    no "no base argument fuzzed nothing and reported green"
    cat "${STUB_LOG}"
fi

# ===========================================================================
echo "== a deleted target selects nothing, and says so =="
reset_stub_env
mk_repo
# A real removal takes the source and the manifest's [[bin]] entry together, so
# cargo-fuzz stops listing it. That is the shape whose diff is non-empty and whose
# selection is legitimately empty.
git -C "${REPO}" rm -q fuzz/fuzz_targets/reservoir_step.rs
printf 'hvec_from_bytes\n' >"${TARGETS_FILE}"
commit "delete reservoir_step"
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "deleted target" 0
assert_contains "the skip names the removal" "every changed target was removed"
if ran_any_target; then
    no "a deleted target still executed something"
    cat "${STUB_LOG}"
else
    ok "nothing ran, and the reason is a removal rather than an empty change set"
fi

# ===========================================================================
echo "== a lockfile-only change selects the full list =="
reset_stub_env
mk_repo
printf 'y\n' >>"${REPO}/fuzz/Cargo.lock"
commit "bump fuzz lock"
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "lockfile-only change" 0
assert_contains "the fallback names the dependency input" "fuzz/Cargo.lock is a dependency input"
if ran_target hvec_from_bytes && ran_target reservoir_step; then
    ok "a lockfile-only change executed every target"
else
    no "a lockfile-only change selected zero targets and reported green"
    cat "${STUB_LOG}"
fi

# ===========================================================================
echo "== the root manifest/lockfile select the full list as well =="
for dependent in Cargo.toml Cargo.lock; do
    reset_stub_env
    mk_repo
    printf 'z\n' >>"${REPO}/${dependent}"
    commit "bump ${dependent}"
    run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
    assert_status "${dependent}-only change" 0
    assert_contains "the fallback names ${dependent}" "${dependent} is a dependency input"
    if ran_target hvec_from_bytes && ran_target reservoir_step; then
        ok "${dependent}-only change executed every target"
    else
        no "${dependent}-only change selected zero targets and reported green"
        cat "${STUB_LOG}"
    fi
done

# ===========================================================================
echo "== a changed target cargo-fuzz does not list falls back to the full list =="
reset_stub_env
mk_repo
printf 'x\n' >"${REPO}/fuzz/fuzz_targets/new_target.rs"
commit "add an unlisted target"
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "unlisted changed target" 0
assert_contains "the fallback names the disagreement" "cargo-fuzz does not list it"
if ran_target hvec_from_bytes && ran_target reservoir_step &&
    ! grep -q '^fuzz run new_target ' "${STUB_LOG}"; then
    ok "the disagreement ran the listed targets and never the unlisted one"
else
    no "the unlisted target was executed or nothing was executed"
    cat "${STUB_LOG}"
fi

# ===========================================================================
echo "== non-target changes under fuzz/ select nothing, explicitly =="
reset_stub_env
mk_repo
printf 'docs\n' >"${REPO}/fuzz/NOTES.md"
commit "add fuzz notes"
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "non-target change" 0
assert_contains "the skip states its reason" "no fuzz/fuzz_targets/*.rs, manifest or lockfile changed"
if ran_any_target; then
    no "a non-target change executed a target"
    cat "${STUB_LOG}"
else
    ok "nothing ran, and the reason is recorded rather than implied"
fi

# ===========================================================================
echo "== a failed discovery is an error, never an empty selection =="
reset_stub_env
mk_repo
STUB_LIST_MODE=fail
export STUB_LIST_MODE
run_subject --mode pr --base "${BASE_SHA}" --head "${HEAD_SHA}"
assert_status "failed discovery (pr)" 2
assert_contains "the failure names discovery" "could not be discovered"
run_subject --mode all
assert_status "failed discovery (all)" 2
if ran_any_target; then
    no "a failed discovery still executed something"
    cat "${STUB_LOG}"
else
    ok "a failed discovery executed nothing and exited non-zero"
fi

# ===========================================================================
echo "== an empty discovery is an error, never a green run =="
reset_stub_env
STUB_LIST_MODE=empty
export STUB_LIST_MODE
run_subject --mode all
assert_status "empty discovery" 2
assert_contains "the failure names the empty list" "an empty discovery is never a pass"
if ran_any_target; then
    no "an empty discovery still executed something"
    cat "${STUB_LOG}"
else
    ok "an empty discovery executed nothing and exited non-zero"
fi
STUB_LIST_MODE=ok

# ===========================================================================
echo "== a build failure is red and never counted as an execution =="
reset_stub_env
STUB_BUILD_RC=101
export STUB_BUILD_RC
run_subject --mode all --max-total-time 1
assert_status "build failure" 1
assert_contains "the failure names the target" "did not build"
if ran_any_target; then
    no "a target that did not build was still 'run'"
    cat "${STUB_LOG}"
else
    ok "nothing was reported as executed when the build failed"
fi
STUB_BUILD_RC=0

# ===========================================================================
echo "== a build slower than the budget is not timed: build precedes the watchdog =="
reset_stub_env
STUB_BUILD_SLEEP=3
export STUB_BUILD_SLEEP
run_subject --mode all --max-total-time 1 --watchdog-headroom 1
assert_status "slow build" 0
assert_contains "the run is recorded as completed" "completed 1s"
STUB_BUILD_SLEEP=0

# ===========================================================================
echo "== a run the watchdog has to kill is incomplete, not completed =="
reset_stub_env
STUB_RUN_SLEEP=5
export STUB_RUN_SLEEP
run_subject --mode all --max-total-time 1 --watchdog-headroom 1 --kill-after 1
assert_status "watchdog kill" 1
assert_contains "the kill is reported as incomplete" "incomplete (watchdog"
assert_contains "the kill is red" "did not complete"
if [[ "${OUT}" == *"completed 1s"* ]]; then
    no "a killed run was reported as completed"
else
    ok "a killed run was never reported as completed"
fi
STUB_RUN_SLEEP=0

# ===========================================================================
echo "== a crash is red and keeps its artifacts =="
reset_stub_env
STUB_RUN_RC=77
export STUB_RUN_RC
mkdir -p "${REPO}/fuzz/artifacts/hvec_from_bytes"
printf 'crash\n' >"${REPO}/fuzz/artifacts/hvec_from_bytes/crash-abc"
run_subject --mode all --max-total-time 1
assert_status "crash" 1
assert_contains "the crash exit code is named" "failed with exit 77"
assert_contains "the artifact directory is named" "fuzz/artifacts/hvec_from_bytes"
STUB_RUN_RC=0

# ===========================================================================
echo "== a bounded successful run is green and records every target =="
reset_stub_env
run_subject --mode all --max-total-time 7 --watchdog-headroom 5
assert_status "bounded success" 0
if ran_target hvec_from_bytes 7 && ran_target reservoir_step 7; then
    ok "libFuzzer received -max_total_time=7 for every target"
else
    no "the budget did not reach libFuzzer"
    cat "${STUB_LOG}"
fi
assert_contains "the summary counts the run" "targets=2 completed=2 failed=0"
if grep -qF "| reservoir_step | completed 7s |" "${SUMMARY_FILE}" &&
    grep -qF "| hvec_from_bytes | completed 7s |" "${SUMMARY_FILE}"; then
    ok "the step summary records the selected targets and their outcomes"
else
    no "the step summary did not record targets and outcomes"
    cat "${SUMMARY_FILE}"
fi

# ===========================================================================
echo "== bad invocations are exit 2, never a verdict =="
reset_stub_env
run_subject --mode sideways
assert_status "unknown mode" 2
run_subject --mode all --max-total-time zero
assert_status "non-numeric budget" 2
STATUS=0
OUT="$(PATH="/usr/bin:/bin" bash "${SUBJECT}" --mode all 2>&1)" || STATUS=$?
if [[ "${STATUS}" -eq 2 && "${OUT}" == *"cargo not found"* ]]; then
    ok "an unusable cargo is exit 2 naming the missing tool"
else
    no "an unusable cargo did not fail closed (status=${STATUS})"
    printf '%s\n' "${OUT}"
fi

# ===========================================================================
echo "== the workflow runs this script instead of the fail-open inline shell =="
if grep -qF 'scripts/fuzz-run.sh' "${WORKFLOW}"; then
    ok "fuzz.yml calls scripts/fuzz-run.sh"
else
    no "fuzz.yml does not call scripts/fuzz-run.sh"
fi
if grep -qF 'github.event.pull_request.base.sha' "${WORKFLOW}" &&
    grep -qF 'github.event.pull_request.head.sha' "${WORKFLOW}"; then
    ok "fuzz.yml hands the script the event base/head SHAs"
else
    no "fuzz.yml does not pass the event base/head SHAs"
fi
if grep -qF 'fetch-depth: 0' "${WORKFLOW}"; then
    ok "the checkout carries enough history to resolve the base"
else
    no "the checkout still fetches a shallow history"
fi
if grep -qF 'persist-credentials: false' "${WORKFLOW}" &&
    grep -qE '^permissions:' "${WORKFLOW}" &&
    grep -qE '^  contents: read$' "${WORKFLOW}"; then
    ok "contents: read and no persisted checkout credential"
else
    no "the workflow does not declare contents: read with persist-credentials: false"
fi
if grep -qE '^ *if: failure\(\)$' "${WORKFLOW}" &&
    grep -qF 'actions/upload-artifact@' "${WORKFLOW}" &&
    grep -qF 'fuzz/artifacts' "${WORKFLOW}"; then
    ok "crash artifacts are retained when a run fails"
else
    no "the workflow does not retain crash artifacts on failure"
fi
if grep -qE 'exit_code -eq 124|bash -c' "${WORKFLOW}"; then
    no "the fail-open inline shell (timeout 124 as success / nested bash -c) is still in fuzz.yml"
else
    ok "neither fail-open shape is left in fuzz.yml"
fi
if grep -qF 'fuzz-run.sh' "${SCRIPT_DIR}/validate.sh" &&
    grep -qF 'test-fuzz-run.sh' "${SCRIPT_DIR}/validate.sh"; then
    ok "validate.sh runs the script's fixture"
else
    no "validate.sh does not run scripts/test-fuzz-run.sh"
fi

printf '\nfuzz run fixture: %s case(s), %s failure(s)\n' "${RUNS}" "${FAILED}"
[[ ${FAILED} -eq 0 ]] || exit 1
