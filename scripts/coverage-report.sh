#!/usr/bin/env bash
# scripts/coverage-report.sh
#
# Behavior-based test evidence (ADR-0095): raw test-attribute counts are
# inventory only, so this reports *unique compiled behavior* plus line/branch
# coverage where the toolchain can produce it.
#
# Usage:
#   scripts/coverage-report.sh inventory   # source scan (default)
#   scripts/coverage-report.sh llvm-cov    # slow, instrumented workspace build
#
# `inventory` never runs tests. `llvm-cov` needs `llvm-tools-preview` for the
# active toolchain (`rustup component add llvm-tools-preview`).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

MODE="${1:-inventory}"

inventory() {
  # scripts/test-coverage-report-inventory.sh exercises this entry point.
  python3 "${SCRIPT_DIR}/lib/rust_inventory.py"
}

# Branch coverage (`-Z coverage-options=branch`) is nightly-only; line coverage
# works on any toolchain. Override with COVERAGE_TOOLCHAIN=stable (line only).
COVERAGE_TOOLCHAIN="${COVERAGE_TOOLCHAIN:-nightly}"
BRANCH_FLAG=(--branch)

if [[ "${COVERAGE_TOOLCHAIN}" != "nightly" && "${COVERAGE_TOOLCHAIN}" != *-nightly ]]; then
  BRANCH_FLAG=()
  echo "note: branch coverage needs a nightly toolchain; reporting line coverage only" >&2
fi

llvm_cov() {
  if ! command -v cargo-llvm-cov >/dev/null 2>&1; then
    echo "cargo-llvm-cov is not installed: cargo install cargo-llvm-cov" >&2
    exit 1
  fi
  if ! cargo "+${COVERAGE_TOOLCHAIN}" llvm-cov --version >/dev/null 2>&1; then
    echo "cargo-llvm-cov cannot run on toolchain '${COVERAGE_TOOLCHAIN}'." >&2
    echo "Install it or pick another: rustup component add llvm-tools-preview --toolchain <name>" >&2
    exit 1
  fi

  local target_flags=(--lib)
  if [[ "${INCLUDE_TESTS:-0}" == "1" ]]; then
    target_flags=(--lib --tests)
  fi

  mkdir -p target/coverage
  echo "==> line + branch coverage (toolchain: ${COVERAGE_TOOLCHAIN}; targets: ${target_flags[*]})"
  CARGO_BUILD_JOBS=2 cargo "+${COVERAGE_TOOLCHAIN}" llvm-cov \
    --workspace \
    --exclude csm-duckdb \
    "${target_flags[@]}" \
    "${BRANCH_FLAG[@]}" \
    --summary-only

  echo
  echo "==> per-file JSON artifact"
  CARGO_BUILD_JOBS=2 cargo "+${COVERAGE_TOOLCHAIN}" llvm-cov \
    --workspace \
    --exclude csm-duckdb \
    "${target_flags[@]}" \
    "${BRANCH_FLAG[@]}" \
    --json \
    --output-path target/coverage/coverage.json \
    --summary-only >/dev/null
  echo "wrote target/coverage/coverage.json"
}

case "${MODE}" in
  inventory) inventory ;;
  llvm-cov) llvm_cov ;;
  llvm-cov-all)
    # Adds the integration targets (tests/*.rs, 71 binaries) to the measurement:
    # slower and heavier, but it is the only way unit-only numbers do not
    # understate behavior coverage.
    INCLUDE_TESTS=1 llvm_cov
    ;;
  *)
    echo "unknown mode: ${MODE} (expected inventory | llvm-cov | llvm-cov-all)" >&2
    exit 2
    ;;
esac
