#!/usr/bin/env bash
# Fixture for `scripts/release-derive.sh prepare` (issue #1133).
#
# `prepare` drives three writers and the order matters:
#   sync-version.sh  bumps the manifests (Cargo.toml, npm, README, book)
#   sync-docs.sh     owns SECURITY.md's supported-version table
#   verify-version-sync.sh  is the proof
#
# Measured 2026-12-08: `prepare` skipped the middle one, so a minor bump produced
# a proposal that failed this repository's own pre-commit hook
# (`SECURITY.md: needs 0.5.x added to supported versions`) and had to be patched
# by hand on an automation-owned branch. The v0.5.0 tag then landed on a commit
# whose 0.5.0 row was added by that manual commit.
#
# The writers are stubbed and only record that they ran: this fixture asserts the
# WIRING (each one is invoked, in order, against the repository root), which is
# what regressed. Their contents are covered by their own gates.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "${WORK}"' EXIT

RUNS=0
FAILED=0
ok() { RUNS=$((RUNS + 1)); echo "  ok: $1"; }
no() { RUNS=$((RUNS + 1)); FAILED=$((FAILED + 1)); echo "  FAIL: $1"; }

CALLS="${WORK}/calls"
export CALLS
: > "${CALLS}"
mkdir -p "${WORK}/scripts"
cp "${REPO_ROOT}/scripts/release-derive.sh" "${WORK}/scripts/"

cat > "${WORK}/scripts/sync-version.sh" <<'STUB'
#!/usr/bin/env bash
printf 'sync-version %s\n' "$1" >> "${CALLS}"
# The real writer bumps the manifests; the sync-docs stub reads Cargo.toml, so
# the marker has to move or the two stubs would disagree about the version.
sed -i "s/^version = \".*\"/version = \"$1\"/" Cargo.toml
STUB
cat > "${WORK}/scripts/sync-docs.sh" <<'STUB'
#!/usr/bin/env bash
printf 'sync-docs\n' >> "${CALLS}"
# The real script reads Cargo.toml and adds the row; the marker is enough here.
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
major_minor="${version%.*}"
grep -q "^| ${major_minor}.x" SECURITY.md || \
    printf '| %s.x   | :white_check_mark: |\n' "${major_minor}" >> SECURITY.md
STUB
cat > "${WORK}/scripts/verify-version-sync.sh" <<'STUB'
#!/usr/bin/env bash
printf 'verify-version-sync\n' >> "${CALLS}"
STUB
chmod +x "${WORK}"/scripts/*.sh

# A manifests-only root: `prepare` needs a git repo (for the tag basis) and the
# two files the writers touch.
printf 'version = "0.5.0"\n' > "${WORK}/Cargo.toml"
printf '# Changelog\n\n## [Unreleased]\n\n## [0.5.0] - 2026-12-08\n\n- seeded\n' > "${WORK}/CHANGELOG.md"
printf '| Version | Supported |\n|---|---|\n| 0.5.x   | :white_check_mark: |\n' > "${WORK}/SECURITY.md"
git -C "${WORK}" init -q
git -C "${WORK}" -c user.email=fixture@example.invalid -c user.name=fixture \
    commit -q --allow-empty -m "chore: fixture seed"

status=0
bash "${WORK}/scripts/release-derive.sh" prepare 0.6.0 >"${WORK}/out.log" 2>&1 || status=$?

if [[ "${status}" -eq 0 ]]; then
    ok "prepare exits 0 on a stubbed root"
else
    no "prepare exited ${status}"
    cat "${WORK}/out.log"
fi

if [[ "$(tr '\n' ' ' < "${CALLS}")" == "sync-version 0.6.0 sync-docs verify-version-sync " ]]; then
    ok "prepare drives sync-version, then sync-docs, then the sync gate"
else
    no "writer order is wrong: $(tr '\n' ' ' < "${CALLS}")"
fi

if grep -q '^| 0.6.x' "${WORK}/SECURITY.md"; then
    ok "SECURITY.md carries the new supported version without a manual step"
else
    no "SECURITY.md was left without 0.6.x: $(cat "${WORK}/SECURITY.md")"
fi

if [[ "$(grep -m1 -E '^## \[[0-9]' "${WORK}/CHANGELOG.md")" == "## [0.6.0] - $(date -u +%F)" ]]; then
    ok "the changelog section lands above the previous release"
else
    no "changelog order is wrong: $(grep -m1 -E '^## \[[0-9]' "${WORK}/CHANGELOG.md")"
fi

echo
echo "----"
echo "release-prepare fixture: ${RUNS} case(s), ${FAILED} failure(s)"
[[ "${FAILED}" -eq 0 ]]
