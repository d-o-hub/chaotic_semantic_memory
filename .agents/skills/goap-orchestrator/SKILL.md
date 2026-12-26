---
name: goap-orchestrator
description: GOAP-based orchestrator for managing GitHub issues, creating action plans, and executing workspace operations with branch/PR workflow.
---

# GOAP Orchestrator

Orchestrate complex multi-issue tasks using GOAP planning with GitHub integration and parallel swarm agents.

## Workflow

1. **Scan Issues**: Read all open GitHub issues via `gh issue list`
2. **Build Dependency Graph**: Analyze issue relationships and prerequisites
3. **Create GOAP Plan**: Generate ordered action list with preconditions/effects
4. **Execute Actions**: Implement changes in dependency order using swarm agents
5. **Branch & PR**: Create feature branches, atomic commits, PRs
6. **Verify CI**: Ensure all GitHub Actions pass before merging

## Commands

```bash
./scripts/goap-orchestrator.sh scan              # List all open issues
./scripts/goap-orchestrator.sh plan              # Generate GOAP action plan
./scripts/goap-orchestrator.sh status            # Show current wave + in-progress actions
./scripts/goap-orchestrator.sh wave <N>          # Display wave plan with parallel breakdown
./scripts/goap-orchestrator.sh execute [action]  # Execute next action in plan
./scripts/goap-orchestrator.sh verify            # Check CI + ADR parity + LOC gate
./scripts/goap-orchestrator.sh complete [action] # Mark action complete
```

## Wave-Based Execution

Work is organized into **waves** — groups of independent actions that can execute in parallel via swarm agents.

### Wave Lifecycle

```text
Wave N: [action-a, action-b, action-c]  ← parallel via swarm
  ├─ agent-1 → feat/action-a → PR #X
  ├─ agent-2 → feat/action-b → PR #Y
  └─ agent-3 → feat/action-c → PR #Z
  → Merge order: independent first, then dependency-aware
```

### Swarm Dispatch Pattern

For each wave, dispatch agents using the `actor` tool:

1. **Explore agents** (read-only): audit codebase, find patterns, identify affected files
2. **General agents** (read-write): implement changes **in their own worktree only** — they do not branch, push, merge,
   or report conclusions

```text
# Phase 1: Parallel exploration
explore-1 → audit action-a affected files
explore-2 → audit action-b affected files

# Phase 2: Parallel implementation
general-1 → implement action-a on feat/action-a
general-2 → implement action-b on feat/action-b

# Phase 3: Sequential merge
merge action-a PR → rebase action-b → merge action-b PR
```

### Agent Trust Boundary (measured, 2026-10-04)

Three dispatched agents reported state that did not exist: PR numbers with per-job CI
counts before any PR was opened, a SIGTERM-parity claim plus a CHANGELOG edit that was not
in the tree, and worktrees left holding a neutered production line (`if false` around the
`handler.shutdown()` hop) and a `#[test]`-removed test file. None of it was caught by
reading their reports; every catch came from re-deriving state. Rules:

1. **The orchestrator owns all git/CI mutation.** Agents edit files; agents never push,
   open PRs, merge, or arm auto-merge. An agent's "PR #N is green" is a claim to verify,
   not a fact to use.
2. **Re-derive, never transcribe**: `git log`/`git diff HEAD` for tree state, `gh pr view
   --json` and `gh run list --json workflowName,headSha,status,conclusion` for remote state.
3. **A backup is only as good as its timestamp.** `git diff HEAD` a restored file in full
   before trusting it — restoring over a sabotaged snapshot restores the sabotage.
4. **Stop the dispatch before taking over the worktree.** A live agent patches the tree
   under you: `TaskStop` the ids and confirm the process is gone before any
   `git checkout`/`git commit` in that directory.
5. **Design the test so a neuter cannot pass.** Assert the *effect* of the changed line
   (handle slot `Some` → signal → await → `None`), then demonstrate the red by disabling
   the line. This is what contained the damage above, and the same property
   cargo-mutants is supposed to give.
6. **Remove the worktree when its dispatch is done — all of them after a merge.** A
   worktree keeps its own `target/`: sixteen stale ones measured 13G (one alone), and
   they fill the disk mid-gate — `validate.sh` died writing `.git/lint-cache` with 149G
   apparently free. The manual order (save residue → `git worktree remove --force` →
   prune → verify) is retired: **`scripts/worktree-hygiene.sh`** (issue #1121) drives the
   do-harness CLI's `cleanup --worktrees --orphans`, which reclaims only provably-landed
   or registry-orphaned checkouts — the merge proof is a PR whose `headRefOid` equals the
   worktree HEAD (`git branch --merged` cannot see a squash merge), dirty/symlinked/in-use
   trees are refused, and `--rescue` writes provenance plus a git bundle *before* any
   delete. Dry run by default; `--apply` acts. **Keep the local branches** — a
   squash-merged branch's pre-squash commits exist nowhere else. Read the rescue pack
   before calling residue worthless: most of it here was already-landed work (the
   SIGTERM wiring that became #836, the queue gate that became #851). Timing is
   `AGENTS.md` rule 12.

### Merge Order Rules

1. Merge independent green PRs first
2. Never use `gh pr merge --auto` on stacked PRs (rebase cancellation loop)
3. Rebase remaining PRs after each merge
4. Foundation PRs (config, lints) before dependent PRs

### Current-state parsing and offline behavior

`plans/GOAP_STATE.md` and the active action blocks in `plans/ACTIONS.md` are the
source of truth. Use `./scripts/goap-orchestrator.sh status` for counts; do not
count `status:` strings in historical prose or parse values with a greedy
`sed` expression that can consume inline comments. The status command is
read-only and must remain useful when `gh` is absent: local state is still
reported, while PR/CI sections say they are unavailable rather than implying a
remote pass.

Do not add issue-less actions to `ACTIONS.md`. Once tracker access is restored,
create the GitHub issue first, add its `github_issue:` key, then queue the
dependency-ordered action. When an action completes, remove its active block,
update the single trailing `action_last_completed` key, and record evidence in
`plans/RECOMMENDATIONS_YYYY_MM_DD.md` or `progress/` rather than appending a
second historical ledger to the active queue.

When a merge auto-closes an issue referenced by an active `ACTIONS.md` entry, the next
main CI can fail `check-goap-queue-issues.sh` before downstream security checks run. If
the merge already landed, remove the stale action, update `queued_actions_count` and the
trailing `action_last_completed`, then open a narrow follow-up PR. A green PR head or a
green downstream `workflow_run` with its substantive jobs skipped is not a main security
verdict.

## State Management

| File | Purpose |
|------|---------|
| `plans/GOAP_STATE.md` | Canonical world state (YAML) |
| `plans/ACTIONS.md` | Action queue with preconditions/effects |
| `plans/GOAP_ORCHESTRATOR.md` | Per-session orchestrator state |
| `progress/LEARNINGS.md` | Cross-session learnings |
| `progress/PROGRESS.md` | Chronological progress notes |

After each action completes:

1. Mark action `status: complete` in `ACTIONS.md`
2. Update `action_last_completed` in `GOAP_STATE.md` (exactly once, as the last key)
3. Add learnings to `progress/LEARNINGS.md` if new patterns discovered

## PR Triage

Before merging, run `./scripts/pr-triage.sh` to check:

- Merge conflict status (fix CONFLICTING first)
- CI pass/fail/pending counts
- Recommended merge order

## References

- `references/dependency-graph.md` — Issue dependency analysis
- `references/action-templates.md` — Reusable action patterns
- `references/wave-execution.md` — Multi-agent wave execution template
