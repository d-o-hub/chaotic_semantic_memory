# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-12-08

- fix(ci): retire the mutation-sweep queue entry after #1125 closed (#1132)
- fix(ci): give the mutation sweep a budget its shards can fit (#1131)
- fix(framework): bound the import retry so a mutant cannot spin (#1130)
- fix(ci): retire the queue entry that reds main's lint (#1128)
- fix(ci): dispatch a CI run when main's head has none (#1127)
- ci(deps): bump actions/setup-node from 7.1.0 to 7.2.0 in the actions-updates group (#1119)
- feat(ci): adopt the do-harness cleanup CLI for worktree hygiene (#1123)
- ci(deps): bump taiki-e/install-action from 2.90.11 to 2.90.13 (#1120)
- chore(deps): bump rmcp (#1122)
- fix(deps): bump serde_json past RUSTSEC-2026-0649 and -0650 (#1124)
- test(persistence): cover the bounded write-retry paths (#1118)
- ci: extend the hosted-macOS auto-retry to same-repo PR runs (#1117)
- docs(agents): record Codacy's new-unsafe finding (#1108) (#1116)
- ci: retire the #1113 GOAP action and fix the dependabot auto-merge runner (#1115)
- ci: retry the hosted-macOS runner flake that reds main (#1114)
- docs(goap): record the v0.4.1 tagged release proof (#1112)
- docs(goap): record the 2026-12-02 release verification fixes (#1110)

## [0.4.1] - 2026-12-02

- fix(release): check out the tree in verify-release before probing (#1109)
- fix(release): bound verify-release probes inside the job timeout (#1106)
- fix(ci): clear the Rust 1.100 lint findings that red the lint gate (#1107)

## [0.4.0] - 2026-12-01

### Security
- **crates.io publishing moved back into `release.yml` (ADR-0107)**: the nine
  trusted-publisher configs name `release.yml`, so the OIDC JWT minted by a job
  in `.github/workflows/publish-crates.yml` could never match — every publish
  was answered with `400 ... does not match the workflow filename ...
  in the JWT. Expected workflow filenames: release.yml` (run 44030925121). The
  publisher is now a `publish-crates` job in `release.yml` (`environment:
  crates.io`, `id-token: write`, `queue: max` and `cancel-in-progress: false`,
  25-minute bound under the 30-minute token), which is legal because ADR-0106
  replaced the `workflow_run` trigger crates.io refuses with a `v*` tag push.
  `publish-crates.yml` and `trigger-crates-io-publish` (the dispatch-plus-poll
  handoff) are deleted; the untagged dispatch now runs the exchange and every
  `cargo publish --dry-run`, so the configs can be proven without publishing.
  No crates.io UI edit is needed. See ADR-0107 and `agents-docs/release-safety.md`.
- **Supply chain (`deny.toml`, #966)**: the critical `GHSA-m665-v7pm-7grj` /
  `CVE-2026-115905` (`zip <= 9.0.4`) was resolved on 2026-11-03 when
  `libduckdb-sys` 1.20000.1 dropped its `zip` build-dependency. The
  `RUSTSEC-2026-0367/0368/0369` ignores that rested on `csm-duckdb` enabling
  `duckdb/bundled` were removed from both policy files;
  `scripts/check-bundled-ignore-reason.sh` now fails if a zip ignore outlives
  the package or if `bundled` disappears while an ignore remains, and requires
  the GHSA record with a re-check trigger.
- **crates.io publishing no longer reads a long-lived API token (ADR-0104)**:
  a new `.github/workflows/publish-crates.yml` mints a 30-minute OIDC token via
  `rust-lang/crates-io-auth-action` (SHA-pinned) on a `workflow_dispatch`
  naming a `ref` and `version`, publishes the nine crates in dependency
  order, and finishes by re-probing the sparse index for all nine so a
  partial publish (crates.io scopes the token to the crates whose trusted
  publishers match) fails loudly and is resumable by re-dispatch.
  `release.yml`'s `publish-crates` job is deleted — crates.io refuses
  tokens minted from the `workflow_run` event that triggers `release.yml`,
  so no edit to a job in that file could ever have used Trusted Publishing.
  `release.yml` instead gains `trigger-crates-io-publish`, which posts the
  `workflow_dispatch` for the tag it just created (`workflow_dispatch` is the
  one accepted event a running workflow can still cause), finds the run it
  spawned by that run's `head_sha`, and goes red if the run fails, is held by
  an environment approval, or never appears — so a normal release still
  publishes to crates.io, from a workflow that can. No workflow reads
  `secrets.CARGO_REGISTRY_TOKEN` any more.

### Fixed
- **CI selection (`ci.yml`, #992)**: `detect-changes` was a block of shell regexes
  embedded in the workflow, and its `mcp` rule matched only `src/mcp/**`, so
  `src/cli/mcp.rs` and both `tests/mcp*_integration.rs` targets could change
  without the dedicated `cargo test --features mcp` job ever running. The decision
  now lives in `crates/csm-ci-selection` (library plus the `csm-ci-select`
  binary): the policy is a declared glob table with a stated reason per job,
  discovery resolves `<ref>...HEAD` through their merge base with
  `git diff --name-status -z` and keeps Git's diagnostic instead of inferring an
  empty diff, and a failed discovery, an empty change set or an unclassified path
  each select every job. Because every specialized job compiles workspace crates,
  any Rust, manifest, lockfile, toolchain or CI-workflow change selects them all;
  only documentation, plans, skills and tooling select nothing. `ci.yml` now calls
  the selector and wraps that call so a toolchain or build failure enables every
  job rather than skipping one. 49 tests — 36 unit, 12 acceptance cases over real
  Git ranges, and 1 workflow-wiring assertion — pin the classification table.
- **Chaos (`csm-chaos`, #961)**: `ChaoticLsh::new` and `VoronoiLsh::new` bounded their
  allocation only by `input_dim`, so an untrusted dimension could request a GiB-scale table
  (`10240 * 100_000 * 4 B` ≈ 3.8 GiB) and a multiplication by `usize::MAX` could overflow.
  Both now clamp to one shared `MAX_INPUT_DIM` (4096; 160 MiB / 320 MiB per instance) and
  expose `input_dim()`, while the new `try_new` constructors reject zero or oversized
  dimensions with `InputDimensionError` instead of substituting a different shape. A
  shape-mismatched `project` still yields an all-zero hypervector — that behaviour is now
  documented and tested rather than implicit.
- **Release tooling (`scripts`, #982)**: `sync-version.sh` rewrote only
  `$CURRENT_VERSION` — the value read before the release — so a `"version"`
  literal that was already older was invisible to the sweep, and
  `verify-version-sync.sh` looked for a hardcoded `0.2.[0-4]` pattern that
  matched none of the seven `0.3.x` fixtures. `scripts/check-version-literals.py`
  now enumerates every semver literal in `tests/`, `examples/`, `README.md` and
  `book/src/` against the live manifest and accepts only the current version or
  an explicit `version-fixture:` annotation; `sync-version.sh` refuses to report
  success over drift and `verify-version-sync.sh` runs the same gate. The seven
  surviving import-payload fixtures are annotated with the reason they stay at
  `0.3.2`/`0.3.5`.
- **Release truth (`release.yml`, #967/#969/#974/#955)**: `verify-release`
  asserted one crate out of nine, two npm versions without reading provenance,
  and the GitHub release's existence rather than its assets. It now enumerates
  all nine crates.io versions (using the real 1/2/3/4+ sparse-index path rules),
  checks both npm packages' `.dist.attestations.provenance` through the
  abbreviated packument (the full packument does not serve the field), and
  asserts the seven expected release assets against the same matrix output that
  drives `build-cli-matrix`. A missing asset is named individually. Publishing
  aborts on the first 401/403 instead of repeating a dead credential per crate;
  the `GET /api/v1/me` probe #967 added ahead of that loop was removed by
  ADR-0104 — crates.io serves the route behind `AuthCheck::only_cookie()`, so no
  token, live or revoked, can return the 200 the step demanded, and its own
  fixture had been stubbing that response. The
  `|| npm publish` retry is gone, so a failed attested publish is red. A
  `no-verdict` job and `release-verdict.sh` distinguish published /
  nothing-to-do / not-a-release / partial for the run summary, so a run whose
  CI trigger failed can no longer read as a green release that published
  nothing.

### Changed
- **CI tooling (`scripts/pr-triage.sh`, #993)**: the read-only triage helper
  called `gh pr checks` twice per PR and counted the literal text
  `pass`/`fail`/`pending`, so a failed, rate-limited, empty or unauthenticated
  query could print `✅ all pass`; skipped checks counted as nothing and the two
  calls could observe different heads. It now makes one structured
  `--json name,state,link` request per PR, captures the exit status/stderr
  separately, classifies pending/queued, failure/error/timed-out/action-required,
  cancelled, skipped/neutral and unknown states explicitly, re-reads the head SHA
  and rejects a stale verdict, and offers `--json` plus `--strict`. `BLOCKED`,
  `UNKNOWN`, `STALE` and `NO_VERDICT` can never be rendered as green; a `PASS` is
  labelled "check inventory only" because required contexts remain the merge gate.
- **CI mutation gate (`#951`, `#952`, `#959`)**: the required `mutation-test`
  job no longer runs the whole in-diff sweep on one runner. A `mutation-shard`
  matrix runs eight disjoint slices under a 45-minute ceiling and
  uploads its outcomes; the job that keeps the literal required name
  `mutation-test` downloads them and scores the **union**
  (`sum(caught) / (sum(total) - sum(unviable))`), never an average of per-shard
  percentages. Timeout budgets are enforced over the union, and a missing
  `shard-complete`/`no-mutants` marker fails closed instead of certifying a
  partial run. The 75% draft threshold is gone: one 85% bar applies to every
  run, because the ruleset reads the check conclusion, not the threshold that
  produced it. `MUTANTS_SHARD` stays 1-based because the completeness markers and
  the aggregator's `1..N` coverage check are, while cargo-mutants numbers shards
  `0..N-1` and rejects `k == N`: `scripts/mutation_test.sh` translates at the call
  site, because passing `i/8` through verbatim leaves shard 0's mutants in no job
  that runs and fails the eighth. The persistence-latency `cfg(wasm32)` clock pairs moved to
  `src/clock.rs` (`Clock::now`/`elapsed_ms`), so the subtraction compiles on
  native instead of producing unkillable MISSED mutants; the four exclusion
  regexes that suppressed them were removed. A diff-scoped sensor
  (`check_cfg_mutants.py`) rejects a new same-file native/wasm declaration pair.
- **CI mutation gate (`#1006`)**: a package whose code sits behind its *own*
  features is now scored in an arm of its own with those features on
  (`MUTATION_FEATURE_ARMS`: `csm-chaos`, `csm-core-lib`, `--all-features`), because
  the flat `crates` arm carried no features and cargo-mutants cannot scope
  `--all-features` to one package inside a multi-package selection. Those modules
  were listed, built without, passed every test, and reported **MISSED forever**:
  measured on the #998 diff with cargo-mutants 27.1.0, `-p csm-chaos` scored
  12 caught / 3 MISSED while `-p csm-chaos --all-features` scores 14 caught /
  0 MISSED, and `-p csm-core-lib` scored 3 MISSED against `--all-features` 2 caught /
  2 MISSED. `--all-features` rather than the single gating feature because
  `--features experimental-voronoi-lsh` alone leaves `csm-chaos` `no_std` and its
  own unit tests then fail to compile on `vec!` — the same `--all-features` the
  crate's CI test step already uses (`ci.yml:373`). An arm whose package the diff
  does not touch still lists 0 mutants and is skipped, so no PR pays a build for
  code it did not change. The feature arms also made the *test* command
  arm-agnostic (`--lib`, no `-p` union): with the union still in place,
  `--all-features` activated all four packages inside one baseline test command and
  both feature arms died at `*** result: Timeout` (exit 4, "cargo test failed in an
  unmutated tree"), scoring the run 64%. The report's `- Preflight:` line is now built in
  `ARM_NAMES` order: `${ARM_COUNTS[*]}` walks a hash map, so with three arms it
  printed `root crates feat-csm-core-lib = 0 1 0` over real counts of `1 0 0` and
  pointed a reader at the wrong arm. `scripts/test-mutation-arms.sh` pins the
  command shape (a feature flag never meets a package that does not own it — the
  #977 failure from the other side). Measured end to end on the #998 diff: the
  gate now sees 19 mutants and scores 100.0000% (16 caught, 3 unviable, 0 missed)
  where the same diff reported 66.67% with 6 MISSED.
- **Release pipeline (`release.yml`, new `auto-release.yml`, new
  `scripts/release-derive.sh`)**: ported do-harness's release architecture.
  `release.yml` is now triggered by a `v*` tag push (or a tagged
  `workflow_dispatch`, which is the idempotent recovery path; an untagged
  dispatch is a build-only dry run) and never creates the tag itself — its
  `validate` resolves the tagged commit, asserts the tag equals the root
  `[package].version`, requires the newest `CI` and `Pre-Release Gate` runs for
  that exact commit to be `completed/success` (bounded 30-minute poll,
  fail-closed, refusal names the blocking gate jobs), and then drives the
  build matrix (`--locked` builds, smoke tests, build-provenance attestations),
  an idempotent GitHub Release with `SHA256SUMS`, the existing
  `trigger-crates-io-publish` → `publish-crates.yml` dispatch (ADR-0104
  unchanged), the npm publishes, `verify-release`, and a new
  `verify-windows-npm` smoke of `@d-o-hub/csm`. The retired
  `workflow_run`-triggered tag creation and its `no-verdict` job are gone.
  `auto-release.yml` automates the bump: after green CI on a `main` push it
  derives the SemVer bump from conventional commits since the last tag
  (`scripts/release-derive.sh`: threshold of 3 release-worthy commits,
  rename-hold semantics), opens or refreshes a `release/vX.Y.Z` PR seeded via
  `sync-version.sh` + changelog, retires superseded proposals, and — after a
  maintainer merges — `ship` tags the verified `main` tip and dispatches
  `release.yml` (a GITHUB_TOKEN tag push does not trigger tag-push workflows).
  A GITHUB_TOKEN-pushed release PR needs its checks triggered by hand
  (`gh workflow run ci.yml -f ref=release/vX.Y.Z`) and is merged by a
  maintainer.

## [0.3.9] - 2026-10-30

### Added
- **Binary export (`chaotic_semantic_memory`, ADR-0100)**: new public binary snapshots are written with the maintained Postcard codec behind an explicit envelope (`CSMBIN01`, format version 1, codec id 2) instead of bincode 1.x (unmaintained, RUSTSEC-2025-0141). The envelope is produced identically by the native file API, the namespace byte API, and the WASM `exportToBytes` binding, and the writer streams through a size-limited writer, so a snapshot can never grow past the 100 MiB import limit before the check. The reader still accepts the historical version-1 fixed-int bincode envelope and both un-enveloped legacy bincode payloads, so existing exports keep loading; bincode remains only for those legacy readers and for internal ANN snapshot storage.
- **CLI/MCP (`csm`)**: `--ttl-cleanup-interval <SECONDS>` on `csm watch` and `csm mcp serve`, the config surface for the ADR-0099 background TTL reaper. Before it, both long-running commands built the framework through `create_framework` with the default `TtlConfig` (`cleanup_interval_seconds == 0`), so `spawn_cleanup_task` returned immediately and no long-running process ever reaped expired concepts — expiry was only filtered at probe time, and `shutdown()` had nothing to stop. The default is `0` (reaper off), so nothing starts deleting rows silently; a nonzero value is threaded through `create_framework_advanced` (new `ttl_cleanup_interval_seconds` parameter, plus `create_framework_with_ttl`) and through `McpConfig::ttl_cleanup_interval` into `McpHandler::with_ttl_cleanup_interval`, and reaches the existing `with_ttl_config` builder. One-shot commands are unchanged: the three framework wrappers pass `0`. `src/cli/args.rs` reached the 500-LOC gate, so the tail subcommand structs moved to `src/cli/args_commands.rs` and `WatchArgs`/`McpServeArgs` now flatten a shared `TtlCleanupArgs`. Documented in `book/src/ttl.md`.
- **Breaking (`cli`, `mcp`)**: four public shapes gain a field or parameter — `create_framework_advanced` takes `ttl_cleanup_interval_seconds`, `run_watch` takes `ttl_cleanup_interval_seconds`, `McpConfig` has a `ttl_cleanup_interval` field (constructed exhaustively, so `tests/mcp_integration.rs` and `tests/mcp_sse_integration.rs` had to be updated), and `WatchArgs`/`McpServeArgs` now nest a `TtlCleanupArgs` group. In-repo callers are all updated; the three ordinary framework wrappers pass `0`, so one-shot command behaviour is unchanged.

### Changed
- **Breaking (`mcp`, ADR-0101)**: the MCP transport variant `Transport::Sse` is renamed to `Transport::StreamableHttp`; the old name is not kept as an alias. The server now speaks the current stateless Streamable HTTP protocol (including `server/discover`) and keeps rmcp's session manager only for negotiated legacy protocol versions, so the deprecated HTTP+SSE label is gone from the public API and from `csm mcp serve --transport`. The HTTP arm requires a bearer token for any non-loopback bind, enforces an explicit Host allow-list and Origin validation, and compares the token in constant time; stdio is unchanged and needs no token.
- **OTLP (`observability`, ADR-0102)**: the gRPC exporter now uses a bounded batch span processor instead of the synchronous simple processor, so a slow collector no longer adds its latency to request handling. `OtlpBatchConfig` makes the queue size, export batch size, scheduled delay, per-request export timeout, and provider shutdown timeout explicit; `OtlpGuard::force_flush` and `OtlpGuard::shutdown` report their failures instead of discarding them, and `Drop` logs rather than swallows them. The export timeout is bound on the exporter's gRPC channel, because the SDK exposes `BatchConfigBuilder::with_max_export_timeout` only behind its experimental async-runtime processor.
- **Import/replace (`chaotic_semantic_memory`)**: a replacement import now validates the whole payload — concepts *and* associations, including their endpoints — before it changes memory or a single durable row, and an association pointing at a missing concept rejects the entire replacement instead of being skipped. Restores rebuild derived ANN state from the authoritative rows and drop revision-scoped absence-cache entries, so a restored namespace cannot serve a stale negative.
- **Retrieval (`csm-retrieval`)**: framework, CLI, MCP, and WASM text search now share the BM25 implementation owner and index path; the CLI reuses the index rather than rebuilding it per query, indexes full document text rather than truncating at 200 characters, and preserves the stable concept ID in JSON results.
- **GraphRAG (`csm-retrieval`)**: the root facade now re-exports the single owner implementation, and public GraphRAG weights reject NaN, infinity, and out-of-range values with `InvalidInput`.
- **Prometheus (`observability`)**: the `/metrics` endpoint adds low-cardinality counters for JSON/binary import failures, ANN snapshot rebuild reasons, absence-cache outcomes, TTL purge results/counts, and persistence reconciliation; labels come from internal fixed values, not user input.
- **Security (supply chain, #946)**: four `zstd`-family advisories disclosed 2026-10-16 are
  **ignored, not fixed** — `RUSTSEC-2026-0391` (`zstd` 0.13.3), `RUSTSEC-2026-0398` and
  `RUSTSEC-2026-0403` (`zstd-safe` 7.2.4), and `RUSTSEC-2026-0410` (`zstd-sys`, a wasm32-only
  allocator shim). They are unreachable here: `zstd 0.13.3` enters the
  graph only through `tantivy-sstable 0.3.0` (`Cargo.lock:5547`), and a workspace-wide grep for
  `with_context`, `seekable`, `decompress_stream` and `advanced_decompress` over `src` and
  `crates` returns **0** call sites — the compressed paths the advisories describe are never
  reached — while `zstd-sys` is absent from the `csm-wasm` dependency tree. Both RustSec policy files carry the
  same four IDs with those reasons (`.cargo/audit.toml`, `deny.toml`), and
  `scripts/check-audit-ignore-parity.sh` fails if the two lists diverge. A release therefore
  ships with known-unresolved-but-unused `zstd` entries: they clear when `tantivy-sstable` moves
  to `zstd >= 0.14.3`, not here.
- **CI tooling**: `scripts/SCRIPT_CATALOG.md` is generated and drift-gated; `actionlint` is required and fail-closed, while optional ShellCheck is explicit about not being a pass. `scripts/validate-low-memory.sh` documents a bounded local path without substituting for required gates.
- **Release gate (ADR-0042)**: the Pre-Release Gate is a publication blocker for the exact release SHA. `release.yml` resolves the CI run's `head_sha`, checks it out, and refuses to tag or publish until both the CI run and the `pre-release-gate.yml` run for that same SHA are `completed/success`; a manual dispatch and a `recover` run resolve their target SHA and pass the same check. `dist.yml` is dispatch-only and no longer publishes: a tag created inside `release.yml` carries `GITHUB_TOKEN`, which does not fire a tag-push workflow, so platform CLI binaries are built by an explicit `gh workflow run dist.yml`. A main push without a bounded PR diff is explicitly “mutation not run,” never a green mutation score.
- **CI (`workspace`, #905)**: bare `cargo clippy --all-targets --all-features` / `cargo test` at the repo root selected the **root package only** — the root manifest is both a package and a workspace, and with no `default-members` its `workspace_default_members` is that one package — so no `crates/*` member was compiled, linted or tested by the `lint` job, and two real `missing_const_for_fn` findings in `crates/csm-persistence/src/persistence_wasm.rs` (`query_count`, `reset_query_count`) sat behind a green job. `[workspace] default-members` now lists every member; the two findings are fixed; the wasm check in `scripts/validate.sh` is package-scoped (`cargo check --target wasm32-unknown-unknown -p csm-wasm`, the command the CI wasm job runs) because the bare form now selects the whole workspace and dies on tokio's wasm feature gate (`Only features sync,macros,io-util,rt,time are supported on wasm`). `scripts/ci-workspace-crate-matrix.sh` gained enforcement 5: a member present in `members` but absent from `default-members` is an error, so the hand-kept copy cannot rot back into the same blind spot; fixtures 17/18 prove the failure and fail-closed directions, and the gate reports `all 12 workspace member(s) are default members` on every run.
- **Retrieval (`csm-memory`)**: bucketed candidate generation no longer loses recall as the corpus grows. The probe width now scales with N (`effective_bucket_probe_width`; the configured `bucket_probe_width` is a floor), candidates within one masked bit of the query bucket are accepted, and a probe that exceeds `max_candidates × 2` returns nothing so the caller performs the exact scan — previously the oversized bucket was truncated by index order, which measured recall@10 **0.016** at 200 k with the default floor 2. Measured after the fix: at floor 8, 570 candidates / recall **0.832** / 249 µs at 10 k (exact scan 558 µs); at 50 k and 200 k the probe declines and the exact scan answers (recall 1.000). Sweep evidence in `plans/evidence/scale_release_2026_09_21/bucket_sweep/`.
- **Evidence (Tier 3, ADR-0095)**: `plans/REFERENCE_RUNNER.md` names the reference profile (`csm-ref-01`) and the rules for publishing numbers; `scripts/bench-baseline.sh` records `plans/evidence/bench/canonical.json` (88 Criterion benchmarks with median **and confidence interval**, commit, toolchain, CPU) and compares against it, failing only when a delta exceeds the tolerance *and* the intervals do not overlap (`--advisory` for laptop runs; `pre-release-validate.sh` now uses this instead of the `--baseline main` that could never resolve); `scripts/wasm-evidence.sh` records the npm package bytes, SHA-256s and the Node smoke transcript in `plans/evidence/wasm_<date>/`; release-scale artifacts land in `plans/evidence/scale_release_2026_09_21/`. Flag `benchmarks_prove_performance` -> true.
- **Retrieval (`csm-memory`)**: the release-scale evidence found bucketed candidate recall@10 collapsing with corpus size (0.604 at 10k → 0.208 at 200k) because `bucket_probe_width` is fixed; queued as `fix_bucketed_candidate_recall_at_scale`. HNSW recall at fixed `ef_search` also falls (0.908 → 0.800 by 200k) and is documented in the artifact.
- **WASM artifact parity**: CI built `--dev --target nodejs` (4 077 828 B) while `release.yml` published `--release --target web` with wasm-opt (656 657 B) — a 6.2x divergence, and `scripts/wasm_size_gate.sh` guarded a third artifact (a raw `cargo build` output, 1 133 971 B) that nobody ships. All four consumers (CI, release, size gate, TS-freshness) now go through `scripts/build-wasm.sh <dev-nodejs|dev-web|release-web>`; CI builds and smoke-tests the release/web package it publishes, uploads it as an artifact, and the size gate measures an existing package directory (`release-web` output) or builds one, threshold re-based to 800 000 B from the measured 656 657 B, and `scripts/validate.sh` only runs it where wasm-pack exists (the CI wasm job passes the package it just built). `wasm/test.js` can now load either target (it hands the wasm bytes to the web glue's init, since Node's `fetch` rejects `file://`).
- **Dedup (`csm-core-lib`)**: `maps::neural_circuit` is now a re-export of the `csm-chaos` owner instead of a second, unreachable copy of the same map (the `experimental-neural-circuit` feature was enabled by nobody in the workspace). The feature forwards to `csm-chaos/experimental-neural-circuit` and keeps the previous serde capability via `csm-chaos/serde`; trajectories come from the owner's `libm::tanh` implementation.
- **Dedup (`csm-memory`)**: `singularity_types::ConceptBuilder` is deleted rather than kept as a second, generic copy of the `concept_builder` owner. The copy — not the owner — is what `src/framework.rs`, `src/framework_ttl.rs` and `src/framework_ops.rs` bound, which is how an unclamped `now + ttl` expiry stayed live on every production path while the owner already clamped to `MAX_TTL_SECONDS_LIMIT`; PR #806 clamped the copy in place, fixing the bug but leaving the duplication that caused it. Every internal and public import now resolves to the single owner. The public paths `csm_memory::ConceptBuilder`, `csm_memory::singularity::ConceptBuilder`, `chaotic_semantic_memory::ConceptBuilder` and `chaotic_semantic_memory::prelude::ConceptBuilder` still resolve (`pub use crate::concept_builder::ConceptBuilder` in `crates/csm-memory/src/singularity.rs`), and `build()` output is unchanged because the copy's `H` parameter was never used at a non-default type. **Breaking (`csm-memory`)**: the removed copy derived `Clone` and the owner derives only `Debug`, so a caller that cloned a `singularity::ConceptBuilder` must now build the `Concept` and share that. Zero in-repo call sites did (grep plus the compiler, since the owner never had the impl), which is why the version stays 0.3.x; the path itself does not move. `with_metadata` also changes shape: it now takes `impl Serialize` and captures a serialization failure into the `Result` returned by `build()` (the copy took `impl Into<serde_json::Value>` and could not fail) — ADR-0012 behaviour, now applied on every path, and source-compatible for callers already passing a `Value`. The copy's TTL-clamp test is deleted, not migrated: `concept_builder.rs` already covers it. `book/src/ttl.md` points at the owner path.
- **Tests**: removed 24 test bodies that were byte-identical duplicates of owner-crate tests (12 in `src/embedding/mod.rs`, 6 in `src/persistence_wasm.rs` — a wasm32-only module whose test module could not even compile, 3 in `crates/csm-core-lib/src/maps/neural_circuit.rs`, and one each in `src/lib.rs`, `src/export_payload/export_payload_tests.rs`, `src/wasm_ext_tests.rs`), plus an empty test module in `src/wasm_graph_rag.rs`. Root facade test attributes 196 → 175, owner crates 299 → 296, workspace total 1053 → 1029.
- **Fix (`csm-embedding`)**: the env-mutating provider tests now serialize `std::env` through a `static ENV_TEST_LOCK`, matching the root copies; the crate still carried the racy pattern (and a "single-threaded test" SAFETY comment) that PR #700 fixed only in the facade.
- **Coverage methodology (ADR-0095)**: `scripts/update-coverage.sh` (a test-LOC/source-LOC ratio that ignored `crates/` and rewrote README rows that no longer exist) is replaced by `scripts/coverage-report.sh` — `inventory` reports unique compiled behavior per layer, `llvm-cov` reports line and branch coverage for the workspace.
- **Docs (`book`, `docs/architecture/context.yaml`)**: the recorded `< 12 MB for 10M concepts` target is no longer marked passing. The 2026-09-17 scale evidence measures 4 691 B RSS and 2 850 B persisted per concept (held-out error 0.29 % / 0.06 % at 100 k), so the 10 M projection is 43.7 GB / 26.5 GB; the 12 MB figure describes the unimplemented ADR-0024 phase-2 product quantization. `tests/performance_targets.rs` now measures the footprint instead of asserting the design's arithmetic.
- **Perf (`csm-memory`)**: `generate_graph_candidates` BFS borrows `&str` instead of cloning every candidate `String` — ~8% faster end-to-end on a 500-node association graph (same-machine criterion, PR #598). New `benches/graph_candidates_benchmark.rs` provides the A/B evidence.
- **CI**: `benchmark-graph-candidates` job runs the graph-candidates criterion bench with a documented regression ceiling on `benches/**`, `csm-memory`, and workflow changes.
- **Perf (`csm-core-lib`)**: `BHVec10240::hamming` now dispatches directly over the packed `[u64; 160]` words (AVX2 / NEON / unrolled scalar fallback), removing the two `to_hvec()` layout conversions from the hot path — ~2.6–2.75× faster same-machine (PR #597).
- **CI**: `test-core-arm64` job runs the `csm-core-lib` suite on a native `ubuntu-24.04-arm` runner so the NEON SIMD kernels are executed in CI, not only cross-compiled (PR #599).
- **Breaking (`csm-memory`)**: `Singularity::prune_decayed_associations` now returns `Result<usize>` (was `usize`) and rejects non-finite or out-of-range thresholds with `MemoryError::InvalidInput` naming `threshold`. Prefer handling the `Result` at call sites (PR #609).
- **Breaking (`chaotic_semantic_memory`)**: `Persistence` is now re-exported from `csm-persistence`; the concept/version read methods are generic over `Hypervector`, so `load_concept`, `load_all_concepts`, `get_version_scoped`, `list_versions_scoped` need an explicit `::<HVec10240>` where the surrounding code does not constrain the vector type. Wire formats (JSON, bincode), the schema ladder, wasm behavior and `--no-default-features` behavior are unchanged.
- **Breaking (`mcp`)**: `McpHandler::clone` is no longer implemented; share the handler through `Arc` instead. An earlier `Clone` for `McpHandler` reset the `OnceCell`, so every SSE session built its own framework *and* its own cleanup task, none of which was ever awaited.
- **CI (`scripts/check-goap-queue-issues.sh`, #851)**: the GOAP action queue is now reconciled against the GitHub tracker and against `plans/GOAP_STATE.md` on every `scripts/validate.sh` run. `plans/ACTIONS.md` and `plans/GOAP_STATE.md` had generators and mutators but no checker, so the two records of one fact drifted whenever a PR landed: `Fixes #824` auto-closed the issue while `cover_sigterm_in_server_shutdown` stayed queued with `status: in_progress` on the very commit that fixed it, and `git show 2f26214:src/shutdown.rs | grep -c sigterm` returned 3. Measured per commit, four landed fixes left their entries alive (`87fa734`, `f235874`, `2f26214`, `6ec3cf6` all still report 10 actions) before one branch happened to remove three of them at `77bd5f0`. The gate errors on STALE (queued action whose issue is CLOSED), UNQUEUED (open `GOAP:` issue with no entry), UNDECLARED (entry with no `github_issue:`), and on state-file self-inconsistency: `action_last_completed` other than exactly once, `queued_actions_count` disagreeing with the queue, an `action_last_completed` naming a still-queued action, or a queued action advertising an effect the state file already reports `true`. It makes exactly one `gh issue list --state all` call — deliberately no `gh auth status` probe in front of it, because a probe is a second way to conclude "tracker unreachable" on a runner whose token answers the real query fine — and prints `SKIP — NOT A PASS` when `gh` is missing, when that call fails, or when it returns rc=0 with something that is not a JSON array, while the tracker-independent checks still run. The CI `lint` job supplies what the skip needs: `permissions: {contents: read, issues: read}` on the job and `GITHUB_TOKEN` plus `CSM_GOAP_QUEUE_REQUIRED=true` on the `validate.sh` step, which makes an unreachable tracker fatal there instead of a permanent skip. New tooling only — no behaviour of the crate changes.

### Fixed
- **Durable-or-unchanged mutations (`chaotic_semantic_memory`)**: a public mutation that fails to persist no longer leaves the in-memory state half-applied. Concept injection, deletion, batch injection, association, reinforcement, pruning, and metadata updates commit to the durable rows first and only then touch memory, and a persistence failure leaves both the live framework and a fresh reload at the pre-mutation state. A namespace revision advances exactly once per durable graph mutation, and a failed `associate_many` applies no prefix of its batch.
- **TTL purge (`chaotic_semantic_memory`)**: purging expired concepts now removes their durable rows and their associations as well as the in-memory entries, so a reload cannot resurrect expired data, and a cold namespace export carries the namespace's graph edges instead of concepts alone.
- **Server lifecycle (ADR-0099, SIGTERM)**: #821 gave the SSE transport an exit path and disclosed that the exit was SIGINT-only; measuring that against the binary showed `csm mcp serve` exits **0** on SIGINT and **143** (128+15, default disposition) on SIGTERM. A service manager stops a service with SIGTERM (`systemctl stop`, `docker stop`), so the deterministic cleanup stop ADR-0099 promises was still not reached in the deployment shape the ADR exists for. Both signals now resolve one shared primitive (`src/shutdown.rs`, `operator_shutdown()`), used by `serve` in place of `ctrl_c_shutdown` and by `run_watch` in place of its raw `tokio::signal::ctrl_c()`, so a long-running command can no longer wire half of them; the non-unix build keeps the SIGINT-only arm, and the `signal` tokio feature was already enabled in the non-wasm target table (`Cargo.toml:202`), so no new dependency or feature gate was needed. Each arm still parks on `std::future::pending()` when a handler cannot be installed — a failed install is not a shutdown request. Asserted on the real binary (`tests/cli_shutdown_signal.rs`) because the exit status is the only thing that distinguishes "handler installed" from "handler written but never registered": the existing `src/mcp/server_tests.rs` resolves a *synthetic* future to prove the plumbing and stayed green while SIGTERM was absent from the process entirely. Deleting the SIGTERM arm turns the new test red with `signal: Some(15)`, which is what makes it evidence rather than an echo.
- **Docs CI**: `scripts/validate.sh` now runs `cargo doc --no-deps --all-features` with `RUSTDOCFLAGS="-D warnings"`, mirroring the `GitHub Pages` job — which inherits `CARGO_BUILD_WARNINGS=deny` from `actions-rust-lang/setup-rust-toolchain` — so a rustdoc warning fails a PR instead of silently stopping the docs site. Six `unresolved link to ':model'` warnings from one `src/cli/args.rs` doc comment (the `'fastembed[:model]'` list, which rustdoc parses as an intra-doc link) failed four consecutive main pushes (`34751139063`, `35274354770`, `35614812503`, `37126532546`) while every required check stayed green; the text now reads `'fastembed', 'openai' or 'voyage' (each accepts an optional ':model' suffix)` and `csm query --help` renders it unchanged in shape.
- **CI (mutation coverage)**: the fast `cargo-mutants` profile now passes `--features chaotic_semantic_memory/mcp`, and the CI job pre-warms that build before running. `mcp` is not in the crate's `default` set (`default = ["cli", "persistence", "parallel"]`) and both `chaotic_semantic_memory::mcp` (`src/lib.rs:57`) and `crate::cli::mcp` (`src/cli/mod.rs:6`) are `#[cfg(feature = "mcp")]`, so this PR's first head scored **25 %** (`run 37131481411`, head `c47d676`: `total=9 caught=1 missed=3 unviable=5`) with the MISSED list containing `src/cli/mcp.rs:42` **twice** — a score statement that reads as "the tests failed to kill it" when the job never compiled the line. With the feature enabled both `serve_ttl_interval` mutants flip `MISSED → CAUGHT` (killed by the `45` assertion in the same module); the third, `src/cli/commands/inject.rs:18: replace run_inject -> Result<()> with Ok(())`, is an entry-point body no `--lib` test reaches and is excluded as a class next to the existing `run_query`/`run_watch` exclusions, with its real coverage named rather than implied (`csm inject` statuses live in `tests/cli_integration.rs` — the integration profile this job deliberately skips). Enabling a feature costs build time, and the bound has to follow: CI measured 52–54 s per mutant build without it, while a target that has never linked `rmcp`/`axum`/`tower` put the base build at 183 s and individual mutants at 145–208 s — over the profile's 150 s bound, which turned a killable diff into a 0 % `TIMEOUT` score. Both halves are fixed: `--build-timeout 150 → 420` (a pathological mutant still cannot eat the job's 45-minute budget) plus a `Warm the mcp feature build` step in `ci.yml`, after which a one-file rebuild re-measured **39 s** locally. `src/mcp/**` stays outside this job via the pre-existing `--exclude "src/mcp/*"` and `--exclude-re "mcp::"`/`"McpHandler::"`, so the module has no mutation baseline at all. Reviewing what that exclusion hides found a defect rather than a coverage gap: the ADR-0099 hop inside `serve` (`src/mcp/server.rs:98` → `McpHandler::shutdown`) is reachable on the `Stdio` transport only — on `Sse`, `run_sse_server` awaits `axum::serve(listener, app)` with no `with_graceful_shutdown`, and axum 0.7.9's `Serve::into_future` loops forever (`serve.rs:205-240`; `tcp_accept` never yields `Err`, `:474-496`), so `serve` never returns and the line never executes. No test could have caught that: the only test calling `serve` (`tests/mcp_sse_integration.rs:17`) `abort()`s the task at `:112` instead of awaiting it. The *callee* is covered (`src/mcp/tools_tests.rs:231`). Queued as `mutation_baseline_the_feature_gated_mcp_module`, with `give_the_sse_transport_an_exit_path` in front of it.
- **Server lifecycle (ADR-0099)**: the MCP server and `csm watch` now stop the shared TTL cleanup task deterministically on exit instead of relying on `Drop`. `csm watch` handles Ctrl+C (previously the default SIGINT disposition killed the process without flushing the buffered writer); `mcp::serve` shuts the handler's framework down after the transport ends, and MCP SSE sessions now share one framework. **Corrected while #817 reviewed its own exclusion comments**: that hop runs on the `Stdio` transport only — under `Sse`, `run_sse_server` awaits `axum::serve(listener, app)` with no `with_graceful_shutdown`, and axum 0.7.9's `Serve::into_future` accepts forever (`serve.rs:205-240`, `tcp_accept` never returns `Err`), so `serve` does not return and the shutdown line is unreachable. `csm mcp serve --transport sse` therefore still relies on `Drop`/process death; queued as `give_the_sse_transport_an_exit_path`.
- **Server lifecycle (ADR-0099, SSE transport)**: `csm mcp serve --transport sse` never returned, so the shutdown hop #813 added (`McpHandler::shutdown()` after the transport resolves) was **unreachable** on that transport and the reaper was stopped by `Drop` at best. `run_sse_server` awaited `axum::serve(listener, app)` with no `with_graceful_shutdown`, and axum 0.7.9's `Serve::into_future` is an unbounded accept loop whose `tcp_accept` reports failures as `Option` — connection errors skipped, anything else logged and retried after a sleep — so it never yields the `Err` a caller could observe and no transport event can end it. Found while writing the mutation-exclusion comment for that very line, not by a test: the only test that reached `serve` on SSE `abort()`ed the task, which observes nothing after the awaited transport. `serve` now delegates to a new `mcp::serve_with_shutdown(config, signal)` and is exactly `serve_with_shutdown(config, ctrl_c_shutdown())`, so production and embedders share one mechanism and the signal is not a test seam; `ctrl_c_shutdown` parks (`std::future::pending()`) when the SIGINT handler cannot be installed, because that error must not read as "shutdown requested" and exit the server the instant it starts. Stdio is untouched — rmcp's `Waiting::waiting` already resolves on stdin EOF — and the signal deliberately drives only the SSE arm rather than racing two exit paths nobody asked to change. Public API is additive (new `mcp::serve_with_shutdown`); no shape changes. `tests/mcp_sse_integration.rs` now signals and **awaits** the server instead of aborting it, and `src/mcp/server_tests.rs` asserts the cleanup task's handle slot is empty after the exit — the effect, not the config echo.
- **Persistence (`csm-persistence`)**: concurrent local writes no longer fail with `database is locked`. Every local connection now sets `PRAGMA busy_timeout = 5000` and the idempotent write paths (`save_concept`, `save_concepts`, `save_association`) retry a transient lock error up to 5 times with a bounded 2–32 ms backoff, so the ADR-0095 requirement for bounded retries/timeouts is met. Measured before/after on the same workload (8 writers × 25 round-trips): error rate 90 % → 0 %, with the evidence in `plans/evidence/scale_2026_09_17/`.
- **Security**: `ChaoticSemanticFramework::prune_decayed_associations` validates `threshold` (finite, `[0.0, 1.0]`) before pruning — a `NaN` threshold previously pruned **all** associations silently (PR #607).
- **Security (`csm-memory`, wasm)**: Crate-level `Singularity::prune_decayed_associations` and the wasm `neighbors(min_strength)` binding reject `NaN`/out-of-range inputs instead of silently mass-pruning associations or returning empty neighbor sets (PR #609).

## [0.3.8] - 2026-07-28

### Added
- **HARNESS.md**: Agent sensor map, feedforward/feedback loops, and self-correction protocol for HDC/reservoir development.
- **CI**: `Fuzz Workspace Build` job compiles all fuzz targets (`cargo check --manifest-path fuzz/Cargo.toml --all-targets --locked`).
- **CI / validate**: Fail-closed skill format gate (`scripts/validate-skill-format.sh`) in lint job, `validate.sh`, and pre-commit.
- **ANN**: `validate_index_backend` at framework build; invalid HNSW/LSH configs return `MemoryError::InvalidInput` instead of panicking.

### Changed
- **Breaking (`csm-memory`)**: `Singularity::get_namespace_mut` now returns `Result<&mut NamespaceState<H>>` (was `&mut NamespaceState<H>`). Prefer `ensure_namespace`; invalid ANN backends propagate as `InvalidInput`. Migration: add `?` / handle `Result` at call sites.
- **Release skill**: Slimmed to ≤250 LOC; documents protected-main branch→PR→CI→merge and `release.yml` as sole routine tag owner.

### Fixed
- **Fuzz**: `persistence_save_concept` target updated for current `Concept` / `save_concept(ns, …)` API; unique temp DBs via `tempfile`.
- **Security (csm-duckdb)**: Remove redundant SQL-escape in `export_parquet.rs` and `ingest_libsql.rs`; `validate_analytics_path` already rejects quote characters, making the extra `replace("'", "''")` unreachable dead code.
- **Security (deps)**: Update `time` from 0.3.45 to 0.3.47 to fix RUSTSEC-2026-0009 (DoS via stack exhaustion, CVSS 6.8). Transitive via `tantivy → csm-retrieval`.
- **CI (Pre-Release Gate)**: Fix `cargo install cargo-audit` failure on rustc 1.88.0 by adding `--locked`; fix `planning-state-check` grep off-by-one (blank line after `## Status` heading).

## [0.3.7] - 2026-06-27

### Fixed
- **Security**: Resolve SonarCloud path traversal warnings in `scripts/normalize_llms.py` and `scripts/yaml-to-drawio.py` by validating file paths stay within the project directory (pythonsecurity:S8707).
- **CI (Release workflow)**: Fix `cargo publish --dry-run` failure caused by workspace crates (`csm-core`, `csm-embedding`, etc.) not being published to crates.io. Use `--no-verify` for dry-run validation and publish workspace crates in dependency order before the main crate.

## [0.3.6] - 2026-05-20

### Added
- **MCP Server**: Implemented Model Context Protocol (MCP) server support with stdio transport, providing 12 tool and 3 resource handlers for LLM integration (ADR-0067).
- **DuckDB Companion Crate**: Added workspace member crate `csm-duckdb` providing parquet export, analytical queries, and a `csm-analytics` tool (ADR-0079 to ADR-0082).
- **CLI**: Reached 100% feature-parity with the framework API across all 22 commands, locked with a new `cli_parity` smoke test suite (ADR-0066).
- **Events**: Pluggable memory event subscriptions in the framework using the CloudEvents specification.

### Changed
- **Hyperdim**: Refactored Bit-Sliced Hypervector Bundling with target-specific SIMD optimization blocks (AVX2/NEON) and a clean fallback path.

### Fixed
- **CLI / MCP**: Fixed stdout tracing corruption issues, refactored MCP subcommands to a modular structure under `src/cli/mcp.rs`, and resolved a compilation warning.

## [0.3.5] - 2026-04-28

### Fixed
- **Reservoir**: Prevent panic on unsanitized `chaos_strength` and enforce bounds (#126).
- **CI (Release workflow)**: `wait-for-ci` guardrail now grants `actions: read`
  (scoped to the job), surfaces `gh run list` errors, and tolerates empty/null
  responses. Resolves 600 s timeouts that failed every push to `main` since v0.3.4.
- **CI (GitHub Pages)**: Placeholder fallback heredoc replaced with a `printf`
  array; the previous indented heredoc broke both bash and YAML block-scalar
  parsing on `book/**` pushes.
- **Docs**: Corrected stale npm package URL in release-management skill
  (`@d-o-hub/chaotic_semantic_memory`, `@d-o-hub/csm`) per issue #106.

### Performance
- **Retrieval**: Optimize parallel task granularity in BM25 search (#127).

### Internal
- **GOAP state**: Synced 3 stale `queued` actions to `complete`
  (inertial reservoir tests + benches, selectivity-aware retrieval tests).
- **CHANGELOG**: Back-filled `[0.3.3] [YANKED]` entry documenting the yanked
  release (NEON intrinsic build break on macOS arm64).

## [0.3.4] - 2026-04-25

### Fixed

- **Path Hijacking Prevention**: Filter PATH to exclude relative entries (CWE-426)
  when spawning git subprocesses to prevent command injection attacks.
- **CLI Constants**: Use static constants for environment variable names to avoid
  spelling errors (DeepSource RUST-R005).

### Security
- **Input Validation**: Added bounds for reservoir dimensions and history limit to prevent OOM/DoS.
- **Panic Prevention**: Guarded against NaN/negative chaos strength in noise generation.

- **git_local.rs**: Sanitized PATH lookup for git command execution.
- **benchmarks/runner.rs**: Sanitized PATH lookup for commit SHA resolution.

## [0.3.3] - 2026-04-24 [YANKED]

> **Yanked**: this version was tagged from buggy code that broke the macOS arm64
> build (`E0432` from non-existent NEON intrinsics `veorq_u128`/`vld1q_u128`/
> `vst1q_u128`). Use `0.3.4` instead.

### Fixed
- See `0.3.4` for the corrected NEON intrinsic types.

## [0.3.2] - 2026-04-09

### Added

- **Benchmark Harness Metrics**: Added p99 latency percentile, NDCG@k scoring, and
  cross-session query types (Association, MultiSession) for comprehensive evaluation.
- **Configurable Abstain Threshold**: New `--abstain-threshold` CLI parameter for
  tuning retrieval abstention behavior.

### Changed

- **Percentile Indexing**: Floor-based indexing for p50/p95/p99 calculations
  (industry standard: `latencies[(count-1)/2]` for median).
- **NDCG@k Implementation**: Logarithmic discount `1/2^position` for 0-indexed
  ranking, with HashSet O(1) lookup for gold evidence IDs.
- **sysinfo API**: Updated to v0.33 API (`refresh_processes(ProcessesToUpdate::Some(&[pid]), false)`).
- **Storage Bytes Estimation**: Added storage size tracking from sessions.jsonl metadata.
- **Variable Session Generation**: `generate_sessions_with_range()` supports min/max turn counts.

### Fixed

- **Benchmark Tests**: All 19 tests passing with new metric fields (p99_latency_ms, ndcg_at_10).

## [0.3.1] - 2026-04-09

### Added

- **BM25 Parallel Scoring**: Added Rayon `par_iter()` for parallel document scoring
  with cfg gates for non-WASM builds.
- **BM25 Scalability Benchmarks**: New benchmarks for 100, 1000, 10000 document queries.
- **Singularity Scalability Benchmarks**: New benchmarks for 100, 1000, 10000, 50000 concepts.
- **HVec JSON Serialization Tests**: Verify base64 encoding and legacy array format support.

### Changed

- **BM25 Optimization**: Combined PR #64 optimizations with parallel scoring:
  - Pre-calculate constants (k1+1, c1, c2) outside loops
  - Use document indices instead of cloning String IDs during scoring
  - Use `sort_unstable_by` for faster descending score sorting
  - Only clone IDs for top_k results (deferred allocation)
- **Performance Improvements**:
  - `bm25_search_1000`: ~40% faster (3.2ms → 1.9ms)
  - `bm25_search_10000`: ~47% faster (3.9ms → 1.9ms)
  - `reservoir_step_50k`: ~57μs (target: <100μs) ✅
  - `singularity_probe_50000`: ~3.7ms (excellent scalability)

### Fixed

- **CLI Binary Shadowing**: Fixed outdated CLI binary (v0.1.0) shadowing newly installed
  v0.3.0 in PATH priority.
- **Export/Import Roundtrip**: Verified JSON base64 serialization works correctly for
  concept vectors.

## [0.3.0] - 2026-04-08

### Added

- **ADR-0062: Hybrid BM25+HDC Retrieval**: Implemented query-length-dependent
  hybrid scoring for improved short-query recall. BM25 keyword index runs
  parallel with HDC semantic search. Weights shift from 90% keyword for 1-2
  token queries to 80% semantic for 9+ tokens.
- **ADR-0063: Database Table Prefix**: All tables now use `csm_` prefix
  (`csm_concepts`, `csm_associations`, `csm_versions`, `csm_schema_version`,
  `csm_canonical`) for namespace isolation in shared SQLite databases.
- **Semantic Bridge Layer (Issue #52)**: Complete implementation of zero-drift
  semantic generalization overlay:
  - `src/semantic_bridge.rs`: Core types (CanonicalConcept, ScoreBreakdown, MemoryPacket)
  - `src/concept_graph.rs`: In-memory canonical concept graph with token-to-concept index
  - `src/bridge_retrieval.rs`: Pipeline: normalize → recall → expand → rerank
  - `src/bridge_persistence.rs`: Feature-gated persistence for bridge tables
- **BM25 Optimization**: `swap_remove` for document removal (O(N) → O(1)), hoisted
  IDF calculations out of scoring loop (~33% search speedup).

### Changed

- **Encoder tests**: Moved from inline `src/encoder.rs` to standalone
  `tests/encoder_tests.rs` for better organization.
- **ADR-0062 status**: Updated from "Proposed" to "Implemented".
- **Schema migration v5**: Added migration to rename existing tables to
  prefixed versions for backward compatibility.

### Fixed

- **git_local doc test**: Enabled previously ignored doc test after path resolution fix.
- **Cosine similarity SIMD**: Optimized by removing SIMD-to-GPR stall (#58).
- **Concept ID injection**: Fixed medium-severity input validation issue.
- **bucket_probe_width overflow**: Bound to prevent Denial of Service panic.
- **WASM size gate**: Fixed script to check library WASM instead of CLI binary.

## [0.2.9] - 2026-04-06

### Added

- **ADR-0061: Semantic Bridge Layer**: Architecture design for zero-drift semantic
  generalization overlay on HDC memory system. Adds canonical concept graph, 
  bridge retrieval pipeline, and memory packet compiler. Status: Accepted.

### Changed

- **ADR_REGISTRY.md**: Updated ADR status tracking for ADR-0061 (Accepted) and
  ADR-0062 (Hybrid BM25-HDC Retrieval - Implemented).

## [0.2.8] - 2026-04-05

### Fixed

- **npm publish workflow**: Copy prepared package.json with scoped name
  `@d-o-hub/chaotic_semantic_memory` to wasm/pkg directory after wasm-pack build,
  fixing "403 Forbidden" error due to unscoped package name mismatch.

## [0.2.7] - 2026-04-05

### Fixed

- **npm publish workflow**: Corrected wasm-pack build path to run from repository root
  instead of `wasm/` subdirectory, fixing "pkg/: Not a directory" error.

## [0.2.6] - 2026-04-05

### Added

- **memory-context integration** (issue #43): Complete CLI tooling for AI coding assistants:
  - `index-jsonl`: Stream JSONL files with `--field` extraction, `--id-field`, `--tag-field`, and `--code-aware` encoding
  - `index-dir`: Markdown directory ingest with glob patterns (`--glob`), heading-based chunking (`--heading-level`), and code-aware encoding
  - `query`: Text-based similarity search with `--top-k`, `--min-score`, `--output json`, and `--compact` flags
  - Git-local default storage: `.git/memory-index/csm.db` for "never committed, per-clone" memory indexes
  - Code-aware tokenization: Splits identifiers on `_`, `-`, `.`, `/`, `::` with character trigram overlay

- **Documentation**: Added Turso vector alternative section to README, encoder docs,
  and introduction. Users can now use Turso's native `F32_BLOB` and `vector_top_k()`
  for semantic similarity while keeping HDC for lexical matching.

## [0.2.5] - 2026-03-22

### Changed
- **README**: Clarified that text encoding uses Hyperdimensional Computing (HDC), not
  transformer embeddings. Added "How Text Encoding Works" section explaining the
  FNV-1a → PRNG → positional permutation → bundling pipeline.
- **README**: Added "Concurrency Model" section documenting `tokio::sync::RwLock`,
  SQLite WAL mode, multi-instance safety, and `block_on` warning.
- **README**: Added library-only installation note (`default-features = false`).
- **lib.rs**: Expanded module-level documentation with encoding model, concurrency
  guarantees, and WASM parity notes.

### Fixed
- Addressed documentation gaps identified in [#35](https://github.com/d-o-hub/chaotic_semantic_memory/issues/35):
  HDC vs embeddings clarification, concurrency model, and feature-gating guidance.

## [0.2.4] - 2026-03-19

### Added
- **Reduced-Candidate Retrieval** (`singularity.rs`): Introduced a two-stage retrieval pipeline.
  Supports vector-bucket and graph-neighborhood candidate generation before exact reranking.
- **Retrieval Observability**: `RetrievalStats` struct and `last_retrieval_stats()` method
  provide visibility into candidate counts and stage-specific latencies.
- **Public re-exports**: `BundleAccumulator`, `RetrievalStats`, `RetrievalConfig`, and
  `CandidateSource` are now exported from crate root and prelude.
- **Concurrent Persistence Benchmarks**: Added `shared_store_concurrent_10_saves` to
  `persistence_benchmark.rs` to measure contention under shared-store conditions.
- **ADR-0059** documenting retrieval optimizations and benchmark hygiene.

### Changed
- **Optimized Exact Retrieval** (`singularity.rs`): Refactored `Singularity` to use dense storage
  for concept vectors and indices, resulting in ~2.6x speedup for exact similarity scans.
- **Benchmark Methodology**: Persistence benchmarks now distinguish between `cold` (with setup)
  and `warm` (steady-state) operations.

### Fixed
- **Release workflow** (`release.yml`): Fixed crates.io version check using wrong variable
  (`steps.version` instead of `needs.validate.outputs.version`), which could cause publish
  failures or duplicate publish attempts.

## [0.2.3] - 2026-03-16

### Fixed
- **Import/Export Serialization** (`hyperdim.rs`, `export_payload.rs`, `framework_ops.rs`):
  - HVec10240 JSON serialization now uses base64 encoding for human-readable formats
  - Binary export uses bincode-compatible BinaryExportPayload with BinaryMetadataValue
  - Fixed "invalid type: sequence, expected byte array" error for JSON import
  - Fixed "Bincode does not support deserialize_any" error for binary import

### Added
- **Turso Memory Verification Skill** (`.agents/skills/turso-memory-verification/`):
  - New skill for verifying memory persistence before releases
  - Automated test script (`scripts/verify-memory-roundtrip.sh`) for JSON/binary roundtrip testing
- **ADR-0058** documenting the serialization fixes and migration path

## [0.2.2] - 2026-03-16

### Changed
- Version sync for 0.2.2 across docs, examples, and WASM package metadata.
- Dependency refresh via Cargo.lock update (clap 4.6.0, tracing-subscriber 0.3.23,
  tempfile 3.27.0, plus transitive updates).

### Fixed
- Release validation artifacts regenerated (`llms.txt`, `llms-full.txt`).

## [0.2.1] - 2026-03-09

### Fixed
- **Probe cache-miss allocation path** (`singularity.rs`): `find_similar_cached` no longer
  materializes an intermediate `Vec<(String, HVec10240)>` before similarity scoring.
- **Local SQLite WAL policy** (`persistence.rs`): local connections now enable
  `PRAGMA journal_mode=WAL` while preserving per-connection `PRAGMA foreign_keys=ON`.
- **WASM metadata fidelity** (`wasm.rs`): metadata values are now converted with
  `js_sys::JSON::parse`, preserving non-string JSON types in browser bindings.

### Added
- **Scale probe benchmark coverage** (`benches/benchmark.rs`): exact-search benchmark group at
  10k, 100k, and 200k concept scales.
- **WAL validation tests** (`tests/persistence_crud.rs`, `tests/performance_targets.rs`):
  assertions for `journal_mode=WAL` and checkpoint compatibility.
- **mdBook chapters** (`book/src/encoder.md`, `book/src/graph.md`): text encoding and graph
  traversal guides linked from `book/src/SUMMARY.md`.

## [0.2.0] - 2026-03-04

### Added
- **FNV-1a hash stability** (`encoder.rs`): `TextEncoder` now uses FNV-1a (64-bit) instead of
  `DefaultHasher` (SipHash), guaranteeing deterministic encoding across Rust versions and platforms.
  `DefaultHasher` is explicitly non-stable; FNV-1a is a breaking change for persisted encoded vectors
  but is required for correctness (ADR-0055).
- **Weighted Dijkstra `shortest_path`** (`graph_traversal.rs`): `Singularity::shortest_path` now
  implements true weighted Dijkstra with `-ln(strength)` edge cost, preferring paths through stronger
  associations. The previous BFS behavior is preserved as `shortest_path_hops` for backward compat.
- **`BundleAccumulator::try_remove`** (`bundle.rs`): Fallible variant that returns
  `Err(MemoryError::InvalidInput)` on empty accumulator instead of panicking.
- **`BundleAccumulator::remove` no-op on empty** (`bundle.rs`): The infallible `remove` now saturates
  at zero instead of panicking, matching the documented "sliding-window" use case.
- **WASM parity** (`wasm.rs`): New WASM bindings for `update_concept_metadata`, `clear_associations`,
  `neighbors`, `bfs`, and `shortest_path` — completing the graph/metadata API surface in the browser.
- **Wave 16 test suite** (`tests/wave16_features.rs`): 21 new tests covering TextEncoder golden
  vectors, graph traversal cycle/disconnect edge cases, BundleAccumulator edge cases, and filtered
  search edge cases.
- **Wave 16 benchmarks** (`benches/benchmark.rs`): Criterion benchmarks for `TextEncoder::encode`
  (short/medium/long), `find_similar_filtered` (100/1k concepts), graph traversal BFS/Dijkstra
  (sparse/dense), and `BundleAccumulator` add/remove/finalize cycles.

### Fixed
- **Panic elimination** (`reservoir.rs`): `Reservoir::to_hypervector` no longer panics on internal
  `try_into` failure; maps to `MemoryError::Reservoir` instead.
- **Doc/code mismatch** (`graph_traversal.rs`): `shortest_path` docs claimed weighted Dijkstra but
  implemented unweighted BFS. Now correctly implements Dijkstra; BFS variant renamed `shortest_path_hops`.
- **Hash instability** (`encoder.rs`): `TextEncoder::stable_hash` used `DefaultHasher` (SipHash),
  which is non-stable across Rust versions. Replaced with inline FNV-1a implementation.

### Changed
- `TextEncoder` encoding output will differ from v0.1.x for any text input due to the FNV-1a hash
  change. Re-encode and re-persist any stored text-derived vectors after upgrading.
- `Singularity::shortest_path` now returns the minimum-cost (Dijkstra) path, not the fewest-hop
  (BFS) path. Use `shortest_path_hops` for the previous behavior.

## [0.1.3] - 2026-02-28

### Added
- ADR-0051: Real-World Readiness & Quality Hardening
- Real-world examples: chatbot memory, document RAG, knowledge graph, streaming temporal
- Edge case tests: builder config propagation, import adversarial payloads, eviction cache

### Fixed
- max_cached_top_k propagation: FrameworkBuilder now correctly forwards config to Singularity
- Default max_cached_top_k aligned to 100 (matching SingularityConfig)
- NotFound error variant: Cleaner error handling for missing concepts
- JSON import size limit: Added 100MB cap to prevent OOM

## [0.1.2] - 2026-02-28

### Fixed
- npm package name: corrected `@d-o-hub/chaotic-semantic-memory` → `@d-o-hub/chaotic_semantic_memory` (underscore)
- npm publishing: v0.1.2 now published with OIDC provenance via GitHub Actions
- Updated workflow to use Node.js 24 with npm fallback for token authentication

### Changed
- npm workflow now uses trusted publishing (OIDC) when configured

## [0.1.1] - 2026-02-27

### Added
- ADR-0048: wasm-pack bulk memory fix configuration
- `#[instrument(err)]` on framework and framework_ops fallible functions
- Tracing instrumentation for reservoir and persistence operations

### Fixed
- wasm-pack build failing due to missing `--enable-bulk-memory` wasm-opt flag
- npm publishing workflow (ADR-0046)
- Various dependency updates

### Changed
- Optimized find_similar and to_hypervector with parallelization

## [0.1.0] - 2026-02-17

### Added
- Initial release of `chaotic_semantic_memory`
- Hyperdimensional vector operations with SIMD support
- Echo state network reservoir for temporal processing
- Semantic memory framework with concept storage
- Turso/libSQL persistence layer
- WASM target support
- Property-based testing with proptest
- Fuzzing targets for critical paths
- Comprehensive benchmark suite
- Performance gates (< 100μs reservoir step)
- Memory footprint validation (< 12MB for 10M concepts)
- WASM binary size gate (< 500KiB)
- Schema migration support
- Export/import functionality (JSON + binary)
- Concept versioning
- Backup/restore operations
- Structured logging with tracing
- Metrics collection
- Connection pooling for Turso
- LRU concept cache
- Zero-allocation query cache

### Changed
- CLI crate (`csm` binary) with inject, probe, associate, export, import, and completions commands
- Shell completion generation for bash, zsh, fish, and powershell
- `ConceptBuilder` module for ergonomic concept construction
- `FrameworkBuilder` and `FrameworkConfig` as dedicated types
- Release management skill (`.agents/skills/release-management/`)
- GitHub Pages documentation workflow with mdBook
- crates.io Trusted Publishing workflow (OIDC-based)
- npm publishing workflow with provenance for WASM bindings
- **Published v0.1.0 to npm** (@d-o-hub/chaotic-semantic_memory)
- Upgraded to Rust Edition 2024 (MSRV 1.85)
- Added `#[must_use]` annotations to constructors
- Improved unsafe block documentation in SIMD operations
- Replaced format! JSON with serde_json in CLI
- Updated MSRV from 1.82 to 1.85

### Fixed
- CLI exit codes now correctly map to error types (ADR-0032)
- CLI JSON output escaping safety (ADR-0032)
- Async lock safety across await points (ADR-0031)
- WASM Reflect::set panic safety (ADR-0033)
- Query cache memory blow-up prevention (ADR-0035)
- LOC gate now includes src/cli/ and src/bin/ (ADR-0036)

### Security
- Added `SECURITY.md` with vulnerability reporting process
- Added `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1)
- Updated CI workflow with security permissions and concurrency controls
- Trusted Publishing eliminates need for long-lived API tokens

[0.3.9]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.8...v0.3.9
[0.3.8]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.7...v0.3.8
[0.3.7]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.6...v0.3.7
[0.3.6]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.2...v0.3.4
[0.3.2]: https://github.com/d-o-hub/chaotic_semantic_memory/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.3.1
[0.3.0]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.3.0
[0.2.9]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.9
[0.2.8]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.8
[0.2.7]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.7
[0.2.6]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.6
[0.2.5]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.5
[0.2.4]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.4
[0.2.3]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.3
[0.2.2]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.2
[0.2.1]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.1
[0.2.0]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.2.0
[0.1.3]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.1.3
[0.1.2]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.1.2
[0.1.1]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.1.1
[0.1.0]: https://github.com/d-o-hub/chaotic_semantic_memory/releases/tag/v0.1.0
