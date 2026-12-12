#!/usr/bin/env bash
# =============================================================================
# test-validate-llm-context.sh — fixture for tests/validate_llm_context.py
# =============================================================================
# Exercise live discovery and failure paths in a disposable checkout.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
VALIDATOR="${REPO_ROOT}/tests/validate_llm_context.py"

if [[ ! -f "${VALIDATOR}" ]]; then
  echo "Error: ${VALIDATOR} not found" >&2
  exit 1
fi

if ! python3 -c 'import yaml' 2>/dev/null; then
  echo "SKIPPED — NOT A PASS: python3 has no PyYAML (apt: python3-yaml); the fixture cannot run"
  exit 0
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT
TREE="${TMP_DIR}/src/tests/tree"

PASSED=0
FAILED=0
TESTS=0

write_tree() {
  rm -rf "${TREE}"
  mkdir -p "${TREE}/docs/architecture" \
           "${TREE}/.agents/skills/alpha" \
           "${TREE}/.agents/skills/beta" \
           "${TREE}/.agents/skills/gamma" \
           "${TREE}/plans/adr" \
           "${TREE}/src"

  : > "${TREE}/src/x.rs"
  for i in $(seq 0 20); do
    printf '#[test]\nfn fixture_test_%02d() {}\n\n' "${i}" >> "${TREE}/src/x.rs"
  done
  : > "${TREE}/src/y.rs"
  for i in $(seq 21 41); do
    printf '#[test]\nfn fixture_test_%02d() {}\n\n' "${i}" >> "${TREE}/src/y.rs"
  done
  : > "${TREE}/plans/adr/0001-a.md"
  : > "${TREE}/plans/adr/0002-b.md"
  # The registry *file* is what key_files.adrs points at; the directory above is
  # only the ADR storage the count derives from (#1076).
  printf '| 0001 | one |\n| 0002 | two |\n' > "${TREE}/plans/ADR_REGISTRY.md"
  for skill in alpha beta gamma; do
    : > "${TREE}/.agents/skills/${skill}/SKILL.md"
  done

  cat > "${TREE}/plans/GOAP_STATE.md" <<'EOF'
world_state:
  active_wave: 7
EOF

  cat > "${TREE}/.agents/skills/CATALOG.md" <<'EOF'
# Skill Catalog

## Core (2)

| Skill | Trigger |
| --- | --- |
| `alpha` | a |
| `beta` | b |

## Swarm (1)

| Skill | Trigger |
| --- | --- |
| `gamma` | g |

## Consolidation Candidates

Sections without a count are not categories.
EOF

  cat > "${TREE}/docs/architecture/context.yaml" <<'EOF'
metadata:
  project_name: fixture
  last_updated: 2026-10-12

mission:
  statement: fixture tree

constraints:
  hard:
    - name: max_loc_per_file
      value: 500
    - name: database_libsql
      value: "libsql"
      forbidden: "turso-client"
    - name: wasm_threading
      gate: "#[cfg(not(target_arch = \"wasm32\"))]"

architecture:
  modules:
    - name: core
      file: src/x.rs
      purpose: fixture module

data_flow:
  flows:
    - name: concept_injection
      steps:
        - input: "id"
        - framework: "inject()"
        - output: "ok"

key_files:
  planning:
    - path: plans/GOAP_STATE.md
      purpose: state
  adrs:
    - path: plans/ADR_REGISTRY.md
      purpose: ADR registry index

skills:
  catalog: .agents/skills/CATALOG.md

validation:
  gates:
    - name: check
      command: cargo check
    - name: test
      command: cargo test --all-features
    - name: format
      command: cargo fmt --check
    - name: clippy
      command: cargo clippy --all-targets --all-features -- -D warnings
    - name: loc
      command: scripts/validate.sh (includes LOC check)
  script: scripts/validate.sh
  performance_targets:
    - name: reservoir_step_50k
      target: "< 100μs"
      latest_measured: "76.627μs"
      status: passing

workflow:
  learning_loop:
    - step: 1
      action: one
    - step: 2
      action: two
    - step: 3
      action: three
    - step: 4
      action: four
    - step: 5
      action: five

guardrails:
  - Never create unused code
EOF
}

check_case() {
  local description="$1"
  local want_rc="$2"
  local output rc
  set +e
  output="$(python3 "${VALIDATOR}" --repo-root "${TREE}" 2>&1)"
  rc=$?
  set -e
  TESTS=$((TESTS + 1))
  if [[ "${rc}" -eq "${want_rc}" ]]; then
    PASSED=$((PASSED + 1))
    echo "✅ Success (${description})"
  else
    FAILED=$((FAILED + 1))
    echo "❌ Failure (${description}): expected rc ${want_rc}, got ${rc}"
    echo "${output}" | grep -E 'FAIL|ERROR' | head -4 || true
  fi
}

echo "🧪 Running LLM context drift gate fixture..."

# 1. A consistent tree passes.
write_tree
check_case "consistent tree passes" 0

# Add compliant files without editing the static template. Include a nested
# tests directory and build output to catch duplicate and out-of-scope counts.
mkdir -p "${TREE}/crates/a/src/tests" "${TREE}/crates/a/target/src" "${TREE}/tests"
printf '#[tokio::test]\nasync fn added() {}\n' > "${TREE}/crates/a/src/tests/z.rs"
printf '#[test]\nfn added() {}\n' > "${TREE}/tests/z.rs"
: > "${TREE}/plans/adr/0002-second.md"
mkdir -p "${TREE}/docs/adr"
: > "${TREE}/docs/adr/0003-extra.md"
sed -i 's/active_wave: 7/active_wave: 8/' "${TREE}/plans/GOAP_STATE.md"
seq 500 > "${TREE}/src/boundary.rs"
seq 501 > "${TREE}/crates/a/target/src/ignored.rs"
check_case "source, test, ADR and wave changes need no counter edits" 0
generate() {
  python3 "${SCRIPT_DIR}/generate_llm_context.py" --repo-root "${TREE}" --format yaml
}
generate > "${TMP_DIR}/context"
generate > "${TMP_DIR}/repeat"
cmp "${TMP_DIR}/context" "${TMP_DIR}/repeat"
python3 - "${TMP_DIR}/context" <<'PYTEST'
import sys
import yaml
with open(sys.argv[1]) as f:
    data = yaml.safe_load(f)
status = data["current_status"]
assert status["total_tests"] == 44 and "tests_passing" not in status
assert status["integration_test_files"] == 1
assert status["modules_under_loc_limit"] == "4/4"
assert status["active_wave"] == 8 and status["swarm_groups"] == 1
assert status["adr_registry_rows"] == 2 and status["adr_unique_ids"] == 3
assert data["key_files"]["adrs"][0]["count"] == 3
assert data["skills"]["total_count"] == 3
PYTEST
printf '501' >> "${TREE}/src/boundary.rs"
check_case "unterminated line 501 fails" 1
seq 501 > "${TREE}/crates/a/src/tests/z.rs"
rm "${TREE}/src/boundary.rs"
check_case "oversized crate source fails" 1
write_tree
mkdir -p "${TREE}/.agents/skills/delta"
: > "${TREE}/.agents/skills/delta/SKILL.md"
check_case "extra skill on disk fails" 1
write_tree
sed -i 's/## Core (2)/## Core (1)/' "${TREE}/.agents/skills/CATALOG.md"
check_case "bad catalog fails" 1
write_tree
sed -i 's/value: 500/value: 0/' "${TREE}/docs/architecture/context.yaml"
check_case "invalid LOC policy fails" 1
write_tree
rm -rf "${TREE}/plans/adr"
check_case "missing ADR directory fails" 1
write_tree
sed -i '/active_wave/d' "${TREE}/plans/GOAP_STATE.md"
check_case "missing active wave fails" 1
write_tree
echo '  tests_count: 42' >> "${TREE}/plans/GOAP_STATE.md"
check_case "stored GOAP inventory fails" 1
write_tree
echo 'current_status: {tests_passing: 42}' >> "${TREE}/docs/architecture/context.yaml"
check_case "stored status fails" 1

# 8. A dead key-file path (the plans/SWARM_COORDINATION.md shape).
write_tree
sed -i 's|^    - path: plans/GOAP_STATE.md$|    - path: plans/MISSING.md|' "${TREE}/docs/architecture/context.yaml"
check_case "dead key-file path fails" 1

# 8b. A directory-shaped key-file path (the plans/adr/ shape, #1076): it exists,
# so an existence check passes and the "every entry is a readable file" invariant
# rots silently. The validator must reject the directory itself.
write_tree
sed -i 's|^    - path: plans/ADR_REGISTRY.md$|    - path: plans/adr|' "${TREE}/docs/architecture/context.yaml"
check_case "directory key-file path fails" 1

# 9. A dead module path (the src/reservoir.rs shape).
write_tree
sed -i 's|^      file: src/x.rs$|      file: src/nope.rs|' "${TREE}/docs/architecture/context.yaml"
check_case "dead module path fails" 1

# 11. Missing context.yaml is an explicit error (rc 2), not a silent pass.
write_tree
rm -f "${TREE}/docs/architecture/context.yaml"
check_case "missing context.yaml fails closed" 2

echo "────────────────────────────────────────────────────────"
echo "Tests run: ${TESTS}, failed: ${FAILED}"
if [[ "${FAILED}" -ne 0 ]]; then
  exit 1
fi
echo "All tests passed!"
