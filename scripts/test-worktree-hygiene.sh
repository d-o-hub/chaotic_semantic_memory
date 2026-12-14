#!/usr/bin/env bash
# Fixture for scripts/worktree-hygiene.sh (issue #1121).
#
# The wrapper is operator tooling: no CI job runs it, so nothing but this
# fixture keeps its contract honest. It replays the wrapper against a stubbed
# `do-harness` on PATH and asserts the argument contract the CLI depends on —
# dry run by default, top-level `--apply` is the only destructive switch, the
# rescue directory is dated and created only when acting, the hub worktrees dir
# is scanned by default, `--base` rides the worktrees pass only, `--extra` is a
# validated allowlist that cannot smuggle `--apply` in (#1141) — plus the
# fail-closed paths: a missing CLI, an unknown argument, an unsupported `--extra`
# flag and a missing flag value are precondition failures (exit 2), never a
# silent pass, and a first-pass failure stops the run with its own exit code.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/worktree-hygiene.sh"
# The wrapper derives every default from its own location, so the fixture must
# too: the 2026-12-07 lint run caught this fixture asserting a hardcoded
# /home/do/... path that exists on no other checkout — the same
# assume-the-developer's-workspace fault the missing-checkout lesson names.
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
HUB_ROOT="$(cd "${REPO_ROOT}/.." && pwd)"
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

# The stub records one line per invocation and fails nothing, so every case can
# assert on the exact argument list the wrapper handed the CLI.
# `pwd` is recorded beside the argv: the CLI discovers its own root by walking
# up from the caller's cwd, so the wrapper must run it from the validated repo
# root whatever directory the operator started in (#1141).
cat > "${STUBS}/do-harness" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${CALLS}"
pwd >> "${CALLS}.cwd"
if [[ -n "${DH_FAIL_FIRST:-}" ]] && ! grep -q -- '--orphans' <<< "$*"; then
    exit "${DH_FAIL_FIRST}"
fi
exit "${DH_RC:-0}"
STUB
chmod +x "${STUBS}/do-harness"

run_case() { # run_case <label> <expected-rc> [args...]
    local label="$1" expected="$2"
    shift 2
    : > "${CALLS}"
    : > "${CALLS}.cwd"
    local status=0
    PATH="${STUBS}:${PATH}" bash "${SUBJECT}" "$@" \
        >"${WORK}/out.log" 2>&1 || status=$?
    if [[ "${status}" -eq "${expected}" ]]; then
        ok "${label}: exit ${status}"
    else
        no "${label}: exited ${status}, expected ${expected}"
        cat "${WORK}/out.log"
    fi
}

args_line() {
    tail -1 "${CALLS}"
}

# The CLI takes one pass per invocation, so the default run is TWO invocations:
# the worktrees pass, then the orphans pass — same rescue/format/scan-roots,
# neither carrying --apply.
assert_two_passes() { # assert_two_passes <label> <expect-apply yes|no>
    local label="$1" expect_apply="$2"
    local lines
    lines="$(wc -l < "${CALLS}")"
    if [[ "${lines}" -ne 2 ]]; then
        no "${label}: expected two CLI invocations, got ${lines}"
        return 1
    fi
    if ! grep -q -- '--worktrees' "${CALLS}" || ! grep -q -- '--orphans' "${CALLS}"; then
        no "${label}: one pass is missing: $(args_line)"
        return 1
    fi
    if grep -q -- '--worktrees --orphans' "${CALLS}"; then
        no "${label}: the passes must be separate invocations"
        return 1
    fi
    # --rescue belongs to the orphans pass only (measured: the worktrees pass
    # refuses it), so exactly one invocation carries it.
    if [[ "$(grep -c -- '--rescue' "${CALLS}")" -ne 1 ]]; then
        no "${label}: --rescue must ride the orphans pass only"
        return 1
    fi
    if [[ "${expect_apply}" == "no" ]] && grep -q -- '--apply' "${CALLS}"; then
        no "${label}: the default must carry no --apply"
        return 1
    fi
    if [[ "${expect_apply}" == "yes" ]] && [[ "$(grep -c -- '--apply' "${CALLS}")" -ne 2 ]]; then
        no "${label}: --apply must reach both passes"
        return 1
    fi
    if ! grep -- '--worktrees' "${CALLS}" | grep -q -- '--format text'; then
        no "${label}: the worktrees pass must name its report format"
        return 1
    fi
    ok "${label}: two passes, --rescue on the orphans pass only, apply=${expect_apply}"
}

echo "== the default run is a dry run with rescue and scan roots =="
run_case "default run" 0
TODAY="$(date +%F)"
EXPECTED_RESCUE="${HUB_ROOT}/worktree-rescue-${TODAY}"
if [[ "$(args_line)" == *"--rescue ${EXPECTED_RESCUE}"* ]]; then
    ok "the rescue directory is the dated sibling of the repo"
else
    no "the rescue directory is not the dated default: $(args_line)"
fi
assert_two_passes "the default run" no
# The hub worktrees dir is scanned *when it exists* — a fresh CI checkout has
# no sibling worktrees dir, and the wrapper must then invent no scan root.
if [[ -d "${HUB_ROOT}/worktrees" ]]; then
    if [[ "$(args_line)" == *"--scan-root ${HUB_ROOT}/worktrees"* ]]; then
        ok "the hub worktrees dir is scanned by default"
    else
        no "the hub worktrees dir is not in the scan roots: $(args_line)"
    fi
else
    if [[ "$(args_line)" != *"--scan-root"* ]]; then
        ok "no hub dir on this checkout: no default scan root is invented"
    else
        no "a scan root was invented without the hub dir: $(args_line)"
    fi
fi
# A dry run must create nothing outside the repo — not even the rescue
# directory. Probed at a path this fixture owns, so a real rescue pack at the
# hub's dated default is never touched.
DRY_RESCUE="${WORK}/rescue-dry"
run_case "dry run rescue probe" 0 --rescue "${DRY_RESCUE}"
if [[ ! -e "${DRY_RESCUE}" ]]; then
    ok "a dry run does not create the rescue directory"
else
    no "a dry run created ${DRY_RESCUE}"
fi

echo "== --apply is the only destructive passthrough =="
APPLY_RESCUE="${WORK}/rescue-apply"
run_case "apply run" 0 --apply --rescue "${APPLY_RESCUE}"
assert_two_passes "the apply run" yes
if [[ -d "${APPLY_RESCUE}" ]]; then
    ok "the apply run creates the rescue directory before the CLI runs"
else
    no "the apply run created no rescue directory"
fi

echo "== caller scan roots and extra flags are forwarded =="
run_case "extra scan root" 0 --scan-root /tmp/somewhere-else
run_case "extra scan root" 0 --scan-root /tmp/somewhere-else
if [[ "$(grep -c -- '--scan-root /tmp/somewhere-else' "${CALLS}")" -eq 1 ]] \
    && grep -- '--scan-root /tmp/somewhere-else' "${CALLS}" | grep -q -- '--orphans'; then
    ok "the caller's scan root rides the orphans pass"
else
    no "the caller's scan root was dropped or misplaced"
fi
# #1141: upstream accepts `--base` on the worktrees pass only, so the legacy
# `--extra --base REF` spelling must route it there — not into both passes.
run_case "legacy extra base" 0 --extra --base origin/main
if [[ "$(grep -c -- '--base origin/main' "${CALLS}")" -eq 1 ]] \
    && grep -- '--base origin/main' "${CALLS}" | grep -q -- '--worktrees'; then
    ok "--extra --base rides the worktrees pass only"
else
    no "--extra --base was dropped, duplicated or misplaced: $(cat "${CALLS}")"
fi

run_case "typed base" 0 --base origin/main
if [[ "$(grep -c -- '--base origin/main' "${CALLS}")" -eq 1 ]] \
    && grep -- '--base origin/main' "${CALLS}" | grep -q -- '--worktrees'; then
    ok "--base rides the worktrees pass only"
else
    no "the typed --base was dropped, duplicated or misplaced: $(cat "${CALLS}")"
fi

run_case "extra unmerged checkouts" 0 --extra --unmerged-checkouts --quiet
if [[ "$(grep -c -- '--unmerged-checkouts' "${CALLS}")" -eq 2 ]] \
    && [[ "$(grep -c -- '-q' "${CALLS}")" -eq 2 ]]; then
    ok "allowlisted --extra flags reach both passes"
else
    no "allowlisted --extra flags were mangled: $(cat "${CALLS}")"
fi

echo "== --apply cannot be smuggled through --extra (#1141) =="
run_case "extra apply is refused" 2 --extra --apply
if [[ ! -s "${CALLS}" ]]; then
    ok "an --extra --apply run never reaches the CLI"
else
    no "an --extra --apply run invoked the CLI: $(cat "${CALLS}")"
fi
if grep -qF 'not accepted through --extra' "${WORK}/out.log"; then
    ok "the refusal names the smuggled switch"
else
    no "the refusal does not name the smuggled switch"
fi

run_case "extra root override is refused" 2 --extra --root /tmp/elsewhere
if [[ ! -s "${CALLS}" ]]; then
    ok "an --extra --root run never reaches the CLI"
else
    no "an --extra --root run invoked the CLI: $(cat "${CALLS}")"
fi
if grep -qF 'unsupported --extra flag: --root' "${WORK}/out.log"; then
    ok "the refusal names the unsupported flag"
else
    no "the refusal does not name the unsupported flag"
fi

run_case "extra mode change is refused" 2 --extra --worktrees
if [[ ! -s "${CALLS}" ]]; then
    ok "an --extra --worktrees run never reaches the CLI"
else
    no "an --extra --worktrees run invoked the CLI: $(cat "${CALLS}")"
fi
if grep -qF 'unsupported --extra flag: --worktrees' "${WORK}/out.log"; then
    ok "a mode-changing flag is refused by name"
else
    no "a mode-changing flag is not refused by name"
fi

run_case "missing flag value" 2 --base
if grep -qF -- '--base needs a ref' "${WORK}/out.log"; then
    ok "a valueless --base is refused"
else
    no "a valueless --base is not refused"
fi

echo "== the CLI runs from the validated repo root (#1141) =="
run_case "default run from the repo" 0
if [[ "$(tail -1 "${CALLS}.cwd")" == "${REPO_ROOT}" ]]; then
    ok "the CLI runs in the repository root"
else
    no "the CLI ran in $(tail -1 "${CALLS}.cwd"), not ${REPO_ROOT}"
fi

# An operator starting the wrapper somewhere else must still get a CLI invoked
# in the repo root — otherwise `--root` discovery walks up from the wrong tree.
(cd "${WORK}" && PATH="${STUBS}:${PATH}" bash "${SUBJECT}" >"${WORK}/elsewhere.log" 2>&1)
elsewhere_status=$?
if [[ "${elsewhere_status}" -eq 0 ]]; then
    ok "a run started outside the repo exits 0"
else
    no "a run started outside the repo exited ${elsewhere_status}"
fi
if [[ "$(tail -1 "${CALLS}.cwd")" == "${REPO_ROOT}" ]]; then
    ok "a run started elsewhere still invokes the CLI in the repo root"
else
    no "a run started elsewhere invoked the CLI in $(tail -1 "${CALLS}.cwd")"
fi

# A caller-relative path is resolved before the wrapper switches directory, so
# it means what the caller typed — here ${WORK}, a directory that is not the
# repo root, which is what makes the assertion able to fail. The space is the
# second point: unquoted expansion would split it into two arguments.
mkdir -p "${WORK}/relative root"
: > "${CALLS}"
(cd "${WORK}" && PATH="${STUBS}:${PATH}" bash "${SUBJECT}" --scan-root "relative root" \
    >"${WORK}/relative.log" 2>&1)
relative_status=$?
if [[ "${relative_status}" -eq 0 ]]; then
    ok "a run with a relative scan root exits 0"
else
    no "a run with a relative scan root exited ${relative_status}"
fi
if grep -q -- "--scan-root ${WORK}/relative root" "${CALLS}"; then
    ok "a relative --scan-root is resolved against the caller's directory"
else
    no "a relative --scan-root was mangled: $(cat "${CALLS}")"
fi

echo "== the first failing pass stops the run (#1141) =="
: > "${CALLS}"
DH_FAIL_FIRST=2 PATH="${STUBS}:${PATH}" bash "${SUBJECT}" >"${WORK}/first-fail.log" 2>&1
first_status=$?
if [[ "${first_status}" -eq 2 ]]; then
    ok "a failed worktrees pass preserves its exit code"
else
    no "a failed worktrees pass exited ${first_status}, expected 2"
fi
if [[ "$(wc -l < "${CALLS}")" -eq 1 ]]; then
    ok "the orphans pass never runs after a failed worktrees pass"
else
    no "a failed worktrees pass still ran the orphans pass: $(cat "${CALLS}")"
fi

echo "== the run states whether it mutates =="
run_case "dry run wording" 0
if grep -qF 'dry run (no --apply)' "${WORK}/out.log"; then
    ok "a dry run says so"
else
    no "a dry run does not say so: $(cat "${WORK}/out.log")"
fi
run_case "apply wording" 0 --apply --rescue "${WORK}/rescue-wording"
if grep -qF 'applying; rescue pack:' "${WORK}/out.log"; then
    ok "an acting run says so"
else
    no "an acting run does not say so: $(cat "${WORK}/out.log")"
fi

echo "== fail-closed paths =="
run_case "an unknown argument is a precondition failure" 2 --destroy
if grep -qF 'unknown argument' "${WORK}/out.log"; then
    ok "the refusal names the argument"
else
    no "the refusal does not name the argument"
fi

# A PATH without the CLI must exit 2 with a message naming the expectation —
# "nothing to clean" (0) would make a hygiene run prove nothing while reading
# as a pass. `env -i` rebuilds the environment without the stub dir.
env -i PATH=/usr/bin:/bin HOME="${HOME}" bash "${SUBJECT}" --apply \
    >"${WORK}/nocli.log" 2>&1
nocli_status=$?
if [[ "${nocli_status}" -eq 2 ]]; then
    ok "a missing CLI fails closed (exit 2)"
else
    no "a missing CLI exited ${nocli_status}, expected 2"
fi
if grep -qF 'do-harness CLI not found' "${WORK}/nocli.log"; then
    ok "the failure names the missing tool"
else
    no "the failure does not name the missing tool"
fi

printf '\n----\n'
printf 'worktree-hygiene fixture: %s case(s), %s failure(s)\n' "${RUNS}" "${FAILED}"
if [[ "${FAILED}" -gt 0 ]]; then
    exit 1
fi
exit 0
