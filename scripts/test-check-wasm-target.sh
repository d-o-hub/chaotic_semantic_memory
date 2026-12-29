#!/usr/bin/env bash
# test-check-wasm-target.sh - deterministic cases for check-wasm-target.sh
# =============================================================================
# Builds a throwaway tree where `cargo` and `rustup` are stubs that record their
# argv, then asserts what issue #1203 was about: the *command* this repository
# compiles for wasm32. A wrong package, a wrong target or an extra
# `--features wasm` must fail here without needing a Rust build.
#
# Cases:
#   1. target installed, cargo ok -> exit 0 and the exact canonical argv
#   2. target installed, cargo fails -> cargo's status propagates
#   3. target installed, --require-target, cargo ok -> exit 0
#   4. target missing -> exit 3 (skip, not a pass) and cargo is never invoked
#   5. target missing, --require-target -> exit 1 and cargo is never invoked
#   6. unknown argument -> exit 2 and cargo is never invoked
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/check-wasm-target.sh"
EXPECTED_ARGV="check --target wasm32-unknown-unknown -p csm-wasm"

if [[ ! -x "${SUBJECT}" ]]; then
    echo "❌ ${SUBJECT} is missing or not executable" >&2
    exit 1
fi

TEST_DIR="$(mktemp -d)"
trap 'rm -rf "${TEST_DIR}"' EXIT

mkdir -p "${TEST_DIR}/scripts" "${TEST_DIR}/bin"
cp "${SUBJECT}" "${TEST_DIR}/scripts/check-wasm-target.sh"

cat > "${TEST_DIR}/bin/rustup" <<'RUSTUP_STUB'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${1:-}" == "target" && "${2:-}" == "list" && "${3:-}" == "--installed" ]]; then
    if [[ -n "${STUB_INSTALLED_TARGETS:-}" ]]; then
        printf '%s\n' "${STUB_INSTALLED_TARGETS}"
    fi
    exit 0
fi
echo "rustup stub: unexpected arguments: $*" >&2
exit 90
RUSTUP_STUB

cat > "${TEST_DIR}/bin/cargo" <<'CARGO_STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "${STUB_CARGO_LOG}"
exit "${STUB_CARGO_STATUS:-0}"
CARGO_STUB

chmod +x "${TEST_DIR}/bin/rustup" "${TEST_DIR}/bin/cargo"

FAILURES=0
CARGO_LOG="${TEST_DIR}/cargo.log"
RUN_STATUS=0
RUN_OUTPUT=""

pass_case() {
    echo "✅ $1"
}

fail_case() {
    echo "❌ $1" >&2
    FAILURES=$((FAILURES + 1))
}

expect_status() {
    local description="$1" expected="$2"
    if [[ "${RUN_STATUS}" -eq "${expected}" ]]; then
        pass_case "${description}"
    else
        fail_case "${description} (exit ${RUN_STATUS}, expected ${expected}; output: ${RUN_OUTPUT})"
    fi
}

expect_argv() {
    local description="$1" recorded
    recorded="$(cat "${CARGO_LOG}")"
    if [[ "${recorded}" == "${EXPECTED_ARGV}" ]]; then
        pass_case "${description}"
    else
        fail_case "${description} (argv '${recorded}', expected '${EXPECTED_ARGV}')"
    fi
}

expect_cargo_untouched() {
    local description="$1"
    if [[ ! -s "${CARGO_LOG}" ]]; then
        pass_case "${description}"
    else
        fail_case "${description} (cargo was invoked as '$(cat "${CARGO_LOG}")')"
    fi
}

expect_cargo_attempted() {
    local description="$1"
    if [[ -s "${CARGO_LOG}" ]]; then
        pass_case "${description}"
    else
        fail_case "${description} (cargo was never invoked)"
    fi
}

expect_output() {
    local description="$1" needle="$2"
    if [[ "${RUN_OUTPUT}" == *"${needle}"* ]]; then
        pass_case "${description}"
    else
        fail_case "${description} ('${needle}' not in '${RUN_OUTPUT}')"
    fi
}

# Runs the subject with the stub PATH; sets RUN_STATUS and RUN_OUTPUT.
run_subject() {
    local installed="$1"
    shift
    : > "${CARGO_LOG}"
    RUN_STATUS=0
    RUN_OUTPUT="$(
        PATH="${TEST_DIR}/bin:${PATH}" \
            STUB_INSTALLED_TARGETS="${installed}" \
            STUB_CARGO_LOG="${CARGO_LOG}" \
            STUB_CARGO_STATUS="${STUB_STATUS:-0}" \
            bash "${TEST_DIR}/scripts/check-wasm-target.sh" "$@" 2>&1
    )" || RUN_STATUS=$?
}

echo "Test 1: installed target and a passing cargo run the canonical command"
run_subject "wasm32-unknown-unknown"
expect_status "exit status is 0" 0
expect_argv "argv is exactly '${EXPECTED_ARGV}'"

echo "Test 2: a failing cargo propagates its status"
STUB_STATUS=101 run_subject "wasm32-unknown-unknown"
expect_status "exit status is cargo's 101" 101
expect_cargo_attempted "the command was still attempted"

echo "Test 3: --require-target passes when the target is installed"
run_subject "wasm32-unknown-unknown" --require-target
expect_status "exit status is 0" 0
expect_argv "argv is unchanged by --require-target"

echo "Test 4: a missing target skips without invoking cargo"
run_subject "aarch64-unknown-linux-gnu"
expect_status "exit status is 3, a skip rather than a pass" 3
expect_output "the skip is reported" "skip: wasm32-unknown-unknown"
expect_cargo_untouched "cargo was not invoked"

echo "Test 5: --require-target fails on a missing target, without invoking cargo"
run_subject "aarch64-unknown-linux-gnu" --require-target
expect_status "exit status is 1" 1
expect_cargo_untouched "cargo was not invoked"

echo "Test 6: an unknown argument is a usage error, not a silent pass"
run_subject "wasm32-unknown-unknown" --require-targt
expect_status "exit status is 2" 2
expect_cargo_untouched "cargo was not invoked"

if [[ "${FAILURES}" -ne 0 ]]; then
    echo "❌ ${FAILURES} case(s) failed" >&2
    exit 1
fi

echo "All check-wasm-target cases passed!"
