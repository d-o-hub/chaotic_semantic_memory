#!/usr/bin/env bash
# Fixture for scripts/validate-skills.sh (issue #1167).
#
# The validator is a real gate - `.githooks/pre-commit` runs it before every
# commit when `.claude/skills` exists - so its contract needs a fixture that
# fails when the contract does. Every case replays the script inside a synthetic
# checkout (the script derives PROJECT_ROOT from its own location), because
# `.claude/skills` is gitignored and absent from CI.
#
# The cases encode the two measured defects: the old script enumerated only
# installed entries, so an empty adapter and a link pointing at the wrong
# canonical skill both exited 0; and its unquoted `for entry in $(find ...)`
# split a checkout path on its spaces, so a correct relative link in
# "dir with space" reported three bogus "not a symlink" entries and exited 1.
#
# Exit codes pinned here: 0 complete mapping, 1 findings, 2 could not run.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBJECT="${SCRIPT_DIR}/validate-skills.sh"
WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT
OUT="${WORK}/out.txt"

if [[ ! -x "${SUBJECT}" ]]; then
    echo "FAIL: ${SUBJECT} is missing or not executable" >&2
    exit 1
fi

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

# make_project <root> <skill...>
# Creates <root>/scripts/validate-skills.sh plus a canonical skill per name.
make_project() {
    local root="$1"
    shift
    mkdir -p "${root}/scripts" "${root}/.claude/skills" "${root}/.agents/skills"
    cp "${SUBJECT}" "${root}/scripts/validate-skills.sh"
    chmod +x "${root}/scripts/validate-skills.sh"
    local name
    for name in "$@"; do
        mkdir -p "${root}/.agents/skills/${name}"
        printf -- '---\nname: %s\n---\n' "${name}" > "${root}/.agents/skills/${name}/SKILL.md"
    done
}

expect_rc() { # expect_rc <label> <expected-rc> <root> [args...]
    local label="$1" want="$2" root="$3"
    shift 3
    local rc=0
    "${root}/scripts/validate-skills.sh" "$@" > "${OUT}" 2>&1 || rc=$?
    if [[ "${rc}" -eq "${want}" ]]; then
        ok "${label} (rc=${rc})"
    else
        no "${label}: rc=${rc}, want ${want}"
        sed -n '1,25p' "${OUT}"
    fi
}

expect_out() { # expect_out <label> <substring>
    if grep -Fq -- "$2" "${OUT}"; then
        ok "$1"
    else
        no "$1 (missing text: $2)"
        sed -n '1,25p' "${OUT}"
    fi
}

expect_no_out() { # expect_no_out <label> <substring>
    if grep -Fq -- "$2" "${OUT}"; then
        no "$1 (unexpected text: $2)"
        sed -n '1,25p' "${OUT}"
    else
        ok "$1"
    fi
}

expect_count() { # expect_count <label> <substring> <expected-count>
    local got
    got=$(grep -Fc -- "$2" "${OUT}")
    if [[ "${got}" -eq "$3" ]]; then
        ok "$1 (${got}x '$2')"
    else
        no "$1: got ${got}x '$2', want $3"
        sed -n '1,25p' "${OUT}"
    fi
}

echo "validate-skills.sh fixture"

# ── Complete mappings pass ──────────────────────────────────────────────────
REL="${WORK}/rel"
make_project "${REL}" a b
mkdir -p "${REL}/.claude/skills"
ln -s ../../.agents/skills/a "${REL}/.claude/skills/a"
ln -s ../../.agents/skills/b "${REL}/.claude/skills/b"
expect_rc "relative links, complete mapping" 0 "${REL}"
expect_out "relative links report success" "Complete mapping: 2 skill(s)"

ABS="${WORK}/abs"
make_project "${ABS}" a b
ln -s "${ABS}/.agents/skills/a" "${ABS}/.claude/skills/a"
ln -s "${ABS}/.agents/skills/b" "${ABS}/.claude/skills/b"
expect_rc "absolute links, complete mapping" 0 "${ABS}"

SPACED="${WORK}/dir with space"
make_project "${SPACED}" a
ln -s ../../.agents/skills/a "${SPACED}/.claude/skills/a"
expect_rc "correct relative link in a checkout path containing a space" 0 "${SPACED}"
expect_no_out "spaced path reports no bogus entries" "not a symlink"

NAMED="${WORK}/named"
make_project "${NAMED}" "with space"
ln -s "../../.agents/skills/with space" "${NAMED}/.claude/skills/with space"
expect_rc "canonical skill name containing a space" 0 "${NAMED}"

# ── Missing installations fail ──────────────────────────────────────────────
EMPTY="${WORK}/empty"
make_project "${EMPTY}" a b
rmdir "${EMPTY}/.claude/skills"
mkdir -p "${EMPTY}/.claude/skills"
expect_rc "empty adapter with canonical skills" 1 "${EMPTY}"
expect_out "empty adapter names a missing skill" "a: missing from .claude/skills"
expect_out "empty adapter names the other missing skill" "b: missing from .claude/skills"

ABSENT="${WORK}/absent"
make_project "${ABSENT}" a
rmdir "${ABSENT}/.claude/skills"
expect_rc "absent adapter directory with canonical skills" 1 "${ABSENT}"
expect_out "absent adapter points at setup-skills" "setup-skills.sh"

PARTIAL="${WORK}/partial"
make_project "${PARTIAL}" a b
ln -s ../../.agents/skills/a "${PARTIAL}/.claude/skills/a"
expect_rc "partial adapter (one of two)" 1 "${PARTIAL}"
expect_out "partial adapter names the missing skill" "b: missing from .claude/skills"
expect_no_out "partial adapter does not blame the installed skill" "a: missing from .claude/skills"

# ── Misdirected links fail, with and without --verbose ──────────────────────
MISDIRECTED="${WORK}/misdirected"
make_project "${MISDIRECTED}" a b
ln -s ../../.agents/skills/b "${MISDIRECTED}/.claude/skills/a"
expect_rc "misdirected link without --verbose" 1 "${MISDIRECTED}"
expect_out "misdirected link names the skill" "a: misdirected"
expect_out "misdirected link prints the expected directory" "Expected: ${MISDIRECTED}/.agents/skills/a"

expect_rc "misdirected link with --verbose" 1 "${MISDIRECTED}" --verbose
expect_out "verbose does not soften the verdict" "a: misdirected"

SWAPPED="${WORK}/swapped"
make_project "${SWAPPED}" a b
ln -s ../../.agents/skills/b "${SWAPPED}/.claude/skills/a"
ln -s ../../.agents/skills/a "${SWAPPED}/.claude/skills/b"
expect_rc "swapped pair" 1 "${SWAPPED}"
expect_count "swapped pair reports both directions" "misdirected" 2

# ── Structural defects fail ─────────────────────────────────────────────────
BROKEN="${WORK}/broken"
make_project "${BROKEN}" a
ln -s ../../.agents/skills/gone "${BROKEN}/.claude/skills/a"
expect_rc "broken symlink" 1 "${BROKEN}"
expect_out "broken symlink is named" "a: broken symlink"

NOTLINK="${WORK}/notlink"
make_project "${NOTLINK}" a
mkdir -p "${NOTLINK}/.claude/skills/a"
printf -- '---\nname: a\n---\n' > "${NOTLINK}/.claude/skills/a/SKILL.md"
expect_rc "directory instead of a symlink" 1 "${NOTLINK}"
expect_out "directory entry is named" "a: not a symlink"

UNEXPECTED="${WORK}/unexpected"
make_project "${UNEXPECTED}" a
ln -s ../../.agents/skills/a "${UNEXPECTED}/.claude/skills/a"
ln -s ../../.agents/skills/a "${UNEXPECTED}/.claude/skills/ghost"
expect_rc "installed entry with no canonical skill" 1 "${UNEXPECTED}"
expect_out "unexpected entry is named" "ghost: unexpected"

# ── Eligibility matches setup-skills.sh (a skill without SKILL.md is skipped) ─
ELIGIBLE="${WORK}/eligible"
make_project "${ELIGIBLE}" a b
rm "${ELIGIBLE}/.agents/skills/b/SKILL.md"
ln -s ../../.agents/skills/a "${ELIGIBLE}/.claude/skills/a"
expect_rc "canonical dir without SKILL.md is not expected" 0 "${ELIGIBLE}"
expect_no_out "skipped canonical dir is not advertised as missing" "b: missing"

ELIGIBLE_INSTALLED="${WORK}/eligible-installed"
make_project "${ELIGIBLE_INSTALLED}" a b
rm "${ELIGIBLE_INSTALLED}/.agents/skills/b/SKILL.md"
ln -s ../../.agents/skills/a "${ELIGIBLE_INSTALLED}/.claude/skills/a"
ln -s ../../.agents/skills/b "${ELIGIBLE_INSTALLED}/.claude/skills/b"
expect_rc "installed dir whose canonical copy lost SKILL.md" 1 "${ELIGIBLE_INSTALLED}"
expect_out "SKILL.md-less canonical copy becomes unexpected" "b: unexpected"

# ── Could-not-run is never a pass ───────────────────────────────────────────
NOSOURCE="${WORK}/nosource"
make_project "${NOSOURCE}"
rmdir "${NOSOURCE}/.agents/skills"
expect_rc "no canonical skills directory" 2 "${NOSOURCE}"

NOCANON="${WORK}/nocanon"
make_project "${NOCANON}"
expect_rc "no canonical skill with a SKILL.md" 2 "${NOCANON}"
expect_out "empty expectation set is refused, not passed" "would pass every adapter"

UNKNOWN="${WORK}/unknown"
make_project "${UNKNOWN}" a
expect_rc "unknown option" 2 "${UNKNOWN}" --nope

HELP="${WORK}/help"
make_project "${HELP}" a
expect_rc "--help" 0 "${HELP}" --help
expect_out "--help prints usage" "Usage: validate-skills.sh"

echo ""
echo "${RUNS} cases, ${FAILED} failed"
if [[ "${FAILED}" -gt 0 ]]; then
    echo "validate-skills fixture: FAIL"
    exit 1
fi
echo "validate-skills fixture: PASS"
