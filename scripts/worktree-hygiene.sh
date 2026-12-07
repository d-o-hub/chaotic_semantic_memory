#!/usr/bin/env bash
# scripts/worktree-hygiene.sh — issue #1121.
#
# Operator wrapper around the hub's own `do-harness cleanup` CLI. AGENTS.md rule
# 12 used to prescribe a manual bash dance (save residue to a patch, `git
# worktree remove --force`, prune, verify); the CLI replaces it with evidence:
# a merged PR whose headRefOid equals the worktree HEAD is the squash-merge
# proof `git branch --merged` can never see, `--orphans` reclaims checkouts the
# registry no longer lists (identity-guarded: same common git dir or a declared
# origin URL), and `--rescue` writes provenance plus a git bundle for an
# unpushed head BEFORE anything is deleted.
#
# Dry run by default, and a dry run writes nothing anywhere — not even the
# rescue directory. `--apply` is the only switch that deletes anything, and it
# is passed through verbatim to the CLI — this wrapper adds no capability the
# CLI does not already gate.
#
# Usage: scripts/worktree-hygiene.sh [--apply] [--scan-root DIR] [--rescue DIR] [--extra ARGS...]
#   --apply                  act on the reported verdicts (default: dry run)
#   --scan-root DIR          extra orphan-scan root (repeatable); default adds
#                            the hub worktrees dir when it exists
#   --rescue DIR             rescue-pack directory (default: ../worktree-rescue-<date>)
#   --extra ARGS...          remaining arguments are forwarded to the CLI
# Exit:  0 clean (or applied)
#        1 the CLI reported candidates that need attention (dry run) or failed
#        2 a precondition the wrapper cannot work around (CLI missing, no repo)
# Fixture: scripts/test-worktree-hygiene.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

if ! git -C "${REPO_ROOT}" rev-parse --git-dir >/dev/null 2>&1; then
    echo "error: ${REPO_ROOT} is not a git repository" >&2
    exit 2
fi

APPLY=0
SCAN_ROOTS=()
RESCUE="$(cd "${REPO_ROOT}/.." && pwd)/worktree-rescue-$(date +%F)"
EXTRA=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --apply)
            APPLY=1
            shift
            ;;
        --scan-root)
            [[ $# -ge 2 ]] || { echo "error: --scan-root needs a directory" >&2; exit 2; }
            SCAN_ROOTS+=("$2")
            shift 2
            ;;
        --rescue)
            [[ $# -ge 2 ]] || { echo "error: --rescue needs a directory" >&2; exit 2; }
            RESCUE="$2"
            shift 2
            ;;
        --extra)
            shift
            EXTRA=("$@")
            break
            ;;
        *)
            echo "error: unknown argument: $1 (use --extra to forward CLI flags)" >&2
            exit 2
            ;;
    esac
done

# The CLI is the hub's tool, installed beside the harness. A missing binary is
# a precondition failure (2), never a silent "nothing to clean" (0) — a hygiene
# run that proves nothing is worse than one that fails loudly.
if ! command -v do-harness >/dev/null 2>&1; then
    echo "error: do-harness CLI not found on PATH (expected the hub install, e.g. ~/.local/bin/do-harness)" >&2
    exit 2
fi
if [[ ! -f "${REPO_ROOT}/plans/invariants.json" ]]; then
    echo "error: ${REPO_ROOT} is not a harness root (plans/invariants.json missing); the CLI refuses it" >&2
    exit 2
fi

# The hub worktrees directory is the documented dumping ground for dispatched
# checkouts (AGENTS.md rule 12), so it is scanned by default when present, and
# so is this repo's own `.qoder/worktrees` (the dispatch location the rule
# names); a per-call --scan-root adds more.
HUB_WORKTREES="$(cd "${REPO_ROOT}/.." && pwd)/worktrees"
if [[ -d "${HUB_WORKTREES}" ]]; then
    SCAN_ROOTS+=("${HUB_WORKTREES}")
fi
QODER_WORKTREES="${REPO_ROOT}/.qoder/worktrees"
if [[ -d "${QODER_WORKTREES}" ]]; then
    SCAN_ROOTS+=("${QODER_WORKTREES}")
fi

# The CLI takes one pass per invocation ("choose one pass: --worktrees or
# --orphans"), and each pass has its own option surface: `--rescue` and
# `--scan-root` belong to the orphans pass (measured: the worktrees pass
# refuses "--rescue needs --orphans"). The wrapper runs both and fails on the
# first failure — a half-run hygiene verdict is not a verdict.
WT_ARGS=(cleanup --worktrees --format text)
ORPHAN_ARGS=(cleanup --orphans --rescue "${RESCUE}" --format text)
for root in "${SCAN_ROOTS[@]}"; do
    ORPHAN_ARGS+=(--scan-root "${root}")
done
if [[ "${APPLY}" -eq 1 ]]; then
    # Only an acting run needs the rescue directory. A dry run reports verdicts
    # and must leave the filesystem alone, and the CLI does not need the
    # directory to exist — measured 2026-12-07: `cleanup --orphans --rescue
    # <absent dir>` exits 0 and creates nothing.
    mkdir -p "${RESCUE}"
    WT_ARGS+=(--apply)
    ORPHAN_ARGS+=(--apply)
fi
if [[ ${#EXTRA[@]} -gt 0 ]]; then
    WT_ARGS+=("${EXTRA[@]}")
    ORPHAN_ARGS+=("${EXTRA[@]}")
fi

printf 'dry run by default; pass --apply to reclaim (rescue pack: %s)\n' "${RESCUE}" >&2
RC=0
do-harness "${WT_ARGS[@]}" || RC=$?
do-harness "${ORPHAN_ARGS[@]}" || RC=$?
exit "${RC}"
