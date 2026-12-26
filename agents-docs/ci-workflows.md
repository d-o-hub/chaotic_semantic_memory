# CI Workflow Map

Every workflow in `.github/workflows/`, what fires it, and what it gates —
so an agent never has to re-derive the pipeline from YAML (issue #1069).
AGENTS.md names `ci.yml` (the sprint rules); `agents-docs/release-safety.md`
owns the release pair (`release.yml` / `pre-release-gate.yml`); this map covers the rest
and the required-context list. crates.io publishing is a job inside `release.yml` (ADR-0107),
not a workflow of its own.

## Workflows

| Workflow | Fires on | What it does / gates |
|---|---|---|
| `ci.yml` | `push` to `main` + every PR | The main gate. `detect-changes` runs `csm-ci-select` (policy globs live in `crates/csm-ci-selection`, never as workflow regexes) and enables/disables jobs per path class, failing closed to every job on ambiguity. Owns the required merge contexts: `lint`, `test`, `mutation-test` (8-shard union), `commitlint`, `Build CLI (linux-x64)`, plus Codacy (see below). `build-cli-cross` carries `linux-arm64` and `windows-x64` only: the two macOS entries moved to `cli-macos-nightly.yml` (issue #1189). |
| `cli-macos-nightly.yml` | Nightly cron (05:00 UTC) + `workflow_dispatch` | Builds `csm` for `aarch64-apple-darwin` and `x86_64-apple-darwin` with `--locked`, `fail-fast: false` so a lost runner on one arch cannot cancel the other. Holds the macOS CLI coverage that used to run per commit, because a hosted-macOS job that never acquires a runner is cancelled with `steps: []` and reddened `main` without testing anything (issue #1189, owner option 1: 3 of 11 completed `main` push runs on 2026-12-22/24). Nothing gates on it, so a lost runner costs a nightly red — the next tick is the retry — instead of a blocked merge or release. This tree has no macOS *test* job (`test-core-arm64` is `ubuntu-24.04-arm`), so this workflow is the only macOS compile signal. |
| `tooling-guard.yml` | PRs against `main` | Guards critical-file deletions (`.githooks/pre-commit`, `ci.yml`, `scripts/harness-check.sh`, `scripts/quality-gates.sh`, `flake.nix`, …) and runs lightweight lint fixtures; independent of `ci.yml`'s path selection. |
| `benchmark-ci.yml` | PRs touching benchmark paths | Runs the graph-candidates benchmark and `scripts/benchmark-evidence.sh` for scale evidence (ADR-0095 evidence tiers). |
| `fuzz.yml` | PRs touching fuzz paths | `fuzz-short`: ~30s runs on changed targets; weekly cron covers the full sweep. Selection and the run loop live in `scripts/fuzz-run.sh` (fixture `scripts/test-fuzz-run.sh`), never as inline step shell: it diffs the event `base...head`, falls back to the full target list on an unavailable base, an unreadable diff, a dependency-input change or a target cargo-fuzz does not list, fails on failed/empty discovery, builds each target before it is timed, and treats a watchdog kill as incomplete (issue #1195). |
| `version-integrity.yml` | PRs touching version surfaces | Keeps version literals synchronized across manifests/docs (`scripts/check-version-literals.py`). |
| `dependabot-auto-merge.yml` | Schedule (`*/15`) | Auto-merges *roasted* Dependabot PRs once every required context is green on their current head (#1061); it never sweeps non-Dependabot PRs. |
| `scheduled-evidence.yml` | Weekly cron (Sunday) | Scale evidence + full mutation sweep (weekly evidence tier). |
| `pages.yml` | `push` to `main` | Publishes the mdBook (`book/`) to GitHub Pages. |
| `dist.yml` | `workflow_dispatch` | Manual dist-channel build dispatch (see `dist-channel-selection` skill). |
| `auto-release.yml` | `workflow_run` on CI completion (`main`) + `workflow_dispatch` | Release preparation and tagging: `prepare` derives the bump from conventional commits (`scripts/release-derive.sh`), opens/refreshes the `release/vX.Y.Z` PR and retires superseded proposals; `ship` (dispatch or next green `main` CI) tags the `main` tip and dispatches `release.yml -f tag=v*`. See `agents-docs/release-safety.md`. |
| `release.yml` | `v*` tag push + `workflow_dispatch` (tag = release/recovery, empty = dry run) | Validates the tagged commit (tag == version, CI + Pre-Release Gate green for that SHA) → build matrix + provenance → GitHub Release → `publish-crates` (OIDC token exchange, nine crates in dependency order) → npm publishes → `verify-release`. Never creates the tag. See `agents-docs/release-safety.md` and ADR-0106 (which supersedes ADR-0042's trigger model). |
| `pre-release-gate.yml` | `workflow_run` on CI completion | The drain/refusal gate: refuses to release while unlabelled PRs are open; bounded wait, no `--auto` double-trigger. See the 2026-11-25 roast record and `github-ci-guardrails` skill. |
| `ci-auto-retry.yml` | `workflow_run` on CI completion (`main` + in-repo PR heads) + a 2-hourly cron | Reruns a failed CI run's jobs **only** when every non-success job is a cancelled `Build CLI (macos-*)` (the hosted-macOS runner-acquisition flake, actions/runner#4833: a queued hosted job is given up on after ~15 min with `steps: []`; queue time is not `timeout-minutes`) and no job carries `run_attempt > 1`. One retry per run id; a second flake stays red for a human. Since issue #1189 no `ci.yml` run can carry a macOS CLI job at all — the signature now only appears on a `cli-macos-nightly.yml` run, which this workflow does not watch — so what remains live is the in-repo PR-head scope the same script covers (PR #1115) and the historical `main` runs. Its scheduled tick also dispatches `ci.yml` for a `main` head that got no run (issue #1126). Decision: `scripts/ci-auto-retry-macos.sh` (fixture `scripts/test-ci-auto-retry-macos.sh`). |

## Which jobs a change buys

`detect-changes` classifies every changed path, and a job runs unless **every**
path is proven irrelevant to it — unknown, empty or unresolvable change sets
select everything rather than risk a skipped gate. Three consequences are worth
knowing before reading a long check list as evidence:

- **`**/Cargo.lock` is a shared build input**, so any lockfile change runs the
  specialized jobs — deliberately (issue #992: over-running costs minutes, a
  skipped gate costs a regression).
- **A required context always reports, but its work need not run.** `test` now depends on
  `detect-changes` and runs the workspace suite only when `rust_src` or `cli_cross` is true — and
  runs it anyway whenever that selection is not `success`, because a failed selection is "everything
  changed", never "nothing changed". The context still reports on every pull request, so the ruleset
  is satisfied while a Markdown or `fuzz/`-only diff skips 25 minutes of tests it cannot reach.
  `lint` still runs the whole gate every time: `scripts/validate.sh` has no path-aware mode, and its
  ~40 fixtures are exactly what a docs or `scripts/` change needs — splitting them is the next step,
  not a silent skip.
- **A separate cargo workspace is the one declared carve-out**
  (`SEPARATE_WORKSPACE_PATHS`, #1187): `fuzz/Cargo.toml` declares its own
  `[workspace]` and `fuzz/` is not a root member, so `fuzz/**` selects
  `fuzz-build` alone. Before it, a two-line `fuzz/Cargo.lock` bump bought 34-41
  check runs — five `Build CLI` builds, `miri`, nine `Test Workspace Crates`,
  `test` at 25m14s — none of which compiles that workspace.

## Required merge contexts — and the one that is not in this tree

The branch ruleset gates merges on: `lint`, `test`, `mutation-test`,
`commitlint`, `Build CLI (linux-x64)`, and `Codacy Static Code Analysis`, with
non-status rules holding `mergeStateStatus: BLOCKED` for ~18 min after contexts
go green (CodeQL `code_scanning`/`code_quality` — wait it out, it is never a
red).

**`Codacy Static Code Analysis` is produced by the external Codacy app, not by
anything in this repository.** There is no workflow, config, or script here
that creates it, and nothing in-tree can fix it directly: quality-gate
failures and false-positive suppressions are worked through the `codacy`
skill, and the context is expected to appear on every PR automatically. Do
not chase it in-repo (do not add workflows, do not edit the check list trying
to create it) — it is visible only on the PR's check list and ruleset.
