#!/usr/bin/env bash
# =============================================================================
# validate-skills.sh - Verify the installed skill mapping is complete
# =============================================================================
# Usage: ./scripts/validate-skills.sh [--verbose]
#
# Compares .claude/skills/ (the installed adapter) against .agents/skills/ (the
# canonical set) in BOTH directions. Enumerating only what is installed cannot
# see what is absent, so before this the validator reported success for an empty
# adapter and for a link pointing at the wrong canonical skill (issue #1167,
# measured 2026-12-17: empty -> rc 0, `a -> b` -> rc 0 with "All symlinks
# valid", and the same tree with --verbose -> rc 0 plus one warning; the same
# unquoted loop made a *correct* relative link in a checkout path containing a
# space report three bogus "not a symlink" entries, rc 1). `.githooks/pre-commit`
# runs this script before every commit, so its verdict is a gate, not a note.
#
# A skill name is expected when .agents/skills/<name>/ carries a SKILL.md - the
# same eligibility rule scripts/setup-skills.sh applies when it creates the
# link, so the two cannot disagree about which names exist.
#
# Options:
#   --verbose    Show the resolved target of every entry
#   --help       Show this help message
#
# Exit codes:
#   0 - Complete mapping: every expected name installed, every entry a symlink
#       resolving to its own canonical directory
#   1 - Findings: missing, unexpected, misdirected, broken, non-symlink, or
#       SKILL.md-less entries
#   2 - Could not run (never a pass): no canonical skills directory, no skill
#       carrying a SKILL.md, or an unknown option
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
TARGET_DIR="${PROJECT_ROOT}/.claude/skills"
SOURCE_DIR="${PROJECT_ROOT}/.agents/skills"

VERBOSE=false

for arg in "$@"; do
    case $arg in
        --verbose|-v) VERBOSE=true ;;
        --help|-h)
            cat << 'EOF'
Usage: validate-skills.sh [--verbose]

Verify the .claude/skills/ mapping against .agents/skills/

Options:
  --verbose    Show the resolved target of every entry
  --help       Show this help message

Description:
  Compares both directions, so a partial installation fails:
  1. Every .agents/skills/<name>/ with a SKILL.md has a .claude/skills/<name>
  2. Every .claude/skills/ entry is a symlink to its own canonical directory
  3. Every entry resolves (no broken link) and carries a SKILL.md
  4. No entry exists that has no canonical skill

Exit codes:
  0 - Complete mapping
  1 - Findings (missing/unexpected/misdirected/broken/non-symlink)
  2 - Could not run: no canonical skills, or an unknown option
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $arg"
            echo "Use --help for usage information"
            exit 2
            ;;
    esac
done

# Colors (portable across Linux/macOS)
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m'

echo -e "${CYAN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo -e "${CYAN}  Skills Mapping Validation${NC}"
echo -e "${CYAN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo ""

if [[ ! -d "${SOURCE_DIR}" ]]; then
    echo -e "${RED}✗ Canonical skills directory not found: ${SOURCE_DIR}${NC}"
    exit 2
fi

# Resolve the directory a path really lands in, so an absolute link, a relative
# link and a link through `..` compare by destination instead of by text.
# `pwd -P` is portable (realpath is absent from older macOS images) and prints
# nothing when the path cannot be entered, which is the broken-link signal.
physical_dir() {
    ( cd -P -- "$1" 2>/dev/null && pwd -P )
}

# Iterate names one per line: an unquoted `for x in $(find ...)` splits a path
# on its spaces, which reported checkout "/tmp/checkout with space" as three
# entries named "checkout", "with" and "space" (measured 2026-12-17).
expected_names="$(
    find "${SOURCE_DIR}" -mindepth 1 -maxdepth 1 -type d -print0 |
        while IFS= read -r -d '' skill_dir; do
            if [[ -f "${skill_dir}/SKILL.md" ]]; then
                printf '%s\n' "$(basename "${skill_dir}")"
            fi
        done |
        LC_ALL=C sort
)"

if [[ -z "${expected_names}" ]]; then
    echo -e "${RED}✗ No canonical skill carries a SKILL.md under ${SOURCE_DIR}${NC}"
    echo ""
    echo "Nothing can be validated: an empty expectation set would pass every adapter."
    exit 2
fi

installed_names=""
if [[ -d "${TARGET_DIR}" ]]; then
    installed_names="$(
        find "${TARGET_DIR}" -mindepth 1 -maxdepth 1 -print0 |
            while IFS= read -r -d '' entry_path; do
                printf '%s\n' "$(basename "${entry_path}")"
            done |
            LC_ALL=C sort
    )"
fi

TOTAL=0
VALID=0
MISSING=0
UNEXPECTED=0
NOT_SYMLINK=0
BROKEN=0
MISDIRECTED=0
MISSING_SKILL_MD=0

echo -e "${CYAN}→ Checking the installed mapping...${NC}"
echo ""

while IFS= read -r name; do
    [[ -n "${name}" ]] || continue
    ((TOTAL++)) || true
    entry_path="${TARGET_DIR}/${name}"
    canonical_dir="${SOURCE_DIR}/${name}"

    if [[ ! -e "${entry_path}" && ! -L "${entry_path}" ]]; then
        echo -e "${RED}✗${NC} ${name}: missing from .claude/skills"
        echo "       Expected: ${canonical_dir}"
        ((MISSING++)) || true
        continue
    fi

    if [[ ! -L "${entry_path}" ]]; then
        echo -e "${RED}✗${NC} ${name}: not a symlink"
        if [[ -d "${entry_path}" ]]; then
            echo "       Type: directory (a copy cannot track the canonical skill)"
        elif [[ -f "${entry_path}" ]]; then
            echo "       Type: file"
        else
            echo "       Type: unknown"
        fi
        ((NOT_SYMLINK++)) || true
        continue
    fi

    link_target="$(readlink "${entry_path}" || true)"

    if [[ -z "${link_target}" ]]; then
        echo -e "${RED}✗${NC} ${name}: cannot read symlink target"
        ((BROKEN++)) || true
        continue
    fi

    if [[ ! -d "${entry_path}" ]]; then
        echo -e "${RED}✗${NC} ${name}: broken symlink (target not found)"
        echo "       Target: ${link_target}"
        ((BROKEN++)) || true
        continue
    fi

    resolved_target="$(physical_dir "${entry_path}")"
    expected_target="$(physical_dir "${canonical_dir}")"

    if [[ -z "${resolved_target}" || "${resolved_target}" != "${expected_target}" ]]; then
        echo -e "${RED}✗${NC} ${name}: misdirected"
        echo "       Target:   ${resolved_target:-${link_target}}"
        echo "       Expected: ${expected_target}"
        ((MISDIRECTED++)) || true
        continue
    fi

    if [[ ! -f "${entry_path}/SKILL.md" ]]; then
        echo -e "${RED}✗${NC} ${name}: missing SKILL.md in target"
        ((MISSING_SKILL_MD++)) || true
        continue
    fi

    echo -e "${GREEN}✓${NC} ${name}: symlink valid"
    if $VERBOSE; then
        echo "       Target: ${link_target}"
        echo "       Resolves to: ${resolved_target}"
        echo "       SKILL.md: present"
    fi
    ((VALID++)) || true
done <<< "${expected_names}"

# The other direction: an adapter entry with no canonical skill is a renamed or
# retired skill still being advertised, which the installed-only pass missed.
while IFS= read -r name; do
    [[ -n "${name}" ]] || continue
    if grep -Fqx -- "${name}" <<< "${expected_names}"; then
        continue
    fi
    echo -e "${RED}✗${NC} ${name}: unexpected (no .agents/skills/${name}/SKILL.md)"
    if $VERBOSE; then
        echo "       Entry: ${TARGET_DIR}/${name}"
    fi
    ((UNEXPECTED++)) || true
done <<< "${installed_names}"

# Summary
echo ""
echo -e "${CYAN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo -e "${CYAN}  Summary${NC}"
echo -e "${CYAN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo ""
echo "Expected skills:      ${TOTAL}"
echo "Valid symlinks:       ${VALID}"
echo "Missing:              ${MISSING}"
echo "Unexpected:           ${UNEXPECTED}"
echo "Not symlinks:         ${NOT_SYMLINK}"
echo "Broken symlinks:      ${BROKEN}"
echo "Misdirected symlinks: ${MISDIRECTED}"
echo "Missing SKILL.md:     ${MISSING_SKILL_MD}"
echo ""

ISSUES=$((MISSING + UNEXPECTED + NOT_SYMLINK + BROKEN + MISDIRECTED + MISSING_SKILL_MD))

if [[ "${ISSUES}" -gt 0 ]]; then
    echo -e "${RED}✗ Found ${ISSUES} mapping defect(s)${NC}"
    if [[ "${MISSING}" -gt 0 || "${MISDIRECTED}" -gt 0 ]]; then
        echo ""
        echo -e "${YELLOW}Note:${NC} 'outside .agents/skills/' is not a pass — a link must"
        echo "resolve to its OWN canonical directory (.agents/skills/<same name>)."
    fi
    echo ""
    echo "To fix:"
    echo "  1. Run scripts/setup-skills.sh --force to recreate symlinks"
    echo "  2. Ensure each .agents/skills/<name>/ has a SKILL.md file"
    exit 1
fi

echo -e "${GREEN}✓ Complete mapping: ${VALID} skill(s) point at their canonical directories${NC}"
exit 0
