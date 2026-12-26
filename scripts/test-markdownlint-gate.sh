#!/usr/bin/env bash
# scripts/test-markdownlint-gate.sh — fixture for scripts/markdownlint-gate.sh (issue #1197).
#
# The gate's failure mode is a pass-for-the-wrong-reason one: a filter that drops too
# much reports success over zero files, which is exactly how the pre-commit hook came to
# be red on `main` while nothing noticed. The stub records what the gate asked
# markdownlint to lint, so these cases assert the *file set*, not only the exit code.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/markdownlint-gate.sh"
TEST_DIR="$(mktemp -d)"
trap 'rm -rf "${TEST_DIR}"' EXIT

mkdir -p "${TEST_DIR}/bin" "${TEST_DIR}/repo/scripts" "${TEST_DIR}/repo/progress" "${TEST_DIR}/repo/plans/adr"
cp "${SUBJECT}" "${TEST_DIR}/repo/scripts/markdownlint-gate.sh"
cp "${SCRIPT_DIR}/../.markdownlint.json" "${TEST_DIR}/repo/.markdownlint.json"

printf '# Progress\n\n%s\n' "$(head -c 400 /dev/zero | tr '\0' 'x')" > "${TEST_DIR}/repo/progress/PROGRESS.md"
printf '# Adr\n\n%s\n' "$(head -c 400 /dev/zero | tr '\0' 'x')" > "${TEST_DIR}/repo/plans/adr/0001-record.md"
printf '# Changelog\n' > "${TEST_DIR}/repo/CHANGELOG.md"
printf '# Docs\n\nA short line.\n' > "${TEST_DIR}/repo/GUIDE.md"

cat > "${TEST_DIR}/bin/markdownlint" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" > "${MARKDOWNLINT_LINTED_RECORD}"
[[ -n "$(grep -v '^--config$\|^/.*\.markdownlint\.json$' "${MARKDOWNLINT_LINTED_RECORD}" || true)" ]] || exit 3
exit 0
STUB
chmod +x "${TEST_DIR}/bin/markdownlint"

run_gate() {
    MARKDOWNLINT_LINTED_RECORD="${TEST_DIR}/linted" \
        PATH="${TEST_DIR}/bin:${PATH}" \
        /usr/bin/bash "${TEST_DIR}/repo/scripts/markdownlint-gate.sh" "$@"
}

# 1. `--all` (no arguments) skips the records and the generated changelog, keeps the guide.
if ! run_gate >/dev/null 2>&1; then
    echo "FAIL: the gate failed over a clean tree" >&2
    exit 1
fi
linted="$(cat "${TEST_DIR}/linted")"
if [[ "${linted}" == *"progress/PROGRESS.md"* || "${linted}" == *"plans/adr/0001-record.md"* ]]; then
    echo "FAIL: the gate handed the append-only records to markdownlint: ${linted}" >&2
    exit 1
fi
if [[ "${linted}" != *"GUIDE.md"* ]]; then
    echo "FAIL: the gate dropped an authored document: ${linted}" >&2
    exit 1
fi
echo "PASS: the tree-wide run lints the guide and skips the records and the changelog"

# 2. The hook hands over explicit paths — absolute ones, as pre-commit does. A staged
#    record must still be filtered, or every progress append needs `SKIP=markdownlint`.
run_gate "${TEST_DIR}/repo/progress/PROGRESS.md" "${TEST_DIR}/repo/GUIDE.md" >/dev/null 2>&1
linted="$(cat "${TEST_DIR}/linted")"
if [[ "${linted}" == *"PROGRESS.md"* ]]; then
    echo "FAIL: an absolute staged record path reached markdownlint: ${linted}" >&2
    exit 1
fi
if [[ "${linted}" != *"GUIDE.md"* ]]; then
    echo "FAIL: an absolute staged document path was dropped: ${linted}" >&2
    exit 1
fi
echo "PASS: absolute staged paths are filtered against the same exclusions"

# 3. Only records staged: nothing to lint, and the gate says so instead of passing silently.
output="$(run_gate "${TEST_DIR}/repo/plans/adr/0001-record.md" 2>&1)"
if [[ "${output}" != *"skip: no in-scope markdown files"* ]]; then
    echo "FAIL: an all-records commit did not report the empty file set: ${output}" >&2
    exit 1
fi
echo "PASS: an all-records commit reports an empty in-scope set"

# 4. Findings propagate: the stub's exit code is the gate's.
cat > "${TEST_DIR}/bin/markdownlint" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
exit 1
STUB
chmod +x "${TEST_DIR}/bin/markdownlint"
set +e
run_gate >/dev/null 2>&1
status=$?
set -e
if [[ ${status} -ne 1 ]]; then
    echo "FAIL: a markdownlint finding returned ${status}, not 1" >&2
    exit 1
fi
echo "PASS: markdownlint findings fail the gate"

# 5. Missing markdownlint is an explicit non-pass, never a silent pass.
if PATH="${TEST_DIR}/empty-bin:/usr/bin:/bin" command -v markdownlint >/dev/null 2>&1; then
    echo "FAIL: markdownlint resolved on the empty PATH this case relies on" >&2
    exit 1
fi
set +e
output="$(PATH="${TEST_DIR}/empty-bin:/usr/bin:/bin" \
    /usr/bin/bash "${TEST_DIR}/repo/scripts/markdownlint-gate.sh" 2>&1)"
status=$?
set -e
if [[ ${status} -ne 0 ]]; then
    echo "FAIL: a missing markdownlint returned ${status}: ${output}" >&2
    exit 1
fi
if [[ "${output}" != *"SKIPPED — NOT A PASS"* ]]; then
    echo "FAIL: a missing markdownlint was not classified explicitly: ${output}" >&2
    exit 1
fi
echo "PASS: markdownlint absence is reported as an explicit non-pass"
