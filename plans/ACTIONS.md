# ACTIONS — Active GOAP Action Queue

> **Compacted 2026-11-03 (ADR-0097 pattern).** This file holds **active
> actions only** (`queued` | `in_progress` | `blocked` | `deferred`); completed
> entries are not re-added. A verbatim pre-compaction snapshot — including the
> long per-action "last completed" narratives — is archived at
> `plans/.archive/2026-11-03-historical/ACTIONS_2026_11_03.md`. Earlier history:
> `plans/.archive/2026-08-08-historical/`, `plans/.archive/2026-07-20-historical/`
> and git.
>
> More recent completions are recorded in `plans/GOAP_STATE.md`
> (`action_last_completed`, exactly once, last key) and in git.
>
> Hygiene: when an action completes, remove it here, set
> `action_last_completed` in `GOAP_STATE.md`, and let the next dated
> reconciliation snapshot the file. Do not re-add completed entries.

```yaml
# Last session note 2026-12-26 (second session): the queue stays empty. #1197 was not an action — it names a
# gate that could not pass, not work to schedule — so it landed straight as a change: the markdownlint and
# yamllint hooks are green on `main`'s own tree, driven by one wrapper (`scripts/markdownlint-gate.sh`) that
# the hook, `validate.sh` and `quality-gates.sh` share, with `.markdownlint.json` as the profile and the
# append-only records/generated files out of scope. Option 1's narrower reading (wrap `ci.yml`, exempt the
# records) was measured insufficient: 8911 findings across 27 markdown rules and 51 long YAML lines in 7
# workflows. Still open and owner-only: #1070 (revoke the legacy crates.io token, then one release proving
# OIDC still publishes 9/9) — neither half is a diff.
# Last session note 2026-12-26: the queue stays empty. #1189's owner decision arrived — **option 1**,
# macOS CLI builds to a nightly schedule — so `Build CLI (macos-arm64|x64)` left `ci.yml`'s
# `build-cli-cross` matrix for `.github/workflows/cli-macos-nightly.yml` (05:00 UTC cron +
# `workflow_dispatch`, `fail-fast: false`). What used to redden `main` without testing anything is now a
# nightly red nothing gates on, and the next tick is the retry. Two facts the decision record carries
# because the issue's own premise did not hold: this tree has **no macOS test job** (`test-core-arm64` is
# `ubuntu-24.04-arm`, i.e. Linux/NEON), so the nightly build is now the only macOS compile signal; and
# `ci-auto-retry.yml` remains live only for in-repo PR heads (#1115), since no `ci.yml` run can carry a
# macOS CLI job any more. Still open and owner-only: #1070 (revoke the legacy crates.io token, then one
# release proving OIDC still publishes 9/9) — neither half is a diff.
# Last session note 2026-12-24: the queue stays empty. Follow-up to the 2026-12-22 selector fix
# (`dependabot_fuzz_grouped_1190`): #1188 merged as `bcfa259c`, so a `/fuzz` lockfile bump now selects
# `fuzz-build` alone; the `/fuzz` dependabot ecosystem then got the root ecosystem's
# `patch-updates`/`minor-updates` groups (#1190, `a66c97fd`), which turns three weekly PRs into one per
# update type — security updates stay individual by dependabot's own rule. `main` was red at
# `bcfa259c` for an unrelated reason: `Build CLI (macos-x64)` was cancelled on attempts 1-3 by hosted
# runner acquisition, `ci-auto-retry` gives up after one attempt by design, and attempt 4 passed. The
# flake is now the dominant cause of red `main` — 3 of 11 completed push runs, every one of them a
# single macOS job with `steps: []` — so it is measured and filed as **#1189** with three owner
# options (nightly-move, PR-only, second retry). None was applied unilaterally: each changes coverage.
# Still open and owner-only: #1070 (its criterion is a further tagged release through OIDC).
# Last session note 2026-12-22: the queue stays empty, and the tracker held no implementable issue.
# `gh api 'repos/…/issues?state=open'` returned 4 items: three of them are the open PRs, so exactly
# one issue (#1070) is open, and its closing criterion is *a further tagged release publishing 9/9
# crates through OIDC* — a release cut, not a diff (`CHANGELOG.md` `[Unreleased]` is empty, so there
# is nothing to publish yet). The three open PRs were dependabot lockfile bumps inside `fuzz/`;
# roasted with a re-resolution probe and merged in order (`roast_and_merge_dependabot_bumps` in
# GOAP_STATE.md; verdict in plans/PR_ROAST_2026_12_22.md). Two findings worth carrying: the
# #1178 `syn 2.0.119 -> 3.0.10` hop inside a `chore(deps)` patch bump is *required* (restoring it
# makes `cargo metadata --locked` refuse the lock), while #1179's four `windows-sys` downgrades are
# churn (the same probe resolves with 0.61.2 restored) and were dropped in `7d387bf8`. #1180 was
# merged by the owner while its own run had lost `Build CLI (macos-x64)` to the runner-acquisition
# flake (#1113); #1178 followed with every required context green and the same two macOS jobs
# queued — recorded as a deviation in §7 of the roast, not smoothed over. #1070's parting note about
# `NPM_TOKEN` resolves to "no follow-up issue": `release.yml:856`/`:934` still authenticate npm with
# that secret, so it is load-bearing, unlike the crates.io token the owner revoked on 2026-12-11.
# Worktree hygiene clean; ADR parity 108/107; `check-goap-queue-issues.sh` reconciled at 0 actions.
# Same session, follow-up (#1187, `fuzz_workspace_not_a_shared_input_1187`): the roast explained the
# wall clock. `fuzz/Cargo.toml` declares a bare `[workspace]` and `fuzz` is not a root member, but the
# selector's `**/Cargo.lock` shared-input glob and `rust_src`'s own `**/*.rs` matched it anyway, so a
# two-line bot lockfile bump bought 34-41 check runs (five `Build CLI`, `miri`, nine `Test Workspace
# Crates`, `test` 25m14s) that cannot compile the fuzz workspace. `SEPARATE_WORKSPACE_PATHS` now vetoes
# shared-input selection for a declared separate workspace without touching a job's own patterns, and
# `rust_src` excludes `fuzz/**` explicitly; `fuzz/Cargo.lock` selects `fuzz` alone while root
# `Cargo.lock` and `src/lib.rs` stay pinned as controls. Expected effect: ~40 min of matrix and a
# ~30 min `main` push run per bump become ~7 minutes, i.e. the three weekly `/fuzz` PRs stop costing
# ~2 h of runner time. `policy.rs` crossed 400 LOC during the change, so `JOBS` moved to
# `policy/jobs.rs` instead of trimming the per-job rationale.
# Last session note 2026-12-21: the queue stays empty. `csm inject` without `--database` reports
# `✓ concept injected` while writing to git-local `.git/memory-index/csm.db`, so three dogfooding
# writes this session were invisible to the shared `.agents/csm-memory/skill-memory.db`
# (`inject_database_default_documented` in GOAP_STATE.md; verdict in
# plans/PR_ROAST_2026_12_21.md): one bullet in `skill-memory-internal/SKILL.md` now says the flag
# is load-bearing, and the entry is written with `--database` and verified at row level (42
# concepts; the new id scores 0.1035 by meaning at rank 2, behind an unrelated 0.1053 - ADR-0109
# behaviour, not a defect). Mine to own: I first read the fallback as a CLI bug, and the first
# commit's two claims were overstated; both corrected before merge (d892b3f4, #1184).
# Worktree hygiene ran clean (`no linked worktrees`, `no orphaned checkouts`); disk was 91% with
# 44G free, watched but not acted on. #1070 is still owner-only (revoke the legacy crates.io token).
# Last session note 2026-12-20: the queue stays empty. The 14 ShellCheck warnings recorded on
# 2026-12-18 are fixed (`shellcheck_warnings_cleared` in GOAP_STATE.md; §11 of the roast): the set
# is clean at `--severity=warning` and the enabled gate exits 0. Three were real defects — a sed
# `g` flag silently dropped by propagate-version.sh, a redirect that silenced the wrong stream in
# pre-release-validate.sh, and a dead FAILED counter in sync-docs.sh. ShellCheck remains opt-in;
# making it required needs a shellcheck install in ci.yml and is an owner decision.
# #1070 is still owner-only (revoke the legacy crates.io token).
# Last session note 2026-12-18: the queue stays empty. The last recorded finding — the opt-in
# ShellCheck gate and the warning it could not see — is fixed (`shellcheck_gate_can_fire` in
# GOAP_STATE.md; verdict in plans/PR_ROAST_2026_12_17.md §10): the runner's severity was `error`
# where the repository has 0 findings, so it is `warning` now (15 measured), the `SC2046` at
# generate-agents.sh:43 is quoted, and the fixture pins the threshold by answering by severity.
# 14 warnings remain in 5 release/GOAP scripts, recorded with the per-file breakdown and not
# gated, because each needs its own fixture-aware sweep. `.claude/skills` was removed on the
# owner's instruction; both the hook and validate.sh guard on its existence, so no gate changed.
# #1070 is still owner-only (revoke the legacy crates.io token).
# Last session note 2026-12-17 (sixth): the queue stays empty. The duplicate `csm` binary targets
# recorded in the previous note were fixed (`unify_cli_dispatcher_0110` in GOAP_STATE.md; ADR-0110;
# verdict in plans/PR_ROAST_2026_12_17.md §9): one dispatcher in `src/cli/entry.rs`, two shims, and
# a validate.sh sensor that fails on an unqualified `--bin csm`. The other two recorded findings
# stay open and unfiled: the untracked `.claude/skills` farm that vanishes, and the one-off
# `cargo build --bin csm` failure that did not reproduce. #1070 is still owner-only (revoke the
# legacy crates.io token).
# Last session note 2026-12-17 (fifth): the queue stays empty. #1171 — the text vector is a
# position-sensitive bag of hashed tokens while the docs promised recall by meaning — is
# implemented in the session that started it (`document_lexical_text_vector_1171` in
# GOAP_STATE.md; verdict in plans/PR_ROAST_2026_12_17.md §8). The issue's proposed 0.1 filtering
# floor was measured to hide correct hits, so the guard reports low confidence instead of
# dropping rows. Still open: #1070 (owner-only: revoke the legacy crates.io token) and the two
# findings the roast recorded but did not file (duplicate `csm` bin target on target/debug/csm;
# the untracked .claude/skills farm that vanished mid-session).
# Last session note 2026-12-17 (fourth): the queue stays empty. #1165 — `benchmarks/` could run a
# dataset but could not compare two runs without diffing two different experiments — is implemented
# in the session that started it (`compare_benchmark_runs_offline_1165` in GOAP_STATE.md; verdict in
# plans/PR_ROAST_2026_12_17.md §7). Every run now writes `run.json` and `compare` refuses to diff
# runs whose dataset digest, gold digest, `top_k`, mode or scorer version differ. Nothing was queued
# between start and completion. Still open: #1171 (text vector is lexical; document it and add a
# confidence floor), #1070 (owner-only: revoke the legacy crates.io token).
# Last session note 2026-12-17 (third): the queue stays empty. #1169 — the script-catalog caller
# scan skipped suffixless files, so `.githooks/pre-commit` was invisible and `validate-skills.sh`
# read as `operator-only` while it blocked commits — is implemented in the session that started
# it (`see_extensionless_hook_callers_1169`; verdict in plans/PR_ROAST_2026_12_17.md §6).
# Still open: #1171 (text vector is lexical; document it and add a confidence floor),
# #1165 (benchmark comparison mode, P2), #1070 (owner-only: revoke the legacy crates.io token).
# Recorded, not filed: a pre-existing `SC2086` at scripts/generate-agents.sh:43, visible only
# because ShellCheck is opt-in here (`run-shellcheck-optional.sh` prints SKIPPED, rc 0).
# Last session note 2026-12-17 (second): the queue stays empty. #1166 — the Dependabot
# auto-merge step turned a failed `gh pr checks` into "zero failed checks" and merged, counted
# no `pending` bucket, and merged without binding the head it inspected — is implemented in the
# session that started it (`require_merge_evidence_and_head_pin_1166`; verdict in
# plans/PR_ROAST_2026_12_17.md §5). Nothing was queued between start and completion.
# Still open: #1169 (catalog caller detector, filed this session), #1165 (benchmark comparison
# mode, P2), #1070 (owner-only: revoke the legacy crates.io token).
# Last session note 2026-12-17: the queue stays empty. #1167 was roasted and implemented in the
# session that started it (`validate_claude_skill_mapping_1167` in GOAP_STATE.md; verdict table
# plans/PR_ROAST_2026_12_17.md), so nothing was queued between start and completion — never leave
# an `in_progress` entry behind a `Fixes #<id>` line, which is what redded `lint` on #1114's head.
# Still open and not yet roasted in depth: #1166 (dependabot-auto-merge counts a failed
# `gh pr checks` as zero failures and merges without `--match-head-commit`) and #1165 (benchmark
# comparison mode, P2). #1070 stays owner-only (revoke the legacy crates.io token).
# `main`'s red at session start was infra, not code: `Build CLI (macos-arm64)` cancelled with
# `steps: []` on three attempts, and it is not a required context.
# Last session note 2026-12-16: the queue stays empty. #1162 — the pre-commit shellcheck hook
# pinned a 404 upstream and blocked every commit on a clean clone — is implemented in the
# session that started it (plans/PR_ROAST_2026_12_16.md), so it is not queued. #1070 remains
# owner-only (revoke the legacy crates.io token; no code change exists).
# Last session note 2026-12-15: the queue stays empty and the six remaining issues from
# the 2026-12-14 roast are resolved. #1151 landed earlier as #1157; the other five were
# implemented in the 2026-12-15 session as three PRs, none of them queued here because each
# completed inside the session that started it: #1158 -> #1159 (a7c0118), #1152 -> #1160
# (4daa30a), and #1148/#1149/#1150 -> #1161 (0a67f0b). The sequencing the 2026-12-14 roast
# asked for was honoured: #1148, #1149 and #1150 shipped together because they edit the same
# four functions in src/framework_persistence.rs. #1070 is still owner-only (revoke the
# legacy crates.io token) and has no code change to make. Landing evidence:
# plans/PR_ROAST_2026_12_15.md.
# Last session note 2026-12-14: the queue stays empty. Eight issues were roasted
# (plans/PR_ROAST_2026_12_14.md); two became PRs — #1147 -> #1153 and #1141 -> #1154 —
# and neither is queued because both completed inside the session that started them.
# The six deferred issues are sequenced there rather than queued here: #1151 (durable
# deletion counts) before #1152's count half, and #1148 (coordinate reloads with durable
# mutations) together with #1149 (staged namespace loads), because both edit the same four
# functions in src/framework_persistence.rs. #1070 is owner-only (revoke the legacy
# crates.io token) and has no code change to make.
# Queue empty as of 2026-11-08 (roast_and_close_zero_impact_prs_1016_1017_1018).
# The #1015 keeper, publish_crates_io_over_oidc_from_dispatch (ADR-0104), landed as
# 53052df1 immediately before this triage and is recorded in GOAP_STATE.md.
# The triage closed #1018/#1017/#1016 as zero-impact; record:
# plans/PR_ROAST_2026_11_08.md. Neither entry is re-added here.
# The earlier action, bound_chaotic_lsh_and_voronoi_lsh_input_dim (#961), landed as
# PR #1008 -> 546727d0.
# Queue empty in this branch as of 2026-11-12: Issue #1002's validator and
# required CI gate are implemented; completion is reflected in GOAP_STATE.md.
# Last completed 2026-11-15: patch_quinn_udp_rustsec_2026_0538 (#1034),
# merged as PR #1035 -> 11ce127d. Cargo.lock resolves quinn-udp 0.5.16;
# local cargo audit, cargo deny, and PR CI passed. Main CI run 43687783467
# failed at queue reconciliation because this closed issue remained active.
# The post-merge security audit still lacks a successful main-CI verdict.
# Last completed 2026-11-15: implement_typed_ci_path_selection_992 (#992) —
# the seven detect-changes outputs now come from crates/csm-ci-selection, so
# src/cli/mcp.rs selects mcp-feature instead of leaving that job skipped.
# Queue stays empty; the roast record is plans/PR_ROAST_2026_11_15.md.
# Queue empty as of 2026-11-16 too: the three open Dependabot PRs that held
# main's Pre-Release Gate refused (PR Drain, run 43840583406) were roasted,
# brought up to the current main one at a time and drained - #1042 -> a6dad76b,
# #1041 -> d7e10e2d, #1043 -> d1ec01bf - and the roast record landed as PR
# #1044 -> 66195f0f. Zero open PRs afterwards.
# Last completed 2026-12-08: bound_and_budget_the_mutation_sweep (#1125), three PRs —
# #1130 -> 1fec7e51 (bounded the two genuine hangs) and #1131 -> c136e0a0 (budget).
# The roast (plans/PR_ROAST_2026_12_08.md) re-measured the issue's headline: of shard
# 1's 14 `Timeout` outcomes, 8 never executed a test at all (a `--build-timeout 180`
# expiring while rustc linked a test target under MUTANTS_JOBS=4), 3 were retried
# build timeouts, and only 3 were hangs. Fixed accordingly: framework_import_apply.rs
# now walks `0..IMPORT_NAMESPACE_ATTEMPTS` instead of an unbounded `loop`, the
# subscription test's `recv()` carries a deadline, the full profile builds under 600 s
# instead of 180 s, and scheduled-evidence.yml shards 6 ways instead of 3 so a slicer
# fits its 180-minute cap instead of being cancelled by it. owner closed #1125 as
# completed; the retirement of this entry is what lasts.
# Last completed 2026-12-07: cover_main_head_ci_runs (#1126), merged as PR #1127 ->
# 3a1e14ea. A dropped push event left main's head e82948c7 with no ci.yml run at
# all: three runs for the head and none of them `CI` (two retry skips and a
# dynamic CodeQL run GitHub displays as "Push on main"). ci.yml now accepts
# workflow_dispatch — detect-changes already maps a dispatch's empty before-sha to
# mode=all, so a recovery runs every job — and ci-auto-retry.yml gained an
# every-other-hour schedule plus main-head-coverage, which runs
# scripts/ci-main-head-coverage.sh: covered / recovered / missing, dispatching a
# missing head once (the recovery run is its own guard) and failing loudly.
# The effect flag main_head_ci_coverage_recovered is true in GOAP_STATE.md.
# Retired in a follow-up because this entry shipped behind its own `Fixes #1126`
# line — the second occurrence of that defect in one day, which is why the rule is
# now "write the completion block in the same diff as the queue entry".
# Last completed 2026-12-07: adopt_do_harness_cleanup_for_worktree_hygiene (#1121),
# merged as PR #1123. plans/invariants.json makes this repo a harness root, and
# scripts/worktree-hygiene.sh replaces AGENTS rule 12's manual `git worktree remove
# --force` dance with the hub's `do-harness cleanup` — a pass per invocation
# (--worktrees, then --orphans), a merged PR whose headRefOid equals the worktree
# HEAD as the squash-merge proof `git branch --merged` cannot see, identity-guarded
# orphans, and a rescue pack written before any delete. Dry run by default and it
# writes nothing (the rescue dir is created only under --apply); fixture
# scripts/test-worktree-hygiene.sh, 18 cases, wired into scripts/validate.sh.
# The effect flag worktree_hygiene_reclaimed_through_the_cli is true in
# GOAP_STATE.md. The action was retired here in the same PR that closed #1121:
# leaving an in_progress entry behind a `Fixes #<id>` line is exactly how #1114
# redded the required `lint` context on its own merge head.
# Last completed 2026-12-04: retry_cancelled_macos_runner_jobs (#1113),
# merged as PR #1114 -> c4107b63. scripts/ci-auto-retry-macos.sh plus
# .github/workflows/ci-auto-retry.yml rerun a main-push run's failed jobs when
# every non-success job is a cancelled macOS CLI build and no job carries
# run_attempt > 1 (one retry per run id; a second flake stays red for a human).
# The effect flag ci_auto_retry_covers_runner_cancellation is true in
# GOAP_STATE.md. Queue empty again as of 2026-12-04.
```

Dependency reading, so a later session does not re-derive it: #960 -> #954 -> #955 is the
release chain (a refusal that cannot name the failing gate job, a verifier that stops at the
first missing artifact, an attestation that silently degrades). #948 and #949 and #961 are
independent of everything. #951/#952/#959 are **strictly sequential**: all three edit
`.github/workflows/ci.yml` and `scripts/mutation_test.sh` in the same regions (job
`mutation-test`, the `--exclude` block, `MUTATION_THRESHOLD`), and parallel PRs there
guarantee a conflict and a bot resolution that reverts one of them (`AGENTS.md` Rule 10).
`repair_the_release_gate_race` (#953) is not queued — it landed as PR #962 and is recorded as
`action_last_completed` in the 2026-11-03 archive snapshot.

The queue is still empty as of 2026-11-15: `scope_mutation_build_to_lib_target_1005` landed as PR
#1039 -> `c59c752c`, closing issue #1005, with all eight mutation shards green in 3-4 minutes (shard
7 — the one that died in its baseline — 3m19s). Its predecessor,
`repair_mutation_scope_and_parser_hang_1038`, completed immediately before it. Both are recorded as
`action_last_completed` history in `plans/GOAP_STATE.md` and in git, not re-added here.

The queue is still empty as of 2026-11-16: the Dependabot trio (#1041/#1042/#1043) landed after the
roast and drain described above, and there are no open PRs at that point.

The queue is still empty as of 2026-11-24: two RustSec advisories published after `main`'s last green
run (`RUSTSEC-2026-0592` on `url`, patched in 2.5.9; `RUSTSEC-2026-0543` on `chrono`, unmaintained with
no patch) were reddening `Cargo Deny` and `lint` on every head. The fix landed first as #1057
(`65fed3ac`), then the six dependency PRs were rebased onto each successive `main` and merged one at a
time with all six required contexts green on the exact head: #1051 `1bf3fa35`, #1058 `af3fa216`
(superseding #1052, which Dependabot closed mid-flight), #1053 `71dbd8ca`, #1054 `ed4e863a`, #1055
`fd498e76`, #1056 `e00fbeb8`. Zero open PRs afterwards; record `plans/PR_ROAST_2026_11_24.md`.

The queue is still empty as of 2026-11-26: issue #1076's shape drift
(`key_files.adrs` pointing at `plans/adr/`) was roasted, implemented and recorded
inside one session, so nothing was queued between start and completion — the
entry is `action_last_completed: context_key_files_adr_registry_1076` in
`plans/GOAP_STATE.md`, the diff is PR #1083, and the verdict table is
`plans/PR_ROAST_2026_11_26.md`. Open issues afterwards: #1075 (duplicate test
names vs the 10 printed) and #1070 (owner-blocked crates.io OIDC configs).

The queue is still empty as of 2026-11-26 (second action of the day): issue #1075
was roasted, implemented and recorded inside one session, so nothing was queued
between start and completion — the entry is
`action_last_completed: duplicate_test_name_leads_1075` in `plans/GOAP_STATE.md`,
the diff is the `test/workspace-test-name-dispositions-1075` branch, and the
disposition table is the second section of `plans/PR_ROAST_2026_11_26.md`. The
three same-body duplicates are gone (1247 -> 1244 tests), the nine distinct-name
collisions are renamed per subject, and the inventory now reports 0 shared names
with a fixture that fails when its header count and its listing disagree. Open
issues afterwards: #1070 (owner-blocked crates.io OIDC configs) and the new
follow-up on `csm-chaos --features experimental-voronoi-lsh` not compiling.

The queue is still empty as of 2026-11-26 (third action): issue #1084 — filed from
the #1075 verification, so it never sat in the queue — was roasted and fixed in
the same session. `action_last_completed: fix_no_std_experimental_test_build_1084`.
Two `vec!` calls in `csm-chaos`'s `voronoi_lsh` test module became
`alloc::vec![…]`, and `scripts/validate.sh` gained a `std`-off build of the four
experimental features (the `--all-features` stages that CI's `lint` job runs had
`std` on, which is why nothing saw it). Remaining open issues: #1070
(owner-blocked crates.io OIDC UI configs — the 2026-11-17 dispatch's 400 names
`release.yml` nine times, so the workflow side needs no change).

The queue is still empty as of 2026-11-27 (second action): #1089 (`ci(release)`, the do-harness
release-pipeline port) was roasted rather than merged — required `lint` red on a 253-line
`SKILL.md`, no ADR for the trigger inversion, `release_wait_event_driven` left stale, and a 15-file
single-commit diff. The demands are on the PR itself and the verdict is
`plans/PR_ROAST_2026_11_27.md`; nothing was queued because the work belongs to that PR's author,
and #1070 stays owner-blocked on crates.io UI config.


The queue is still empty as of 2026-11-27 (third action): the #1089 roast demands were implemented on that
PR's own branch (skill trim 253 → 246, ADR-0106 + registry + supersession note in ADR-0042, the
`release_wait_event_driven` flag flipped, `release-no-verdict.sh` deleted with its fixture cases and catalog
entries). Still outstanding there: the diff split. Nothing was queued, because the remaining work is the
author's and #1070 stays owner-blocked.

The queue is still empty as of 2026-11-27 (fourth action): #1089's two red required contexts were cleared
without queuing anything, because both belonged to that PR. `commitlint` was reading the remote head's
untyped `merge: bring main (97d7d95c)…` — the branch was re-created locally with the typed
`chore(release): merge main into the release-pipeline branch` over the byte-identical tree, and
`npx commitlint --from origin/main --to HEAD` is now 0 problems. `lint` was `actionlint` rejecting
`concurrency.queue`, a documented key it has not implemented (rhysd/actionlint#654, #657; open at
v1.7.12), so `scripts/check-actionlint.sh` carries one anchored `-ignore` and its fixture proves a typo'd
`queu: max` still fails. Still open on that PR: the diff split, and the roast's sequencing — #1070's first
green `publish-crates.yml` dispatch should be observed before this lands.

The queue is still empty as of 2026-11-28: #1089 merged as `4fb64523` and its branch is gone. Nothing was
queued for it — the two red required contexts were cleared on the branch itself (`commitlint` on the remote
head's untyped merge commit, replaced by a typed one over the identical tree; `lint` on actionlint rejecting
the documented `concurrency.queue` key, now one anchored `-ignore` with a negative-control fixture). The
roast's sequencing rule was overridden by explicit owner decision, so the release trigger rewrite landed
before `#1070` had any green `publish-crates.yml` dispatch to observe (`#1070` stays owner-blocked on the
crates.io trusted-publisher UI config, its only dispatch, 2026-11-17, failed in 22s). Open items now: `#1070`
alone, plus two roast demands recorded but unmet on the landed diff (the commit split; an observed publish
dispatch before the rewrite).

The queue is still empty as of 2026-11-29: the crates.io root cause was found and fixed without queueing.
Run 44030925121's 400 said it plainly — the nine trusted-publisher configs name `release.yml`, the JWT came
from `publish-crates.yml`. That split existed only because crates.io refuses OIDC tokens minted from
`workflow_run`, and ADR-0106 had already replaced that trigger with a `v*` tag push, so ADR-0107 moves the
publisher back into `release.yml` (job `publish-crates`) and deletes `publish-crates.yml` plus the
dispatch-and-poll job. Zero crates.io UI edits; an untagged dispatch of `release.yml` is now the config
sensor. Remaining on #1070: revoke the legacy API token, and flip both crates.io flags once a dispatch
proves the exchange.

The queue is still empty as of 2026-12-04: the hosted-macOS runner flake (#1113) landed as PR
#1114 -> `c4107b63` — `scripts/ci-auto-retry-macos.sh` and its `ci-auto-retry.yml` wrapper rerun a
main-push run's failed jobs when the only non-success jobs are cancelled macOS CLI builds, one shot
per run id. Its merge red the required `lint` context on its own head because the queue entry was
retired only afterwards; the reconciliation gate did exactly its job (`STALE: github_issue: #1113
is CLOSED`).
