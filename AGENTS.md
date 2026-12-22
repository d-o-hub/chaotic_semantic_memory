# AGENTS.md - Chaotic Semantic Memory

## Mission
Build and maintain `chaotic_semantic_memory` as a production Rust crate for AI memory systems.

---

## Workflow (REQUIRED for Every Session)

### Phase 1: Context Load (WHAT)
1. **Read state files first**: `@plans/GOAP_STATE.md` (canonical state) and `@plans/ACTIONS.md` (active queue).
2. **Review uncommitted changes**: `git status --short && git diff HEAD`. Scope out or commit unrelated diffs first.
3. **LOC gate pre-check**: `find src crates -name '*.rs' -not -path '*/target/*' -exec wc -l {} + | sort -rn | head -20` (all source files must be ≤ 500 LOC).
4. **Parity & CI check**: `./scripts/check-adr-parity.sh` (ADR parity), `./scripts/goap-orchestrator.sh status` (CI truth), and check conflicts via `scripts/pr-triage.sh` (or `gh pr list --state open --json number,mergeable --jq '.[] | select(.mergeable == "CONFLICTING")'`). **CI truth is derived per head, never stored**: status prints `ci-truth tip=<sha> state=green|red|pending|stale|unavailable`, and `green` holds only when the newest `main` push run's head SHA equals `git rev-parse --short=8 origin/main` — a green run on an older head is *unverified*, not true, and `unavailable` (no gh auth) is never green. So `plans/GOAP_STATE.md` carries no `main_head`/`ci_all_checks_passed`, and `scripts/check-goap-queue-issues.sh` fails closed if either key reappears (2026-11-05: the stored flag cited a run three heads back while `main` was red on two consecutive heads, which also masked that nothing could merge because `lint` is a required ruleset context). A `lint` failure whose `gh run view --log-failed` shows runner `No space left on device` or magic-nix-cache `HTTP 418 ... substituter disabled` is **infra**: re-run the attempt before writing a fix, since downstream `skipped`/`cancelled` jobs hide the real cause.
5. **Roast before implement or merge (MANDATORY)**: every GitHub PR and issue is reviewed and roasted **before** implementing it or merging it — never take a PR/issue at face value. Run the `pr-roast-triage` skill: verify CI truth from annotations (not badges), detect duplicates, and apply the roast rubric (atomicity, title/body honesty, commitlint scope, preserved rationale comments, additive-only `deny.toml`, measured perf claims, workflow impact across skills/AGENTS.md/HARNESS.md/guardrails/workflows, no lockfile/`export.json` noise). A zero-delta or wrong diff is **closed as no-op** with a roast comment; a correct but unmeasured change is not a no-op and stays open with an evidence request. Record the verdict in `plans/PR_ROAST_<YYYY_MM_DD>.md`, update `progress/PROGRESS.md` + `progress/LEARNINGS.md`, and distill the reusable lesson into `.agents/skills/` (update/compact an existing skill rather than adding a near-duplicate). See `skill://pr-roast-triage`.
6. **Verify binary truth**: Confirm behavior against `./target/debug/csm`, never against a stale global install.

### Phase 2: Planning (WHY)
7. **Plan before implementing**: For tasks with 3+ steps, map affected files/crates into `plans/`. Use `triz-analysis` for trade-offs and `task-decomposition` for swarms.
8. **Pre-flight dependency graph**: Analyze crate dependencies before splitting work across multiple PRs.

### Phase 3: Implementation (HOW)
9. **Precision editing**: Read before editing. Preserve comments and docstrings. Child module extraction (e.g. `hyperdim_binary_serde.rs`) is required over comment stripping when approaching 500 LOC.
10. **Perf claims require evidence**: Any PR with perf claims MUST attach Criterion benchmark numbers or flamegraphs via `benchmarking-perf`, in the **PR body** (that is what the CI gate reads; a commit message does not count). Dry-run the gate locally before pushing (`python3 scripts/check-perf-pr-evidence.py "$TITLE" "$BODY"`) and set the body **before** the push — a body edit triggers no run and the gate reads the payload captured by the run. The cited benchmark MUST exercise the changed code path — the gate only checks presence and shape, so confirm the bench actually reaches the changed function: a bench can time a branch the diff never touches (#763: a both-lists-populated bench for a helper only reached when one list is empty) or be blind to a fast-path guard (#909/#891: `make_candidates` prefills score `1.0`, so every `mmr_rerank/*` id skipped the selection loop the PR changed). Never retitle `perf(` → `refactor(` to dodge the gate. Proof method + gate mechanics: the `benchmarking-perf` skill.
11. **Validation gates & Mutation Scope**: Run `./scripts/validate.sh` (fmt, clippy `-D warnings`, test, deny, ADR parity). If touching CLI, run `cargo test --test cli_parity --features cli`. The mutation testing gate (`scripts/mutation_test.sh`) scores unit target coverage (`--lib`). Any logic modified in `src/**` or `crates/**` MUST have unit test assertions in the lib target (`src/**` or crate unit tests) to be mutation-visible; process-level tests in `tests/**` are not run by the mutation gate. Bin targets (`src/main.rs`, `src/bin/*.rs`) are excluded from that profile for the same reason: `--lib` never builds them, so their mutants can only be reported MISSED (they are covered by the CLI/integration targets). A loop whose exit depends on an arithmetic counter is a mutant-shaped hang — `index += 1 -> -=` never terminates, and a cancelled shard reads as "missing shard evidence"; walk an iterator and let any counter serve diagnostics only.
12. **Update state files**:
   - Update `plans/GOAP_STATE.md`: `action_last_completed` (MUST appear exactly once, last key).
   - Update `plans/ACTIONS.md`: remove completed action, update status.
   - Append learnings to `progress/LEARNINGS.md` and progress to `progress/PROGRESS.md`.

### Phase 4: Compound Engineering
13. **Encode corrections**: Fix the immediate issue, then encode a rule in `AGENTS.md` or `agents-docs/` to prevent recurrence.
14. **Leave no warning, failing check or known defect behind** — a warning the gate prints is a defect the next session inherits: fix it, file it with a measured transcript, or record why it is out of scope **in the same session**. That covers red or flaky CI, `⚠`/`warn` lines in the repo's own scripts (`verify-version-sync.sh`'s npm-registry drift while a release is unpublished is the one allowed transient), pre-existing failures found while doing something else, and tool defects you had to work around. A workaround is a finding: encode it as a rule, an issue or a fixture before moving on, never as tribal memory.
15. **Dogfood the memory CLI every session** — record what a task cost and taught through the binary this tree built (`./target/debug/csm`, never a stale global install) and verify the write at database level, because the CLI's defaults are not the ones the skill used to document: `probe` takes a concept id (text recall is `query`), and `inject` without `-t` stores a *random* vector — created, listed, unreachable by meaning (measured 2026-12-08: the topically exact concept scored `0.004` for the phrase that describes it). `query` is hybrid, so a keyword hit on the metadata hides a random vector: `query --semantic-only` is the vector test — and it tests *wording*, not meaning (ADR-0109: a correct paraphrase scores 0.054 beside an unrelated concept's 0.082), so the CLI reports `low confidence` below 0.15 and `--confidence-floor 0` shows the raw ranking. Method and measured scores: the `skill-memory-internal` skill, whose page `scripts/test-skill-memory-doc.sh` executes in `validate.sh`.

### Phase 5: Atomic Commit, PR & CI Gate
16. **Branch first**: `main` is protected; always create a branch (`git checkout -b <type>/<scope>-<desc>`).
17. **Commitlint validation**: Full range `npx commitlint --from origin/main --to HEAD --verbose`. Scopes are strictly defined in `commitlint.config.cjs`.
18. **Push and create PR**: Push branch, create PR with clear description. If resolving child issues, list `Fixes #<id>` for each issue.
19. **Roast verdict required before merge (MANDATORY)**: a PR may not merge until it has been reviewed and roasted per Phase 1 step 5 — CI green is necessary, not sufficient. Record the verdict (`plans/PR_ROAST_<date>.md`). On a no-impact PR: post the roast comment, close it, then update `progress/` and distill the lesson into `.agents/skills/`. Do not silently re-implement a closed PR's idea; a resubmission needs the evidence the roast demanded.
20. **CI truth & merge (one at a time, always current)**: **NEVER use `gh pr merge --auto`** — merge explicitly. Every PR MUST be **up to date with the latest `main`** at merge time: `git fetch origin main`, rebase the PR branch, push, wait for CI to go green on that new head, re-check `mergeable`/`mergeStateStatus`, and only then `gh pr merge <n> --squash --delete-branch`. A green CI on a stale branch is not merge evidence — it never ran against the tree that would land. Each merge moves `main`, so after every merge repeat the rebase → CI → merge cycle for the next PR; never batch merges on stale heads and never merge while another merge is in flight. Merge gating is the **ruleset**, not the check list: `gh api repos/<owner>/<repo>/rulesets/<id>` — required contexts *plus* non-status rules (`code_scanning`/`code_quality` mean CodeQL analyses can hold `BLOCKED` for ~18 min after every required context is green; #909 2026-10-17). See the `github-ci-guardrails` skill.

---

## Core Rules

1. **Always read before editing** — Never guess file contents.
2. **Stay under context limits** — Each instruction must earn its place. Keep AGENTS.md ≤ 200 LOC.
3. **Deterministic gates** — `./scripts/validate.sh` and `./scripts/harness-check.sh all` are mandatory. On a fresh checkout, run `scripts/install-hooks.sh` first; strict validation must not silently install hooks. Test hook execution in parent and linked worktrees, not only configuration text.
4. **Use `@imports` for modularity** — Reference docs via `@path/to/file` syntax.
5. **Plan before implementing** — Map dependencies before touching 3+ files.
6. **Encode errors immediately** — Every bug or workflow friction becomes a documented rule.
7. **Reference, don't duplicate** — Point to source files/ADRs, do not duplicate content.
8. **Never push directly to `main`** — Branch → commit → PR → verify green CI → squash-merge. Every PR MUST be merged from a head that is up to date with the latest `main` (rebase → re-run CI → merge, one PR at a time); **NEVER** `gh pr merge --auto`.
9. **Roast before implement or merge** — Every GitHub PR/issue gets reviewed and roasted before you act on it. Evaluate impact on both the codebase and the coding workflow (skills, AGENTS.md, HARNESS.md, guardrails, GitHub workflows). Close only zero-delta or wrong diffs as no-op; keep correct-but-unmeasured changes open with explicit evidence requests. Record the verdict, update `progress/`, and distill the lesson into `.agents/skills/`. CI green ≠ approved.
10. **Re-create, don't grind** — a PR whose diff has no demonstrated impact on the codebase, or whose merge conflicts cost more to resolve than to redo, is **closed and re-created** as a fresh branch off the current `main` (`git checkout -b <type>/<scope>-<desc> origin/main`, then the intended commits) — never rebased, hand-resolved, or force-pushed through a stale/bot-rewritten head: a bot resolution silently reverts merged work, and a stale head never tested the tree that would land. Rule 9 still owns the verdict: a zero-delta or duplicate PR is closed with no re-creation, while an idea worth landing is re-created rather than salvaged, and either way the roast comment states exactly what the re-created PR must carry.
11. **Keep the plan current through the orchestrator** — every session and every completed action updates `plans/GOAP_STATE.md` (flags, queue length, `action_last_completed`) + `plans/ACTIONS.md` (queue) and appends to `progress/PROGRESS.md` + `progress/LEARNINGS.md`, driven by the `goap-orchestrator` skill (`scripts/goap-orchestrator.sh status|scan|verify`); `plan` overwrites the tracked `plans/GOAP_ORCHESTRATOR.md`, so it is a generator — `git restore` it rather than staging the output.
12. **Clean up every dispatched worktree** — after a PR merges (and at the start of every session), reclaim stale checkouts with `scripts/worktree-hygiene.sh` (dry run by default; `--apply` acts): it drives the do-harness CLI's `cleanup --worktrees --orphans`, which reclaims only provably-landed or registry-orphaned checkouts (a merged PR whose `headRefOid` equals the worktree HEAD — the squash case `git branch --merged` cannot see), refuses dirty/symlinked/in-use trees, and writes a rescue pack (provenance + git bundle) before deleting. Never hand-roll the `git worktree remove --force` dance: nothing in it proves the residue was saved or the work landed. Keep the local branches. Stale worktrees are not free — each carries its own `target/` (one held 13G) and they eventually fill the disk mid-gate, which is how `validate.sh` died on a `.git/lint-cache` write with 149G apparently free. Method: `goap-orchestrator` skill, Agent Trust Boundary.

---

## Key Invariants & Standards

- **Hard Constraints**: Spectral radius in [0.9, 1.1], all files ≤ 500 LOC, test:source ratio ≥ 90%. Details: `@agents-docs/hard-constraints.md`.
- **Coding Standards & DeepSource Parity**: Direct struct construction in `Default::default()`; `.map_or()` / `.is_some_and()` over `.map().unwrap_or()`; `unwrap`/`expect`/`panic` forbidden in lib without justification. Details: `@agents-docs/coding-standards.md`.
- **Release Safety**: Never release with failing CI; synchronized `Cargo.lock`; verify crate ownership. Details: `@agents-docs/release-safety.md`.
- **GitHub API Fallback**: Default `gh issue view` and `gh pr edit` fail on deprecated `projectCards`. Query `--json` fields explicitly or use `gh api -X PATCH repos/.../pulls/<id>`.
- **Cross-Target Compilation**: `src/lib.rs` partitions modules by `#[cfg(target_arch = "wasm32")]`, so native clippy/doc/test never compiles the WASM half (and vice versa). Any change touching a cfg-gated module, or a caller of one, must pass `cargo check --target wasm32-unknown-unknown -p csm-wasm` — `validate.sh`'s last stage. Details: `@agents-docs/coding-standards.md`.
- **CI path selection**: `ci.yml`'s `detect-changes` job runs `csm-ci-select` from `crates/csm-ci-selection` — the policy globs, per-job reasons and fail-closed rules (unknown base, empty change set, unclassified path, unresolvable ref → every job) live in that crate, never as workflow regexes. A new gated job needs its key in the crate's `JOBS` table plus the workflow's `outputs:` block; `cargo test -p csm-ci-selection` asserts both, and asserts every declared output is consumed by some job. A path in a **separate workspace** (`fuzz/**`, whose manifest declares its own `[workspace]`) selects only that workspace's job — `SEPARATE_WORKSPACE_PATHS` is what keeps a two-line `fuzz/Cargo.lock` bump from buying the full matrix.
- Run `python3 scripts/generate_llm_context.py --format yaml` for current tree metrics. Keep generated counts out of tracked state. Use test execution and head-specific CI results for pass/fail evidence.

---

## Key Files
- **Core**: `src/singularity.rs`, `crates/csm-core-lib/src/reservoir.rs`, `src/framework.rs`, `src/persistence.rs`
- **Bridge**: `src/semantic_bridge.rs`, `src/bridge_retrieval.rs`
- **Retrieval**: `src/retrieval/bm25.rs`, `src/retrieval/hybrid.rs`, `src/singularity_retrieval.rs`
- **CLI & MCP**: `src/cli/commands/*.rs`, `src/mcp/tools.rs`
- **State & Plans**: `plans/GOAP_STATE.md`, `plans/ACTIONS.md`

---

## Skills (33 Total)
- **Core**: `rust-development`, `testing-validation`, `goap-planning`, `goap-orchestrator`, `adr-creation`, `github-ci-guardrails`, `git-workflow`, `release-management`, `dist-channel-selection`, `benchmarking-perf`, `debugging-reservoir`, `skill-memory-internal`, `memory-lifecycle-verification`, `turso-memory-verification`, `drawio`, `npm-trusted-publishers`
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
