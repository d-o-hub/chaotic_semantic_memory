#!/usr/bin/env bash
# test-dependabot-automerge-step.sh — issue #1166: the auto-merge step must only
# merge on evidence it actually read, and must bind the head it inspected.
#
# WHY THIS EXISTS AT ALL: the merge decision is inline workflow shell, so no Rust
# test and no `--lib` mutant can ever see it — `.github/workflows/*.yml` is outside
# the mutation surface and the step only runs on a 15-minute schedule. The three
# defects were each found by *replaying the step body*, so the replay is what gets
# committed here. The body is read out of the live workflow with PyYAML, never
# transcribed: a fixture that tests a copy of the step proves the copy.
#
# The properties, and the measurement behind each:
#   #1166a `gh pr checks … 2>/dev/null || echo 0` turned a failed lookup into
#          "zero failed checks". Measured 2026-12-17 on the shipped body: with the
#          checks call failing (no stdout, exit 1) and mergeStateStatus CLEAN, the
#          step printed "all checks green and branch is current" and issued
#          `gh pr merge 42 --squash --delete-branch`.
#   #1166b only `fail`/`cancel` buckets were counted, so a `pending` check merged.
#   #1166c the merge carried no `--match-head-commit`, so a bot push between the
#          inspection and the merge landed a commit no check had seen.
#
# `sleep` and `date` are stubbed: the step's 45-minute wait and its 10-second retry
# backoff are not the subject, and a replay that really slept would never run in
# validate.sh.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WORKFLOW="${REPO_ROOT}/.github/workflows/dependabot-auto-merge.yml"
JOB="auto-merge"
STEP_PREFIX="Merge the oldest labelled Dependabot PR"

if ! python3 -c 'import yaml' 2>/dev/null; then
    echo "SKIPPED — NOT A PASS: python3 has no PyYAML (apt: python3-yaml); the auto-merge step went un-replayed" >&2
    exit 0
fi

if [[ ! -f "${WORKFLOW}" ]]; then
    echo "FAIL: ${WORKFLOW} is missing" >&2
    exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; [[ -f "${OUT}" ]] && sed -n '1,20p' "${OUT}"; }

OUT="${WORK}/out.txt"
CALLS="${WORK}/calls"
BODY="${WORK}/step.sh"

# ---------------------------------------------------------------- extraction
# extract_step <out-file>: the run body of the merge step, rendered for a replay.
extract_step() {
    local out="$1"
    python3 - "${WORKFLOW}" "${JOB}" "${STEP_PREFIX}" "${out}" <<'PY'
import sys, yaml
workflow, job, prefix, out = sys.argv[1:5]
doc = yaml.safe_load(open(workflow, encoding='utf-8'))
steps = doc['jobs'][job]['steps']
matches = [s for s in steps if str(s.get('name', '')).startswith(prefix)]
if len(matches) != 1:
    sys.exit('fixture: %r matched %d steps in job %r of %s (need exactly 1)'
             % (prefix, len(matches), job, workflow))
body = matches[0]['run']
# The runner interpolates these; the fixture supplies literals so a replay can
# never quietly read a live expression off the machine it runs on.
body = body.replace('${{ github.repository }}', 'd-o-hub/chaotic_semantic_memory')
body = body.replace('${{ inputs.pr }}', '42')
# Stubs for the wait and the logging clock: `date +%s` advances 5s per call, so a
# bounded loop finishes in milliseconds, and `date -u` is constant.
stubs = r'''
sleep() { :; }
date() {
    case "$*" in
        "+%s") _n=$(cat "${DATE_COUNTER:-/dev/null}" 2>/dev/null || echo 1000)
               echo $((_n + 5)); echo $((_n + 5)) > "${DATE_COUNTER:-/dev/null}" ;;
        "-u "*) echo "00:00:00Z" ;;
        *) echo "date stub: $*" >&2; return 1 ;;
    esac
}
'''
open(out, 'w', encoding='utf-8').write(stubs.lstrip('\n') + body)
PY
}

# ---------------------------------------------------------------- gh stub
# A fake `gh` that serves the scenario's JSON and applies --jq itself, so the
# replayed body's own jq expressions are what runs — a stub that pre-filtered would
# test the stub's jq, not the step's.
write_gh_stub() {
    local bin="$1"
    mkdir -p "${bin}"
    cat > "${bin}/gh" <<'STUB'
#!/usr/bin/env bash
set -uo pipefail
printf '%s\n' "$*" >> "${GH_CALLS}"

args=("$@")
jqexpr=""
pos=()
i=0
while [[ $i -lt ${#args[@]} ]]; do
    case "${args[$i]}" in
        --json) i=$((i + 2)) ;;
        --jq)   jqexpr="${args[$((i + 1))]}"; i=$((i + 2)) ;;
        --limit|--match-head-commit) i=$((i + 2)) ;;
        --*)    i=$((i + 1)) ;;
        *)      pos+=("${args[$i]}"); i=$((i + 1)) ;;
    esac
done

emit() {
    if [[ -n "${jqexpr}" ]]; then
        printf '%s' "$1" | jq -r "${jqexpr}"
    else
        printf '%s\n' "$1"
    fi
}

next_file() { # next_file <stem> — vue.1.json, vue.2.json, … falling back to the last
    # `local a="$1" b="${a}…"` expands every argument before assigning any of them,
    # so `b` would read an unset `a` under `set -u`. Assign on separate lines.
    local stem="$1"
    local counter="${SCEN}/.${stem}.n"
    local n payload
    n=$(cat "${counter}" 2>/dev/null || echo 0)
    n=$((n + 1))
    echo "${n}" > "${counter}"
    payload="${SCEN}/${stem}.${n}.json"
    [[ -f "${payload}" ]] || payload="${SCEN}/${stem}.json"
    [[ -f "${payload}" ]] && cat "${payload}"
}

case "${pos[*]:-}" in
    "pr view "*)
        payload="$(next_file view)"
        [[ -n "${payload}" ]] || { echo "gh: view stub empty" >&2; exit 1; }
        emit "${payload}"
        ;;
    "pr checks "*)
        payload="$(next_file checks)"
        [[ -n "${payload}" ]] && emit "${payload}"
        exit "$(cat "${SCEN}/checks.exit" 2>/dev/null || echo 0)"
        ;;
    "pr merge "*)
        rc=$(cat "${SCEN}/merge.exit" 2>/dev/null || echo 0)
        echo "fake-gh: merge rc=${rc}" >&2
        exit "${rc}"
        ;;
    "pr update-branch "*) exit "$(cat "${SCEN}/update.exit" 2>/dev/null || echo 0)" ;;
    "pr list "*) cat "${SCEN}/list.out" 2>/dev/null || true ;;
    *) echo "fake-gh: unstubbed call: $*" >&2; exit 3 ;;
esac
STUB
    chmod +x "${bin}/gh"
}

# ---------------------------------------------------------------- replay
# replay <label> — runs the extracted body against the current scenario files.
replay() {
    : > "${CALLS}"
    : > "${WORK}/date.counter"
    local rc=0
    PATH="${WORK}/bin:${PATH}" \
        GH_CALLS="${CALLS}" \
        SCEN="${WORK}/scenario" \
        DATE_COUNTER="${WORK}/date.counter" \
        GH_REPO="d-o-hub/chaotic_semantic_memory" \
        PR_INPUT="42" \
        MAX_WAIT_SECONDS="20" \
        MAX_LOOKUP_RETRIES="2" \
        bash "${BODY}" > "${OUT}" 2>&1 || rc=$?
    echo "${rc}" > "${WORK}/rc"
}

scenario() { # scenario <view-json|-> [checks-json|checks.exit]
    rm -rf "${WORK}/scenario"
    mkdir -p "${WORK}/scenario"
    printf '%s' "$1" > "${WORK}/scenario/view.json"
    if [[ -n "${2:-}" ]]; then
        printf '%s' "$2" > "${WORK}/scenario/checks.json"
    fi
    if [[ -n "${3:-}" ]]; then
        printf '%s' "$3" > "${WORK}/scenario/checks.exit"
    fi
}

merges() { grep -c 'pr merge' "${CALLS}" 2>/dev/null || true; }
last_rc() { cat "${WORK}/rc"; }
saw() { grep -qi -- "$1" "${OUT}"; }

echo "dependabot auto-merge step fixture"
write_gh_stub "${WORK}/bin"
extract_step "${BODY}"

# ── Structural: the two shapes that were the defect ─────────────────────────
# Comment lines are stripped first: the fixed body *quotes* the old swallow in the
# comment that explains it, and a check that cannot tell code from prose would make
# documenting the defect impossible.
CODE_ONLY="${WORK}/step.code.sh"
grep -v '^[[:space:]]*#' "${BODY}" > "${CODE_ONLY}"
if grep -q '2>/dev/null || echo 0' "${CODE_ONLY}"; then
    no "the step still converts a failed checks lookup into a zero count"
else
    ok "no \`2>/dev/null || echo 0\` swallow in the step"
fi
if grep -q 'pr merge .*--match-head-commit' "${BODY}"; then
    ok "the merge binds the inspected head with --match-head-commit"
else
    no "the merge does not bind the inspected head"
fi
if grep -q 'headRefOid' "${BODY}"; then
    ok "the merge state is read with the head it was observed on"
else
    no "the inspected head is never captured"
fi

CLEAN='{"state":"OPEN","mergeStateStatus":"CLEAN","mergeable":"MERGEABLE","headRefOid":"1111111111111111111111111111111111111111"}'

# ── A: the checks lookup fails → refuse, never merge ────────────────────────
scenario "${CLEAN}" '' '1'
replay "lookup failure"
if [[ "$(merges)" == "0" ]]; then ok "A: a failed checks lookup merges nothing"; else no "A: merged on a failed checks lookup"; fi
if [[ "$(last_rc)" != "0" ]]; then ok "A: exits non-zero (rc=$(last_rc))"; else no "A: exited 0 after a failed lookup"; fi
if saw "missing evidence"; then ok "A: names the missing evidence"; else no "A: refusal does not say why"; fi
lookups=$(grep -c 'pr checks' "${CALLS}" || true)
if [[ "${lookups}" -ge 2 && "${lookups}" -le 3 ]]; then
    ok "A: retried the lookup ${lookups} times, bounded"
else
    no "A: lookup attempts = ${lookups} (want 2-3: one retryable, bounded)"
fi

# ── B: a pending bucket is not green ────────────────────────────────────────
scenario "${CLEAN}" '[{"bucket":"pending","name":"codacy"}]'
replay "pending bucket"
if [[ "$(merges)" == "0" ]]; then ok "B: a pending check blocks the merge"; else no "B: merged with a pending check"; fi

# ── C: a failing bucket refuses and names it ────────────────────────────────
scenario "${CLEAN}" '[{"bucket":"fail","name":"lint"},{"bucket":"pass","name":"test"}]'
replay "failing bucket"
if [[ "$(merges)" == "0" ]]; then ok "C: a failing check blocks the merge"; else no "C: merged with a failing check"; fi
if saw "FAIL lint"; then ok "C: names the failing check"; else no "C: failure listing unreachable"; fi

# ── D: green + CLEAN merges exactly once, pinned to the head ────────────────
scenario "${CLEAN}" '[{"bucket":"pass","name":"lint"},{"bucket":"skipping","name":"miri"}]'
replay "all green"
if [[ "$(merges)" == "1" ]]; then ok "D: one merge on a green, current branch"; else no "D: merge count = $(merges), want 1"; fi
if grep -q 'pr merge 42 --squash --delete-branch --match-head-commit 1111111111111111111111111111111111111111' "${CALLS}"; then
    ok "D: the merge carries the inspected head"
else
    no "D: merge is not bound to the inspected head"
fi
if [[ "$(last_rc)" == "0" ]]; then ok "D: exits 0 after merging"; else no "D: rc=$(last_rc) after a successful merge"; fi
if grep -q 'skipping' "${OUT}" && saw "FAIL skipping"; then no "D: a skipped check is treated as a failure"; else ok "D: a skipped check is not a failure"; fi

# ── E: the head moves between inspection and merge → the merge is refused ───
scenario "${CLEAN}" '[{"bucket":"pass","name":"lint"}]'
printf '1' > "${WORK}/scenario/merge.exit"
replay "head moved"
if [[ "$(merges)" == "1" ]]; then ok "E: exactly one merge attempt, not a retry storm"; else no "E: merge attempts = $(merges)"; fi
if [[ "$(last_rc)" != "0" ]]; then ok "E: a refused (stale-head) merge fails the step"; else no "E: a refused merge exited 0"; fi

# ── F: a cancelled bucket is treated like a failure ─────────────────────────
scenario "${CLEAN}" '[{"bucket":"cancel","name":"build"}]'
replay "cancelled bucket"
if [[ "$(merges)" == "0" ]]; then ok "F: a cancelled check blocks the merge"; else no "F: merged with a cancelled check"; fi

# ── G: a closed/merged PR is refused ────────────────────────────────────────
scenario '{"state":"MERGED","mergeStateStatus":"UNKNOWN","mergeable":"UNKNOWN","headRefOid":"1111111111111111111111111111111111111111"}' '[{"bucket":"pass","name":"lint"}]'
replay "not open"
if [[ "$(merges)" == "0" ]]; then ok "G: a non-OPEN PR is never merged"; else no "G: merged a non-OPEN PR"; fi

# ── H: BEHIND then CLEAN → one update, then one merge at the newer head ─────
scenario '{"state":"OPEN","mergeStateStatus":"BEHIND","mergeable":"MERGEABLE","headRefOid":"1111111111111111111111111111111111111111"}' '[{"bucket":"pass","name":"lint"}]'
printf '%s' '{"state":"OPEN","mergeStateStatus":"CLEAN","mergeable":"MERGEABLE","headRefOid":"2222222222222222222222222222222222222222"}' > "${WORK}/scenario/view.2.json"
replay "behind then clean"
if grep -q 'pr update-branch' "${CALLS}"; then ok "H: an out-of-date branch is updated"; else no "H: no update-branch call"; fi
if grep -q -- '--match-head-commit 2222222222222222222222222222222222222222' "${CALLS}"; then
    ok "H: the merge is pinned to the head inspected after the update"
else
    no "H: merge did not use the post-update head"
fi

# ── I: sharpness control — un-fix the body and require the defects back ─────
# Swaps the whole CLEAN block back to the shipped #1166 shape (the one-liner that
# swallowed the lookup and merged without a head pin) and requires case A's defect
# to reappear. Without this the fixture could pass on a step that had regressed.
UNFIXED="${WORK}/step.unfixed.sh"
python3 - "${BODY}" "${UNFIXED}" <<'PY'
import sys

SHIPPED = """            if [ "$merge_state" = "CLEAN" ]; then
              failed=$(gh pr checks "$pr" --json bucket --jq '[.[]|select(.bucket=="fail" or .bucket=="cancel")]|length' 2>/dev/null || echo 0)
              if [ "$failed" != "0" ]; then
                echo "::error title=Dependabot auto-merge::#$pr has $failed failed/cancelled check(s); leaving it for a human"
                exit 1
              fi
              echo "all checks green and branch is current; merging #$pr"
              gh pr merge "$pr" --squash --delete-branch
              exit 0
            fi
"""

src, out = sys.argv[1], sys.argv[2]
lines = open(src, encoding='utf-8').read().splitlines(keepends=True)
result = []
inside = False
replaced = False
closer = None
for line in lines:
    if not inside and line.strip() == 'if [ "$merge_state" = "CLEAN" ]; then':
        inside = True
        replaced = True
        # PyYAML strips the `run: |` block scalar's common indentation, so the block
        # sits at 2 spaces here, not the 12 the YAML file shows. Derive the closing
        # indentation from the opening line instead of hard-coding either.
        closer = (len(line) - len(line.lstrip())) * ' ' + 'fi'
        result.append(SHIPPED)
        continue
    if inside:
        if line.rstrip('\n') == closer:
            inside = False
        continue
    result.append(line)
if inside:
    sys.exit('fixture control: the CLEAN block never closed')
if not replaced:
    sys.exit('fixture control: CLEAN block not found; the mutation did not apply')
open(out, 'w', encoding='utf-8').write(''.join(result))
PY
cp "${BODY}" "${WORK}/step.fixed.sh"
cp "${UNFIXED}" "${BODY}"
scenario "${CLEAN}" '' '1'
replay "control: lookup failure on the un-fixed body"
if [[ "$(merges)" != "0" ]]; then
    ok "I: the un-fixed body merges on a failed lookup (control is sharp)"
else
    no "I: the control body did NOT reproduce the defect — the case proves nothing"
fi
cp "${WORK}/step.fixed.sh" "${BODY}"

# ── J: no inspected head → never merge blind ────────────────────────────────
scenario '{"state":"OPEN","mergeStateStatus":"CLEAN","mergeable":"MERGEABLE"}' '[{"bucket":"pass","name":"lint"}]'
replay "head missing"
if [[ "$(merges)" == "0" ]]; then ok "J: a missing headRefOid refuses the merge"; else no "J: merged without knowing the head"; fi

echo ""
echo "${RUNS} cases, ${FAILED} failed"
if [[ "${FAILED}" -gt 0 ]]; then
    echo "dependabot auto-merge fixture: FAIL"
    exit 1
fi
echo "dependabot auto-merge fixture: PASS"
