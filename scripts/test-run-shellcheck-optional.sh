#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/run-shellcheck-optional.sh"
TEST_DIR="$(mktemp -d)"
trap 'rm -rf "${TEST_DIR}"' EXIT

mkdir -p "${TEST_DIR}/bin"
set +e
OUTPUT="$(CSM_ENABLE_SHELLCHECK=true PATH="${TEST_DIR}/bin" /usr/bin/bash "${SUBJECT}" ignored.sh 2>&1)"
STATUS=$?
set -e
if [[ ${STATUS} -eq 0 && "${OUTPUT}" == *"SKIPPED — NOT A PASS: ShellCheck was requested but is not installed"* ]]; then
    echo "PASS: missing optional ShellCheck is reported as an explicit non-pass"
else
    echo "FAIL: missing ShellCheck returned ${STATUS}: ${OUTPUT}" >&2
    exit 1
fi

OUTPUT="$(CSM_ENABLE_SHELLCHECK=false /usr/bin/bash "${SUBJECT}" ignored.sh)"
if [[ "${OUTPUT}" == *"SKIPPED — NOT A PASS: ShellCheck is opt-in"* ]]; then
    echo "PASS: disabled ShellCheck is clearly outside the required gate graph"
else
    echo "FAIL: disabled ShellCheck was not classified explicitly: ${OUTPUT}" >&2
    exit 1
fi

# The enabled path was untested, which is how `--severity=error` survived in a repository
# whose shell bar is "passes with no warnings": every real finding is a warning, so the gate
# could not fire (measured 2026-12-18: 0 findings at error severity, 15 at warning). The stub
# answers by *severity*, so this case goes red if the runner lowers its threshold again.
cat > "${TEST_DIR}/bin/shellcheck" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" > "${SHELLCHECK_ARGS_RECORD}"
severity="error"
previous=""
for arg in "$@"; do
    # Both spellings are accepted so the stub keeps working if the runner is written as
    # `--severity warning` instead of `--severity=warning`.
    case "${arg}" in
        --severity=*) severity="${arg#--severity=}" ;;
        *) [[ "${previous}" == "--severity" ]] && severity="${arg}" ;;
    esac
    previous="${arg}"
done
if [[ "${severity}" == "warning" ]]; then
    echo "In stub.sh line 1:" >&2
    echo "  SC2046 (warning): Quote this to prevent word splitting." >&2
    exit 1
fi
exit 0
STUB
chmod +x "${TEST_DIR}/bin/shellcheck"

set +e
OUTPUT="$(SHELLCHECK_ARGS_RECORD="${TEST_DIR}/args.txt" CSM_ENABLE_SHELLCHECK=true \
    PATH="${TEST_DIR}/bin:${PATH}" /usr/bin/bash "${SUBJECT}" subject-one.sh subject-two.sh 2>&1)"
STATUS=$?
set -e
if [[ ${STATUS} -ne 0 ]]; then
    echo "PASS: an enabled ShellCheck fails on a warning-severity finding"
else
    echo "FAIL: the enabled gate passed a warning-severity finding (severity threshold too high): ${OUTPUT}" >&2
    exit 1
fi
if [[ -f "${TEST_DIR}/args.txt" ]] && grep -q "subject-two.sh" "${TEST_DIR}/args.txt"; then
    echo "PASS: the runner forwards every script it was given"
else
    echo "FAIL: the runner did not forward its script arguments: $(cat "${TEST_DIR}/args.txt" 2>/dev/null)" >&2
    exit 1
fi
