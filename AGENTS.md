# AGENTS.md - Chaotic Semantic Memory

## Mission

Build and maintain `chaotic_semantic_memory` as a production Rust crate for AI memory systems.

---

## Workflow (REQUIRED for Every Session)

### Phase 1: Context Load (WHAT)

1. **Read state files first**: `@plans/GOAP_STATE.md` (canonical state) and `@plans/ACTIONS.md` (active queue).
2. **Review uncommitted changes**: `git status --short && git diff HEAD`. Scope out or commit unrelated diffs first.
3. **LOC gate pre-check**: `find src crates -name '*.rs' -not -path '*/target/*' -exec wc -l {} + | sort -rn | head -20`
   (all source files must be ≤ 500 LOC).
4. **Parity & CI check**: `./scripts/check-adr-parity.sh` (ADR parity), `./scripts/goap-orchestrator.sh status` (CI
   truth: `ci-truth tip=<sha> state=green|red|pending|stale|unavailable`) and `scripts/pr-triage.sh` for conflicts.
   **CI truth is derived per head, never stored** — a green on an older head is *unverified*, and `unavailable` is
   never green, which is why `plans/GOAP_STATE.md` carries no `main_head`/`ci_all_checks_passed`. A red whose failed
   log shows runner `No space left on device` or magic-nix-cache `HTTP 418` is **infra**: re-run it, do not "fix" it.
   Mechanics and the measured history: the `github-ci-guardrails` skill.

5. **Roast before implement or merge (MANDATORY)**: every GitHub PR and issue is reviewed and roasted **before**
   implementing it or merging it — never take a PR/issue at face value. Run the `pr-roast-triage` skill: verify CI truth
   from annotations (not badges), detect duplicates, and apply the roast rubric (atomicity, title/body honesty,
   commitlint scope, preserved rationale comments, additive-only `deny.toml`, measured perf claims, workflow impact
   across skills/AGENTS.md/HARNESS.md/guardrails/workflows, no lockfile/`export.json` noise). A zero-delta or wrong diff
   is **closed as no-op** with a roast comment; a correct but unmeasured change is not a no-op and stays open with an
   evidence request. Record the verdict in `plans/PR_ROAST_<YYYY_MM_DD>.md`, update `progress/PROGRESS.md` +
   `progress/LEARNINGS.md`, and distill the reusable lesson into `.agents/skills/` (update/compact an existing skill
   rather than adding a near-duplicate). See `skill://pr-roast-triage`.
6. **Verify binary truth**: Confirm behavior against `./target/debug/csm`, never against a stale global install.

### Phase 2: Planning (WHY)

7. **Plan before implementing**: For tasks with 3+ steps, map affected files/crates into `plans/`. Use `triz-analysis`
   for trade-offs and `task-decomposition` for swarms.
8. **Pre-flight dependency graph**: Analyze crate dependencies before splitting work across multiple PRs.

### Phase 3: Implementation (HOW)

9. **Precision editing**: Read before editing. Preserve comments and docstrings. Child module extraction (e.g.
   `hyperdim_binary_serde.rs`) is required over comment stripping when approaching 500 LOC.
10. **Perf claims require evidence**: any PR with perf claims MUST attach Criterion numbers or flamegraphs in the **PR
    body** — that is what `scripts/check-perf-pr-evidence.py` reads, so set it before the push and dry-run it locally.
    The cited bench MUST exercise the changed code path, not a neighbouring branch; never retitle `perf(` ->
    `refactor(` to dodge the gate. Method and the measured blindness traps (#763, #909): the `benchmarking-perf` skill.

11. **Validation gates & Mutation Scope**: run `./scripts/validate.sh` (fmt, clippy `-D warnings`, test, deny, ADR
    parity); for CLI work also `cargo test --test cli_parity --features cli`. Logic modified in `src/**` or
    `crates/**` needs unit assertions in the lib target to be mutation-visible: `scripts/mutation_test.sh` scores
    `--lib` only, so `tests/**` and bin targets cannot cover a mutant. Bin-target and counter-loop traps:
    `@agents-docs/hard-constraints.md`.

12. **Update state files**:

    - Update `plans/GOAP_STATE.md`: `action_last_completed` (MUST appear exactly once, last key).
    - Update `plans/ACTIONS.md`: remove completed action, update status.
    - Append learnings to `progress/LEARNINGS.md` and progress to `progress/PROGRESS.md`.

### Phase 4: Compound Engineering

13. **Encode corrections**: Fix the immediate issue, then encode a rule in `AGENTS.md` or `agents-docs/` to prevent recurrence.
14. **Leave no warning, failing check or known defect behind** — a warning the gate prints is a defect the next session
    inherits: fix it, file it with a measured transcript, or record why it is out of scope **in the same session**. That
    covers red or flaky CI, `⚠`/`warn` lines in the repo's own scripts (`verify-version-sync.sh`'s npm-registry drift
    while a release is unpublished is the one allowed transient), pre-existing failures found while doing something
    else, and tool defects you had to work around. A workaround is a finding: encode it as a rule, an issue or a
    fixture before moving on, never as tribal memory.
15. **Dogfood the memory CLI every session** — record what the task cost and taught through `./target/debug/csm`
    (never a stale global install) and verify the write at database level: the defaults are the ones the skill
    documents, `probe` takes a concept id while text recall is `query`, and `query --semantic-only` is the vector test
    (it tests *wording*, not meaning — ADR-0109). Method and measured scores: `skill-memory-internal`, whose page
    `scripts/test-skill-memory-doc.sh` runs in `validate.sh`.

### Phase 5: Atomic Commit, PR & CI Gate

16. **Branch first**: `main` is protected; always create a branch (`git checkout -b <type>/<scope>-<desc>`).
17. **Commitlint validation**: Full range `npx commitlint --from origin/main --to HEAD --verbose`. Scopes are strictly
    defined in `commitlint.config.cjs`.
18. **Push and create PR**: Push branch, create PR with clear description. If resolving child issues, list `Fixes #<id>`
    for each issue.
19. **Roast verdict required before merge (MANDATORY)**: a PR may not merge until it has been reviewed and roasted per
    Phase 1 step 5 — CI green is necessary, not sufficient. Record the verdict (`plans/PR_ROAST_<date>.md`). On a
    no-impact PR: post the roast comment, close it, then update `progress/` and distill the lesson into
    `.agents/skills/`. Do not silently re-implement a closed PR's idea; a resubmission needs the evidence the roast
    demanded.
20. **CI truth & merge (one at a time, always current)**: **NEVER use `gh pr merge --auto`**. A PR merges from a head
    rebased on the latest `main`, with CI green on *that* head: `git fetch origin main` -> rebase -> push -> wait ->
    re-check `mergeable`/`mergeStateStatus` -> `gh pr merge <n> --squash --delete-branch`. A green on a stale head
    never ran the tree that would land, and every merge moves `main`, so repeat the cycle per PR. Gating is the
    **ruleset** (`gh api repos/<owner>/<repo>/rulesets/<id>`), not the check list: `code_scanning`/`code_quality` hold
    `BLOCKED` long after the contexts are green. See the `github-ci-guardrails` skill.

---

## Core Rules

1. **Always read before editing** — Never guess file contents.
2. **Stay under context limits** — Each instruction must earn its place. Keep AGENTS.md ≤ 200 LOC.
3. **Deterministic gates** — `./scripts/validate.sh` and `./scripts/harness-check.sh all` are mandatory. On a fresh
   checkout, run `scripts/install-hooks.sh` first; strict validation must not silently install hooks. Test hook
   execution in parent and linked worktrees, not only configuration text.
4. **Use `@imports` for modularity** — Reference docs via `@path/to/file` syntax.
5. **Plan before implementing** — Map dependencies before touching 3+ files.
6. **Encode errors immediately** — Every bug or workflow friction becomes a documented rule.
7. **Reference, don't duplicate** — Point to source files/ADRs, do not duplicate content.
8. **Never push directly to `main`** — Branch → commit → PR → verify green CI → squash-merge. Every PR MUST be merged
   from a head that is up to date with the latest `main` (rebase → re-run CI → merge, one PR at a time); **NEVER**
   `gh pr merge --auto`.
9. **Roast before implement or merge** — Every GitHub PR/issue gets reviewed and roasted before you act on it. Evaluate
   impact on both the codebase and the coding workflow (skills, AGENTS.md, HARNESS.md, guardrails, GitHub workflows).
   Close only zero-delta or wrong diffs as no-op; keep correct-but-unmeasured changes open with explicit evidence
   requests. Record the verdict, update `progress/`, and distill the lesson into `.agents/skills/`. CI green ≠ approved.
10. **Re-create, don't grind** — a PR whose diff has no demonstrated impact on the codebase, or whose merge conflicts
    cost more to resolve than to redo, is **closed and re-created** as a fresh branch off the current `main` (`git
    checkout -b <type>/<scope>-<desc> origin/main`, then the intended commits) — never rebased, hand-resolved, or
    force-pushed through a stale/bot-rewritten head: a bot resolution silently reverts merged work, and a stale head
    never tested the tree that would land. Rule 9 still owns the verdict: a zero-delta or duplicate PR is closed with no
    re-creation, while an idea worth landing is re-created rather than salvaged, and either way the roast comment states
    exactly what the re-created PR must carry.
11. **Keep the plan current through the orchestrator** — every session and every completed action updates
    `plans/GOAP_STATE.md` (flags, queue length, `action_last_completed`) + `plans/ACTIONS.md` (queue) and appends to
    `progress/PROGRESS.md` + `progress/LEARNINGS.md`, driven by the `goap-orchestrator` skill
    (`scripts/goap-orchestrator.sh status|scan|verify`); `plan` overwrites the tracked `plans/GOAP_ORCHESTRATOR.md`, so
    it is a generator — `git restore` it rather than staging the output.
12. **Clean up every dispatched worktree** — after a PR merges (and at the start of every session), reclaim stale
    checkouts with `scripts/worktree-hygiene.sh` (dry run by default; `--apply` acts): it drives the do-harness CLI's
    `cleanup --worktrees --orphans`, which reclaims only provably-landed or registry-orphaned checkouts (a merged PR
    whose `headRefOid` equals the worktree HEAD — the squash case `git branch --merged` cannot see), refuses
    dirty/symlinked/in-use trees, and writes a rescue pack (provenance + git bundle) before deleting. Never hand-roll
    the `git worktree remove --force` dance: nothing in it proves the residue was saved or the work landed. Keep the
    local branches. Stale worktrees are not free — each carries its own `target/` (one held 13G) and they eventually
    fill the disk mid-gate, which is how `validate.sh` died on a `.git/lint-cache` write with 149G apparently free.
    Method: `goap-orchestrator` skill, Agent Trust Boundary.

---

## Key Invariants & Standards

- **Hard Constraints**: Spectral radius in [0.9, 1.1], all files ≤ 500 LOC, test:source ratio ≥ 90%. Details: `@agents-docs/hard-constraints.md`.
- **Coding Standards & DeepSource Parity**: Direct struct construction in `Default::default()`; `.map_or()` /
  `.is_some_and()` over `.map().unwrap_or()`; `unwrap`/`expect`/`panic` forbidden in lib without justification. Details:
  `@agents-docs/coding-standards.md`.
- **Markdown & YAML gates**: `scripts/markdownlint-gate.sh` applies `.markdownlint.json` to the markdown this repo
  authors (records in `progress/`/`plans/` and the generated files are out of scope); the `yamllint` hook holds YAML to
  120 columns. Both are green on `main` — a red there is your diff, never a reason for `SKIP` (issue #1197).
- **Release Safety**: Never release with failing CI; synchronized `Cargo.lock`; verify crate ownership. Details: `@agents-docs/release-safety.md`.
- **GitHub API Fallback**: Default `gh issue view` and `gh pr edit` fail on deprecated `projectCards`. Query `--json`
  fields explicitly or use `gh api -X PATCH repos/.../pulls/<id>`.
- **Cross-Target Compilation**: `src/lib.rs` partitions modules by `#[cfg(target_arch = "wasm32")]`, so native
  clippy/doc/test never compiles the WASM half (and vice versa). Any change touching a cfg-gated module, or a caller of
  one, must pass `cargo check --target wasm32-unknown-unknown -p csm-wasm` — `validate.sh`'s last stage. Details:
  `@agents-docs/coding-standards.md`.
- **CI path selection**: `ci.yml`'s `detect-changes` job runs `csm-ci-select` from `crates/csm-ci-selection` — the
  policy globs, per-job reasons and fail-closed rules (unknown base, empty change set, unclassified path, unresolvable
  ref → every job) live in that crate, never as workflow regexes. A new gated job needs its key in the crate's `JOBS`
  table plus the workflow's `outputs:` block; `cargo test -p csm-ci-selection` asserts both, and asserts every declared
  output is consumed by some job. A path in a **separate workspace** (`fuzz/**`, whose manifest declares its own
  `[workspace]`) selects only that workspace's job — `SEPARATE_WORKSPACE_PATHS` is what keeps a two-line
  `fuzz/Cargo.lock` bump from buying the full matrix.
- Run `python3 scripts/generate_llm_context.py --format yaml` for current tree metrics. Keep generated counts out of
  tracked state. Use test execution and head-specific CI results for pass/fail evidence.

---

## Key Files

- **Core**: `src/singularity.rs`, `crates/csm-core-lib/src/reservoir.rs`, `src/framework.rs`, `src/persistence.rs`
- **Bridge**: `src/semantic_bridge.rs`, `src/bridge_retrieval.rs`
- **Retrieval**: `src/retrieval/bm25.rs`, `src/retrieval/hybrid.rs`, `src/singularity_retrieval.rs`
- **CLI & MCP**: `src/cli/commands/*.rs`, `src/mcp/tools.rs`
- **State & Plans**: `plans/GOAP_STATE.md`, `plans/ACTIONS.md`

---

## Skills (33 Total)

- **Core**: `rust-development`, `testing-validation`, `goap-planning`, `goap-orchestrator`, `adr-creation`,
  `github-ci-guardrails`, `git-workflow`, `release-management`, `dist-channel-selection`, `benchmarking-perf`,
  `debugging-reservoir`, `skill-memory-internal`, `memory-lifecycle-verification`, `turso-memory-verification`, `drawio`,
  `npm-trusted-publishers`
- **Swarm**: `swarm-testing-quality`, `swarm-performance`, `swarm-observability`, `swarm-advanced-features`, `analysis-swarm`
- **Workflow**: `learn`, `task-decomposition`, `shell-script-quality`, `jules-orchestration`, `pr-roast-triage`
- **Automation**: `self-fix-loop`, `iterative-refinement`, `skill-creator`, `skill-evaluator`, `codacy`
- **TRIZ**: `triz-analysis`, `triz-solver`

---

## External References

- `@CONTRIBUTING.md` — human-oriented entry (setup, release paths); agents and humans share the same gates
- `@agents-docs/hard-constraints.md` — LOC limits, spectral radius, invariants
- `@agents-docs/coding-standards.md` — DeepSource parity, clippy & lint policies
- `@agents-docs/release-safety.md` — Release checklist, channels, recovery
- `@agents-docs/accuracy-guardrails.md` — API verification
- `@agents-docs/quick-reference.md` — Commands and cheat sheet
- `@agents-docs/self-learning-patterns.md` — Compound engineering
- `@.agents/context/shared-conventions.md` — Shared cross-repository conventions (load only for cross-repo work)
