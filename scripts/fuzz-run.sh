#!/usr/bin/env bash
# Select and run fuzz targets, failing closed (issue #1195).
#
# WHY THIS EXISTS (the workflow committed as a6926b9): the Fuzz workflow had two
# ways to report green while fuzzing nothing and one way to report green while the
# fuzz budget was already spent.
#   1. `fuzz-short` checked out the default depth-1 clone, then ran
#      `git diff --name-only origin/main...HEAD` with `|| true`. With no base in
#      the clone the diff fails, the `|| true` swallows it, the empty change set
#      reads as "No fuzz targets changed, skipping", and the job exits 0. A
#      manifest or lockfile change selects zero target files the same way.
#   2. `fuzz-full` wrapped its loop in `bash -c '...'` with no strict handling, so
#      a failed `cargo fuzz list` left `targets` empty and the shell still exited
#      0 (replacing discovery with `false` in the same loop and assignment also
#      returned 0).
#   3. Both jobs counted `timeout` 124 as "completed its run". `cargo fuzz run`
#      compiles before it fuzzes, so the outer 30s/300s `timeout` could be
#      consumed by compilation: libFuzzer never started and the kill was reported
#      as a finished run.
#
# Selection and the run loop therefore live in this script, where a temporary git
# repository and a stubbed `cargo fuzz` can drive them (scripts/test-fuzz-run.sh):
# `.github/workflows/*.yml` is outside both the Rust test surface and the
# mutation profile, so inline workflow shell has no sensor at all.
#
# Selection fails closed. An unavailable base/head commit, an unreadable diff, an
# empty change set, or a changed target that cargo-fuzz does not list selects the
# FULL target list instead of nothing — never a silent skip. Failed discovery is
# an error, never an empty selection.
#
# Usage:
#   scripts/fuzz-run.sh --mode pr  --base <sha> --head <sha> [options]
#   scripts/fuzz-run.sh --mode all [options]
#
# Options:
#   --base <sha>              Base commit of the pull-request range (mode pr).
#   --head <sha>              Head commit of the pull-request range (mode pr).
#   --max-total-time <sec>    libFuzzer budget per target (default: 30).
#   --watchdog-headroom <s>   Seconds the watchdog allows over the budget before
#                             it kills the run (default: 60).
#   --kill-after <sec>        Grace before the watchdog escalates to SIGKILL
#                             (default: 20).
#   --repo-root <dir>         Tree to select from and run in
#                             (default: the checkout this script lives in).
#   --help                    Show this help.
#
# Exit:
#   0  every selected target completed — or nothing was selected for a stated
#      reason and nothing was expected to run;
#   1  a target did not build, a target crashed, or the watchdog killed a run
#      after the budget was spent somewhere other than fuzzing;
#   2  the script could not select or run (bad invocation, no usable
#      cargo/git/timeout, failed or empty discovery). Never a verdict.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

MODE=""
BASE_SHA=""
HEAD_SHA=""
MAX_TOTAL_TIME=30
WATCHDOG_HEADROOM=60
KILL_AFTER=20

# Paths whose change can alter what EVERY target compiles: the fuzz workspace's own
# manifest/lockfile, the root crate's (targets depend on it by path), and the
# toolchain pin. Any of them selects the full target list rather than zero targets.
DEPENDENT_INPUTS_RE='^(Cargo\.toml|Cargo\.lock|fuzz/Cargo\.toml|fuzz/Cargo\.lock|rust-toolchain|rust-toolchain\.toml)$'

usage() {
  # The header comment is the manual; print it rather than keep a second copy in
  # sync by hand.
  awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "${BASH_SOURCE[0]}"
}

bad_usage() {
  echo "error: $1" >&2
  echo "       run 'scripts/fuzz-run.sh --help' for the interface" >&2
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --mode|--base|--head|--max-total-time|--watchdog-headroom|--kill-after|--repo-root)
      [[ $# -ge 2 ]] || bad_usage "$1 needs a value"
      case "$1" in
        --mode) MODE="$2" ;;
        --base) BASE_SHA="$2" ;;
        --head) HEAD_SHA="$2" ;;
        --max-total-time) MAX_TOTAL_TIME="$2" ;;
        --watchdog-headroom) WATCHDOG_HEADROOM="$2" ;;
        --kill-after) KILL_AFTER="$2" ;;
        --repo-root) REPO_ROOT="$2" ;;
      esac
      shift 2
      ;;
    --help|-h) usage; exit 0 ;;
    *) bad_usage "unknown argument: $1" ;;
  esac
done

[[ -n "${MODE}" ]] || bad_usage "no --mode given"
[[ "${MODE}" == "pr" || "${MODE}" == "all" ]] || bad_usage "--mode must be 'pr' or 'all', not '${MODE}'"
if [[ ! "${MAX_TOTAL_TIME}" =~ ^[0-9]+$ ]] || (( MAX_TOTAL_TIME <= 0 )); then
  bad_usage "--max-total-time must be a positive integer, not '${MAX_TOTAL_TIME}'"
fi
[[ "${WATCHDOG_HEADROOM}" =~ ^[0-9]+$ ]] \
  || bad_usage "--watchdog-headroom must be an integer, not '${WATCHDOG_HEADROOM}'"
[[ "${KILL_AFTER}" =~ ^[0-9]+$ ]] \
  || bad_usage "--kill-after must be an integer, not '${KILL_AFTER}'"
[[ -d "${REPO_ROOT}" ]] || bad_usage "no tree at ${REPO_ROOT}"

# Every external the script needs, checked before any selection is reported: a
# missing tool is exit 2 (no verdict), never an empty change set.
for tool in cargo git timeout; do
  command -v "${tool}" >/dev/null 2>&1 \
    || { echo "error: ${tool} not found on PATH; the fuzz run could not be executed" >&2; exit 2; }
done

# ---------------------------------------------------------------------------
# Selection
# ---------------------------------------------------------------------------
# Prints one target per line on stdout. Returns 2 — never an empty string — when
# discovery fails or reports nothing: zero targets can only ever come from a
# change set that provably contains no target.
discover_all_targets() {
  local out=""
  local rc=0
  out="$(cd "${REPO_ROOT}" && cargo fuzz list 2>&1)" || rc=$?
  if [[ ${rc} -ne 0 ]]; then
    echo "error: 'cargo fuzz list' exited ${rc}; the target list could not be discovered, so no run here is a verdict" >&2
    if [[ -n "${out}" ]]; then
      while IFS= read -r line; do
        [[ -n "${line}" ]] && echo "  ${line}" >&2
      done <<<"${out}"
    fi
    return 2
  fi
  local -a targets=()
  local line
  while IFS= read -r line; do
    line="${line//[[:space:]]/}"
    [[ -n "${line}" ]] && targets+=("${line}")
  done <<<"${out}"
  if [[ ${#targets[@]} -eq 0 ]]; then
    echo "error: 'cargo fuzz list' exited 0 but printed no target; an empty discovery is never a pass" >&2
    return 2
  fi
  printf '%s\n' "${targets[@]}"
}

# Sets SELECTED (targets to run) and SELECTION_REASON (why those targets).
# Returns 2 when the script cannot decide, which is an error, not a skip.
SELECTED=()
SELECTION_REASON=""

select_targets() {
  local list=""
  local rc=0
  list="$(discover_all_targets)" || rc=$?
  [[ ${rc} -eq 0 ]] || return 2

  local -a all=()
  mapfile -t all <<<"${list}"

  if [[ "${MODE}" == "all" ]]; then
    SELECTED=("${all[@]}")
    SELECTION_REASON="mode=all runs every target cargo-fuzz lists"
    return 0
  fi

  local why=""
  local -a changed=()
  local diff_out=""

  if [[ -z "${BASE_SHA}" || -z "${HEAD_SHA}" ]]; then
    why="no event base/head commit was supplied to diff"
  elif ! git -C "${REPO_ROOT}" rev-parse --verify --quiet "${BASE_SHA}^{commit}" >/dev/null; then
    why="base commit ${BASE_SHA} is not present in this checkout"
  elif ! git -C "${REPO_ROOT}" rev-parse --verify --quiet "${HEAD_SHA}^{commit}" >/dev/null; then
    why="head commit ${HEAD_SHA} is not present in this checkout"
  else
    rc=0
    diff_out="$(git -C "${REPO_ROOT}" diff --name-only "${BASE_SHA}...${HEAD_SHA}" 2>&1)" || rc=$?
    if [[ ${rc} -ne 0 ]]; then
      why="'git diff ${BASE_SHA}...${HEAD_SHA}' exited ${rc}"
    elif [[ -z "${diff_out}" ]]; then
      why="the change set ${BASE_SHA}...${HEAD_SHA} is empty"
    else
      mapfile -t changed <<<"${diff_out}"
    fi
  fi

  if [[ -z "${why}" ]]; then
    local path
    for path in "${changed[@]}"; do
      if [[ "${path}" =~ ${DEPENDENT_INPUTS_RE} ]]; then
        why="${path} is a dependency input: it can change what every target compiles"
        break
      fi
    done
  fi

  local -a wanted=()
  local -A seen=()
  local -a removed=()
  if [[ -z "${why}" ]]; then
    local target
    local listed=""
    for path in "${changed[@]}"; do
      [[ "${path}" == fuzz/fuzz_targets/*.rs ]] || continue
      target="$(basename "${path}" .rs)"
      [[ -n "${seen[${target}]:-}" ]] && continue
      seen["${target}"]=1

      listed=""
      local candidate=""
      for candidate in "${all[@]}"; do
        if [[ "${candidate}" == "${target}" ]]; then
          listed=1
          break
        fi
      done
      if [[ -n "${listed}" ]]; then
        wanted+=("${target}")
        continue
      fi
      if [[ -f "${REPO_ROOT}/fuzz/fuzz_targets/${target}.rs" ]]; then
        # Present on disk yet absent from cargo-fuzz's list: the manifest and the
        # directory disagree, so "this change selects nothing" cannot be proven.
        why="target ${target} changed but cargo-fuzz does not list it"
        break
      fi
      removed+=("${target}")
    done
  fi

  if [[ -n "${why}" ]]; then
    SELECTED=("${all[@]}")
    SELECTION_REASON="full target list (${#SELECTED[@]} target(s)) because ${why}"
    return 0
  fi

  if [[ ${#wanted[@]} -eq 0 ]]; then
    SELECTED=()
    if [[ ${#removed[@]} -gt 0 ]]; then
      SELECTION_REASON="no target to run: every changed target was removed (${removed[*]})"
    else
      SELECTION_REASON="no target to run: no fuzz/fuzz_targets/*.rs, manifest or lockfile changed"
    fi
    return 0
  fi

  SELECTED=("${wanted[@]}")
  SELECTION_REASON="changed targets: ${wanted[*]}"
  return 0
}

# ---------------------------------------------------------------------------
# Execution
# ---------------------------------------------------------------------------
OUTCOME_TARGETS=()
OUTCOME_STATES=()
FAILURES=0
COMPLETED=0

record() {
  OUTCOME_TARGETS+=("$1")
  OUTCOME_STATES+=("$2")
}

# The watchdog is the outer bound and libFuzzer's own `-max_total_time` is the
# inner one. When the watchdog fires, the budget was consumed by something that is
# not fuzzing — the compiled-before-timed trap in the workflow this replaces — so
# it is reported as incomplete, never as a completed run.
run_target() {
  local target="$1"
  local watchdog=$(( MAX_TOTAL_TIME + WATCHDOG_HEADROOM ))
  local rc=0

  echo "fuzz-run: build ${target}"
  if ! ( cd "${REPO_ROOT}" && cargo fuzz build "${target}" ); then
    echo "fuzz-run: ${target} did not build; it was never executed" >&2
    record "${target}" "build failed"
    FAILURES=$(( FAILURES + 1 ))
    return 1
  fi

  echo "fuzz-run: run ${target} for ${MAX_TOTAL_TIME}s (watchdog ${watchdog}s)"
  ( cd "${REPO_ROOT}" && timeout --signal=INT --kill-after="${KILL_AFTER}" "${watchdog}" \
      cargo fuzz run "${target}" -- "-max_total_time=${MAX_TOTAL_TIME}" ) || rc=$?

  case ${rc} in
    0)
      record "${target}" "completed ${MAX_TOTAL_TIME}s"
      COMPLETED=$(( COMPLETED + 1 ))
      return 0
      ;;
    124|137)
      echo "fuzz-run: ${target} was killed by the ${watchdog}s watchdog (exit ${rc}): the ${MAX_TOTAL_TIME}s budget was spent before libFuzzer finished, so this run is incomplete" >&2
      record "${target}" "incomplete (watchdog ${watchdog}s, exit ${rc})"
      ;;
    *)
      echo "fuzz-run: ${target} failed with exit ${rc}" >&2
      record "${target}" "failed (exit ${rc})"
      ;;
  esac
  FAILURES=$(( FAILURES + 1 ))
  local artifacts="${REPO_ROOT}/fuzz/artifacts/${target}"
  if [[ -d "${artifacts}" ]]; then
    echo "fuzz-run: crash artifacts for ${target} are in fuzz/artifacts/${target}" >&2
  fi
  return 1
}

write_summary() {
  local summary="## Fuzz run\n\nSelection: ${SELECTION_REASON}\n\n| target | outcome |\n| --- | --- |\n"
  local index
  for index in "${!OUTCOME_TARGETS[@]}"; do
    summary+="| ${OUTCOME_TARGETS[${index}]} | ${OUTCOME_STATES[${index}]} |\n"
  done
  summary+="\ncompleted: ${COMPLETED}, failed: ${FAILURES}\n"
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    printf '%b' "${summary}" >>"${GITHUB_STEP_SUMMARY}"
  fi
  printf 'fuzz-run: %s targets=%d completed=%d failed=%d\n' \
    "${SELECTION_REASON}" "${#SELECTED[@]}" "${COMPLETED}" "${FAILURES}"
  for index in "${!OUTCOME_TARGETS[@]}"; do
    printf 'fuzz-run: outcome %s: %s\n' "${OUTCOME_TARGETS[${index}]}" "${OUTCOME_STATES[${index}]}"
  done
}

main() {
  select_targets || exit 2

  if [[ ${#SELECTED[@]} -eq 0 ]]; then
    write_summary
    echo "fuzz-run: skipped — ${SELECTION_REASON} (no execution was expected)"
    exit 0
  fi

  local target
  for target in "${SELECTED[@]}"; do
    run_target "${target}" || true
  done

  write_summary
  if [[ ${FAILURES} -ne 0 ]]; then
    echo "fuzz-run: ${FAILURES} of ${#SELECTED[@]} selected target(s) did not complete" >&2
    exit 1
  fi
  exit 0
}

main
