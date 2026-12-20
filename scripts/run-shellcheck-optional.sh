#!/usr/bin/env bash
set -euo pipefail

if [[ "${CSM_ENABLE_SHELLCHECK:-false}" != "true" ]]; then
    echo "SKIPPED — NOT A PASS: ShellCheck is opt-in and outside the required gate graph"
    exit 0
fi

if ! command -v shellcheck >/dev/null 2>&1; then
    echo "SKIPPED — NOT A PASS: ShellCheck was requested but is not installed"
    exit 0
fi

if (($# == 0)); then
    echo "ERROR: ShellCheck was enabled but no scripts were supplied" >&2
    exit 2
fi

# `--severity=error` made this gate unable to fire: measured 2026-12-18, the whole
# `scripts/*.sh` + `.githooks/pre-commit` set has 0 findings at error severity and 15 at
# warning severity, so an enabled ShellCheck always passed while a real `SC2046` sat unfixed in
# the agent-mirror generator. Warnings are the class the shell-script-quality bar names
# ("passes with no warnings"), so they are what this checks. The script is named in the
# catalog row, not here, because that column is a substring match on names.
shellcheck --severity=warning "$@"
