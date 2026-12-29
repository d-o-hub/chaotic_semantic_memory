#!/usr/bin/env bash
# check-wasm-target.sh - the one place this repository compiles for wasm32
# =============================================================================
# Usage: scripts/check-wasm-target.sh [--require-target]
#
#   --require-target  A missing wasm32 target is a failure instead of a skip.
#                     For callers that installed the target on purpose (the
#                     pre-release gate's `wasm-smoke-build` job), so a missing
#                     toolchain cannot report success.
#
# Why one owner (issue #1203): the same check was written four times and three
# copies drifted away from the invocation `ci.yml`'s wasm job proves. Measured
# 2026-12-29 on main = 6737a95 (gate run 52397489228, job `wasm-smoke-build`):
#
#   cargo check --target wasm32-unknown-unknown -p chaotic_semantic_memory \
#       --features wasm
#     -> exit 101, error[E0433]: could not find `cli` in
#        `chaotic_semantic_memory` (bin "csm"): the root package's default
#        features keep `cli`, so the native-only `csm` bin is built for wasm32
#        while `pub mod cli;` is `cfg(all(not(target_arch = "wasm32"), ...))`.
#
#   cargo check --target wasm32-unknown-unknown --features wasm
#     -> exit 101, error: Only features sync,macros,io-util,rt,time are
#        supported on wasm (tokio): with no `-p`, default-members select every
#        member (issue #905).
#
#   cargo check --target wasm32-unknown-unknown -p csm-wasm
#     -> exit 0, and it is what `ci.yml`'s wasm job runs.
#
# `-p csm-wasm` is the crate release publishes; it type-checks the root crate
# for wasm32 through its `cfg(target_arch = "wasm32")` dependency, with
# `default-features = false, features = ["wasm"]`.
#
# Exit codes:
#   0 - the wasm32 build type-checks
#   1 - cargo failed, or the target is absent and --require-target was passed
#   2 - usage error
#   3 - the target is absent and not required: a *skip*, so callers can report it
#       as a skip instead of a pass (a gate that prints "passed" for work it never
#       did is the defect class this repository keeps paying for)
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WASM_TARGET="wasm32-unknown-unknown"

REQUIRE_TARGET=false

for argument in "$@"; do
    case "${argument}" in
        --require-target)
            REQUIRE_TARGET=true
            ;;
        -h|--help)
            sed -n '2,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "check-wasm-target.sh: unknown argument: ${argument}" >&2
            exit 2
            ;;
    esac
done

if ! rustup target list --installed | grep -qx "${WASM_TARGET}"; then
    if [[ "${REQUIRE_TARGET}" == "true" ]]; then
        echo "❌ ${WASM_TARGET} is not installed, and this caller requires it" >&2
        exit 1
    fi
    echo "skip: ${WASM_TARGET} target not installed"
    exit 3
fi

cd "${PROJECT_ROOT}"

# The package is the check: `-p csm-wasm` type-checks the root crate for wasm32
# through its wasm32-only dependency, and never selects the native-only `csm`
# bin. Keep this argv equal to the one in `.github/workflows/ci.yml`'s wasm job.
echo "==> cargo check --target ${WASM_TARGET} -p csm-wasm"
cargo check --target "${WASM_TARGET}" -p csm-wasm
