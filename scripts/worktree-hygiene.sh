#!/usr/bin/env bash
# scripts/worktree-hygiene.sh — issue #1121, hardened by #1141.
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
# rescue directory. Top-level `--apply` is the ONLY switch that deletes
# anything: #1141 measured that `--extra --apply` forwarded `--apply` to both
# CLI passes while the wrapper's own APPLY stayed 0, so a caller could mutate
# without ever authorizing the run, and `--base` reached the orphans pass that
# upstream does not accept it on. `--extra` is therefore a validated allowlist,
# not an arbitrary passthrough.
#
# Usage: scripts/worktree-hygiene.sh [--apply] [--base REF] [--scan-root DIR]
#                                    [--rescue DIR] [--extra ARGS...]
#   --apply                  act on the reported verdicts (default: dry run)
#   --base REF               ref the worktrees pass treats as "main"
#                            (default: the CLI's own origin/main)
#   --scan-root DIR          extra orphan-scan root (repeatable); default adds
#                            the hub worktrees dir when it exists
#   --rescue DIR             rescue-pack directory (default: ../worktree-rescue-<date>)
#   --extra ARGS...          validated CLI flags: --base REF,
#                            --unmerged-checkouts, -q/--quiet, --format FMT.
#                            Anything else is refused before either pass runs.
# Exit:  0 clean (or applied)
#        2 a precondition the wrapper cannot work around: the CLI is missing, the
#          checkout is not a harness root, a flag is unknown or unsupported, a
#          flag value is missing, or the first pass failed (its exit code is
#          preserved and the second pass never runs)
#        N the orphans pass failed with N (the worktrees pass already ran)
# Fixture: scripts/test-worktree-hygiene.sh
#
# Every CLI invocation runs from the validated repository root: the CLI derives
# its own `--root` by walking up from the caller's cwd, so invoking it in the
# caller's directory made a wrapper started elsewhere examine nothing.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 2
}

if ! git -C "${REPO_ROOT}" rev-parse --git-dir >/dev/null 2>&1; then
    die "${REPO_ROOT} is not a git repository"
fi

# Resolve a caller-relative path before the wrapper changes directory, so
# `--scan-root build/x` means the caller's `build/x`, not the repo's.
abspath() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *) printf '%s/%s\n' "$(pwd)" "$1" ;;
    esac
}

APPLY=0
BASE=""
FORMAT="text"
QUIET=0
UNMERGED=0
SCAN_ROOTS=()
RESCUE="$(cd "${REPO_ROOT}/.." && pwd)/worktree-rescue-$(date +%F)"

# `--extra` is parsed with the same router as the typed flags, so a supported
# flag lands in its own bucket instead of being copied into both passes.
route_extra() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --base)
                [[ $# -ge 2 ]] || die "--extra --base needs a ref"
                BASE="$2"
                shift 2
                ;;
            --unmerged-checkouts)
                UNMERGED=1
                shift
                ;;
            -q | --quiet)
                QUIET=1
                shift
                ;;
            --format)
                [[ $# -ge 2 ]] || die "--extra --format needs a value"
                FORMAT="$2"
                shift 2
                ;;
            --apply | --dry-run)
                die "$1 is not accepted through --extra; pass it to the wrapper itself"
                ;;
            *)
                die "unsupported --extra flag: $1 (accepted: --base REF, --unmerged-checkouts, -q/--quiet, --format FMT)"
                ;;
        esac
    done
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --apply)
            APPLY=1
            shift
            ;;
        --base)
            [[ $# -ge 2 ]] || die "--base needs a ref"
            BASE="$2"
            shift 2
            ;;
        --scan-root)
            [[ $# -ge 2 ]] || die "--scan-root needs a directory"
            SCAN_ROOTS+=("$(abspath "$2")")
            shift 2
            ;;
        --rescue)
            [[ $# -ge 2 ]] || die "--rescue needs a directory"
            RESCUE="$(abspath "$2")"
            shift 2
            ;;
        --extra)
            shift
            route_extra "$@"
            break
            ;;
        *)
            die "unknown argument: $1 (use --extra for validated CLI flags)"
            ;;
    esac
done

# The CLI is the hub's tool, installed beside the harness. A missing binary is
# a precondition failure (2), never a silent "nothing to clean" (0) — a hygiene
# run that proves nothing is worse than one that fails loudly.
if ! command -v do-harness >/dev/null 2>&1; then
    die "do-harness CLI not found on PATH (expected the hub install, e.g. ~/.local/bin/do-harness)"
fi
if [[ ! -f "${REPO_ROOT}/plans/invariants.json" ]]; then
    die "${REPO_ROOT} is not a harness root (plans/invariants.json missing); the CLI refuses it"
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
# refuses "--rescue needs --orphans"), `--base` to the worktrees pass. The
# wrapper runs both and stops on the first failure — a half-run hygiene verdict
# is not a verdict.
WT_ARGS=(cleanup --worktrees --format "${FORMAT}")
ORPHAN_ARGS=(cleanup --orphans --rescue "${RESCUE}" --format "${FORMAT}")
for root in "${SCAN_ROOTS[@]}"; do
    ORPHAN_ARGS+=(--scan-root "${root}")
done
if [[ -n "${BASE}" ]]; then
    WT_ARGS+=(--base "${BASE}")
fi
if [[ "${QUIET}" -eq 1 ]]; then
    WT_ARGS+=(-q)
    ORPHAN_ARGS+=(-q)
fi
if [[ "${UNMERGED}" -eq 1 ]]; then
    WT_ARGS+=(--unmerged-checkouts)
    ORPHAN_ARGS+=(--unmerged-checkouts)
fi
if [[ "${APPLY}" -eq 1 ]]; then
    # Only an acting run needs the rescue directory. A dry run reports verdicts
    # and must leave the filesystem alone, and the CLI does not need the
    # directory to exist — measured 2026-12-07: `cleanup --orphans --rescue
    # <absent dir>` exits 0 and creates nothing.
    mkdir -p "${RESCUE}"
    WT_ARGS+=(--apply)
    ORPHAN_ARGS+=(--apply)
    printf 'applying; rescue pack: %s\n' "${RESCUE}" >&2
else
    printf 'dry run (no --apply); pass --apply to reclaim (rescue pack would be: %s)\n' "${RESCUE}" >&2
fi

cd "${REPO_ROOT}"
RC=0
do-harness "${WT_ARGS[@]}" || RC=$?
if [[ "${RC}" -ne 0 ]]; then
    exit "${RC}"
fi
do-harness "${ORPHAN_ARGS[@]}" || RC=$?
exit "${RC}"
