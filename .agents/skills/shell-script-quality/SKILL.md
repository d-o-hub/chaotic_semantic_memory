---
name: shell-script-quality
description: Ensure shell scripts pass ShellCheck linting and have BATS tests for complex logic. Use when writing or modifying shell scripts in scripts/ directory.
---

# Shell Script Quality

## When to Use

- Creating new shell scripts in `scripts/`
- Modifying existing shell scripts
- Scripts with complex logic (conditionals, loops, error handling)
- Scripts called by CI/CD pipelines

## Process

```text
1. Write Script
   - Follow ShellCheck-compliant patterns from start
   - Use set -euo pipefail for strict mode

2. Run ShellCheck
   shellcheck scripts/my-script.sh
   Fix all warnings before committing

3. Add BATS Tests (if complex)
   - Create test file in tests/bats/
   - Test happy path, error cases, edge cases

4. Verify
   - Script runs correctly locally
   - ShellCheck passes with no warnings
   - BATS tests pass (if applicable)
```

## Strict Mode Template

```bash
#!/usr/bin/env bash
set -euo pipefail

# Script description
# Usage: scripts/my-script.sh [options] <arg>

# Constants (use readonly)
readonly SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

# Functions before main logic
log_info() {
    echo "[INFO] $*"
}

log_error() {
    echo "[ERROR] $*" >&2
}

# Exit handlers
cleanup() {
    # Cleanup logic here
    :
}
trap cleanup EXIT

# Main logic
main() {
    local arg="${1:-default_value}"

    # Validate inputs
    if [[ ! -f "$arg" ]]; then
        log_error "File not found: $arg"
        exit 1
    fi

    log_info "Processing $arg"
    # ... main logic
}

main "$@"
```

## Common ShellCheck Warnings

| Code | Issue | Fix |
|------|-------|-----|
| SC2086 | Double quote to prevent globbing | `"$var"` not `$var` |
| SC2046 | Quote to avoid word splitting | `"$(cmd)"` not `$(cmd)` |
| SC2034 | Unused variable | Remove or prefix with `_` |
| SC2004 | Use $((..)) for arithmetic | `$((x + 1))` not `$(( $x + 1 ))` |
| SC2006 | Use $(..) not backticks | `$(cmd)` not `` `cmd` `` |
| SC2010 | Don't use ls | Use globs: `for f in *.txt` |
| SC2181 | Check exit code directly | `if cmd; then` not `cmd; if [ $? -eq 0 ]` |
| SC2230 | Use `command -v` not `which` | `command -v git` not `which git` |

## ShellCheck Inline Directives

```bash
# shellcheck disable=SC2086  # Explanation of why
some_command $unquoted_args  # Intentional word splitting

# shellcheck source=scripts/common.sh
source "${SCRIPT_DIR}/common.sh"
```

## BATS Test Template

```bash
#!/usr/bin/env bats

# tests/bats/my-script.bats

setup() {
    # Create temp directory for test files
    TEST_DIR="$(mktemp -d)"
    export TEST_DIR
}

teardown() {
    rm -rf "$TEST_DIR"
}

@test "happy path: process valid input" {
    echo "test content" > "${TEST_DIR}/input.txt"
    run scripts/my-script.sh "${TEST_DIR}/input.txt"

    [ "$status" -eq 0 ]
    [[ "$output" == *"Processing"* ]]
}

@test "error case: missing file" {
    run scripts/my-script.sh "${TEST_DIR}/nonexistent.txt"

    [ "$status" -eq 1 ]
    [[ "$output" == *"not found"* ]]
}

@test "edge case: empty input" {
    touch "${TEST_DIR}/empty.txt"
    run scripts/my-script.sh "${TEST_DIR}/empty.txt"

    [ "$status" -eq 0 ]
}
```

## BATS Installation

```bash
# Ubuntu/Debian
sudo apt-get install bats

# macOS
brew install bats-core

# Run tests
bats tests/bats/
```

## CI Integration

```yaml
# In .github/workflows/ci.yml
shellcheck:
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Install ShellCheck
      run: sudo apt-get install shellcheck
    - name: Run ShellCheck
      run: shellcheck scripts/*.sh

bats-tests:
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Install BATS
      run: sudo apt-get install bats
    - name: Run BATS tests
      run: bats tests/bats/
```

## Gate scripts (`check-*.sh` + `test-*.sh` in scripts/)

A gate is a sensor, not a script: its value is the finding it would print, so it must be
built to fail. Three rules, each learned from a gate that reported clean while checking
nothing (`references/sensor-sharpness.md` carries the measurements and the code shapes):

- **Probe every pattern before believing a zero.** Run each regex against a known positive
  *and* a known negative at startup; if either mismatches, the audit did not run. glibc
  `grep -E` reads an unmatched `)` as a literal, so a typo'd pattern passes every input
  forever. `awk '…END{exit !found}' | grep -q .` can never pass — use awk's exit status.
- **Three exit codes, always.** `0` clean verdict, `1` finding, `2` *could not run* (missing
  dependency, unreadable file, empty inventory, parser disagreement). Never collapse 2 into
  1 or 0; callers must treat 2 as not-a-verdict. In Python `SystemExit("msg")` exits **1**,
  so a refusal needs `SystemExit(2)` explicitly.
- **Enumerate the expectation, not the artifact (issue #1167, 2026-12-17).** A
  validator that walks what is installed cannot see what is missing: with two
  canonical skills, `scripts/validate-skills.sh` exited 0 on an empty adapter, on a
  partial one, and on `a -> <canonical b>` without `--verbose` — while blocking
  commits from `.githooks/pre-commit`. Iterate the expected names, then reject
  extras; compare resolved destinations (`cd -P && pwd -P`), never link text; exit 2
  when the expectation set is empty. Measured: 37-case fixture, 23 red on the old
  script.
- **Neuter the subject, not the fixture.** After writing a gate, break it one direction at a
  time (mutate the checker's own source) and require the fixture to go red. A case that
  stays green under a mutation is asserting nothing — that is how #949's gate learned an
  empty scanned-script list was a pass, and how #964's verifier learned two of six
  mutations escaped until their tests were added.

## Quality Checklist

- [ ] Script starts with `#!/usr/bin/env bash`
- [ ] Uses `set -euo pipefail` for strict mode
- [ ] All variables are quoted (`"$var"`)
- [ ] Uses `[[ ]]` for conditionals (not `[ ]`)
- [ ] Uses `$((..))` for arithmetic
- [ ] Uses `local` for function-scoped variables
- [ ] ShellCheck passes with no warnings
- [ ] BATS tests cover happy path and errors (if complex)
- [ ] Gate scripts probe their own patterns and exit `2` when they cannot run
- [ ] Every fixture case goes red when the subject is neutered (one mutation per rule)
- [ ] CI pipeline runs ShellCheck automatically
