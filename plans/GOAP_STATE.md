# GOAP World State — canonical current state

> **Compacted 2026-11-03 (ADR-0097 pattern).** This file holds **current truth
> only**: flags an agent needs to plan the next action. The verbatim
> pre-compaction state — including every dated per-wave/PR narrative — is
> archived at
> `plans/.archive/2026-11-03-historical/GOAP_STATE_2026_11_03.md`. Earlier
> snapshots: `plans/.archive/2026-08-08-historical/` and
> `plans/.archive/2026-07-20-historical/`; full history is also in git.
>
> Hygiene rules:
> - `action_last_completed` appears **exactly once** (last key in this file;
>   YAML last-key-wins makes earlier duplicates silently dead).
> - Dated snapshots (metrics, PR logs, wave reports) belong in the archive,
>   not here. Record only the *current* value with a short dated comment.
> - When a flag flips, update it in place; do not append a new block.
> - CI truth (`main_head`, `ci_all_checks_passed`) is **derived, never stored** — a
>   `scripts/check-goap-queue-issues.sh` STATE rule fails the file if either key
>   reappears, because a stored verdict is unverified the moment `main` moves.

world_state:
  # ── Core project ──────────────────────────────────────────────
  project_initialized: true
  dependencies_added: true
  core_modules_created: true
  benchmarks_exist: true
  wasm_compiles: true
  binary_built: true
  documentation_complete: true       # 2026-10-20: MCP, exports, OTLP and same-SHA release docs reconciled
  # CI truth is NOT stored here (no `ci_all_checks_passed`, no `main_head`) — both are
  # per-head facts that go stale the moment `main` moves, and a stored copy asserts what
  # was believed, not what happened: on 2026-11-05 the flag sat at a green run three heads
  # back while `main` was red on two consecutive heads, which also meant nothing could
  # merge (`lint` is a required ruleset context). Derive instead:
  #   scripts/goap-orchestrator.sh status
  #     → ci-truth tip=<sha> state=green|red|pending|stale|unavailable run=<id>
  # `state=green` only when the newest `main` push run's head SHA equals the current
  # origin/main tip. `ci-truth state=unavailable` (no gh auth) is *unverified*, not green.
  # Scope: ci.yml. pre-release-gate's *drain* job is red while unlabelled PRs are open
  # (#903/#969) — but read the jobs, not the badge: on 2026-12-29 (main=6737a95, run
  # 52397489228) the drain job passed and `wasm-smoke-build` failed, because the gate's
  # `cargo check --target wasm32-unknown-unknown -p chaotic_semantic_memory --features wasm`
  # cannot compile (E0433: default features keep `cli`, so the native-only `csm` bin is built
  # for wasm32). That copy is now `scripts/check-wasm-target.sh` for all four callers (#1203).
  # A red whose
  # log shows a runner cache collision or a magic-nix-cache 418 is infra: re-run the attempt
  # first (proved 2026-11-05, when attempt 2 of push run 42041881050 cleared on its own).

  # ── Canonical metrics (update in place with a date comment) ──
  product_version: "0.3.9"           # main carries 0.3.9; 0.3.6/0.3.7/0.3.8 are on crates.io
  # `main_head` was removed with ci_all_checks_passed — read it from `git rev-parse
  # --short=8 origin/main` (or the ci-truth line above), never from this file.
  # Live tree metrics come from python3 scripts/generate_llm_context.py --format yaml.
  coverage_lines_percent: 74         # 2026-09-18: llvm-cov --workspace --lib --tests --branch
  coverage_branches_percent: 64      # same run; --tests matters (unit-only targets measure 68/53)

  # ── Plans pointers ────────────────────────────────────────────
  plans_active_index: "plans/README.md"
  plans_recommendations_canonical: "plans/RECOMMENDATIONS_2026_10_19.md"
  plans_archive_roots:
    - "plans/.archive/2026-07-20-historical"
    - "plans/.archive/2026-08-08-historical"
    - "plans/.archive/2026-11-03-historical"
  active_plan_set_compact: true
  ci_matrix_machine_derived: true            # 2026-10-05 (#827): derived from `cargo metadata`
  plan_archive_manifest_valid: true          # bidirectional disk check; 172 rows after this compaction
  goap_actions_tracked_as_issues: true       # every queued action names an open `github_issue:`
  fixture_suites_wired_into_validate: true   # every text gate runs its fixture from validate.sh
  skill_format_gate_fixtured_and_fail_closed: true  # ADR-0096 validator + 15-case fixture
  changelog_sections_unique: true            # one heading per release type per version section
  single_gate_graph: true                    # one hook installer; validate.sh runs every gate + fixture
  yaml_gate_severity_classified_and_gated: true  # syntax/error/warning; no-parser prints NOT A PASS

  # ── Active wave / release surface ─────────────────────────────
  release_pipeline_validated: true   # 2026-11-17: v0.3.9 is complete on every channel - tag
                                     #   642238f0, 2/2 npm, 7 assets, crates.io 9/9 (each of the
                                     #   nine answers max_version 0.3.9 through
                                     #   /api/v1/crates/<name>). The crates.io half landed by a local
                                     #   `cargo publish` per crate in the workflow's dependency order
                                     #   from that tag with the stored token, after the OIDC dispatch
                                     #   was refused (run 44030925121: the trusted-publisher configs
                                     #   name release.yml, the JWT carries publish-crates.yml).
                                     #   True therefore means the release is complete, not that the
                                     #   ADR-0104 path works: the two crates.io flags were false while
                                     #   that split lived, and flipped true on 2026-11-30 (run
                                     #   46405821816) once ADR-0107 put the publisher back inside
                                     #   release.yml; revoking the legacy token is the last owner step.
                                     #   2026-12-08: v0.5.0 (tag f7f3f1ff) is the first release
                                     #   published end to end by release.yml through OIDC - 9/9
                                     #   crates, 2/2 npm packages, 6 assets + SHA256SUMS, and
                                     #   verify-release green. It took a full idempotent rerun
                                     #   (48117030691): two macOS build legs came back
                                     #   `cancelled`, which left create-github-release and both
                                     #   npm jobs `skipped`, and `--failed` never runs a skipped
                                     #   job. #1070's remaining owner step is token revocation.
  audit_followup_wave_merged: true   # 2026-10-30: PR #947 -> 3953e818
  release_gate_race_repaired: true   # 2026-10-30: bounded 30m same-SHA gate wait (#953/#962)
  release_refusal_names_the_failing_gate_job: true  # #960: gate-failure-detail.sh names the job
  verify_release_collects_all_verdicts: true        # #954/#973: every probe's verdict is collected
  crates_io_index_checks_match_the_index: true      # #971/#973: `"vers":"$VERSION"` matches sparse index
  verify_release_retries_re_query: true             # #972/#973: probes re-query, not replay a substitution
  verify_release_probes_checked_out_and_bounded: true  # 2026-12-02 (#1105/#1106/#1109): verify-release
                                     #   checks out the tree before probing (its nine crates probes shell
                                     #   out to scripts/crates-io-index-path.sh, which the job never had
                                     #   since #1001) and every registry request is client-bounded behind
                                     #   a 900 s deadline inside the 20-minute job timeout. Evidence: run
                                     #   46934516490 (tag v0.4.0, main 69f38c20) is fully green; the
                                     #   failure that exposed it, run 46923906323, printed "bash:
                                     #   scripts/crates-io-index-path.sh: No such file or directory"
                                     #   while publish-crates probed the same helper in the same run.
                                     #   Tagged v0.4.1 (run 47068826111, tag ef8aa911) then exercised
                                     #   the same path end to end: 14/14 jobs, verify-release success,
                                     #   nine crates + both npm packages at 0.4.1, 7/7 assets.
  crates_io_publishing_moved_to_oidc_dispatch: true # ADR-0104: publish-crates.yml mints a 30-min token
                                     #   (id-token: write, environment crates.io); no workflow reads
                                     #   secrets.CARGO_REGISTRY_TOKEN any more. Proven locally by
                                     #   scripts/test-verify-release-step.sh, not yet by a live dispatch.
  release_run_drives_crates_io_publish: true        # 2026-11-30 (ADR-0107, proven): the publish is a
                                     #   `publish-crates` job inside release.yml (the nine configs name
                                     #   that file), so a release run drives crates.io directly instead
                                     #   of dispatching publish-crates.yml. Run 46405821816 is the
                                     #   evidence: an untagged dispatch on a branch head passed
                                     #   `validate`, all five CLI matrix builds (including the
                                     #   cross-compiled aarch64 one), `build-wasm`, and
                                     #   `publish-crates` — token retrieved, nine `cargo publish
                                     #   --dry-run` calls each ending "aborting upload due to dry run",
                                     #   reconciliation reporting nothing to publish. Two blockers the
                                     #   sensor exposed were fixed in the same PR (#1093 -> 87c0921a):
                                     #   the CI/Pre-Release-Gate preflight had no dry-run exemption
                                     #   (no branch head could satisfy it), and every build inherited
                                     #   CARGO_BUILD_WARNINGS=deny from setup-rust-toolchain.
  crates_io_trusted_publishers_configured: true      # 2026-11-30 (run 46405821816): the exchange
                                     #   succeeded against `release.yml` — "Retrieved JWT token
                                     #   successfully" then "Requesting token from:
                                     #   https://crates.io/api/v1/trusted_publishing/tokens", token
                                     #   revoked in the post step. The nine trusted-publisher configs
                                     #   match this file, so no crates.io UI edit is owed (the 2026-11-17
                                     #   400s in run 44030925121 were the filename comparison against
                                     #   publish-crates.yml, which is now deleted). The first attempt
                                     #   (run 46393422167) retrieved the token and then died on
                                     #   deny-warnings, which is why the assertion is "exchange
                                     #   succeeded", not "a dispatch was attempted". One owner action
                                     #   remains from #1070: revoke the legacy crates.io API token,
                                     #   which no workflow reads any more (ADR-0104, ADR-0107).
  host_subprocesses_isolated_from_nix_env: true     # #949/#981: 37-case fixture; nix jobs use use-flakehub: false
  active_wave: 33
  wave_32_status: complete           # 2026-11-25: all four GOAP_AUDIT_2026_07_14 phase exits are
                                     #   now-true flags (ann_config_is_fallible, ann_snapshot_revision_validated,
                                     #   fuzz_build_required_in_ci, skill_validation_fail_closed,
                                     #   no_default_features_is_lean, workspace_implementation_owners_unique,
                                     #   benchmark_metrics_mathematically_correct, measured_memory_model_exists,
                                     #   ttl_cleanup_has_bounded_shutdown, active_plan_set_compact); the "residuals
                                     #   queued as individual actions" comment was stale - the queue has been
                                     #   empty since 2026-11-08 and no residual was tracked anywhere.
  wave_32_roadmap: "plans/GOAP_AUDIT_2026_07_14.md"
  wave_33_status: complete           # 2026-10-20 per GOALS.md wave_33_goals (verified 2026-11-25); the
                                     #   follow-up audit wave merged 2026-10-30 (audit_followup_wave_merged).
  queued_actions_count: 0            # 2026-12-08: bound_and_budget_the_mutation_sweep landed as #1130
                                     #   (1fec7e51) + #1131 (c136e0a0) and #1125 was closed as completed, so
                                     #   the entry is retired here. 8 of shard 1's 14 sweep timeouts never
                                     #   executed a test at all — the issue's hang diagnosis was wrong for
                                     #   most of them, and the build budget was the larger defect.
                                     #   2026-12-07: cover_main_head_ci_runs landed as PR #1127 -> 3a1e14ea
                                     #   (issue #1126 closed) and its action was retired here — it shipped
                                     #   behind its own `Fixes #1126` line, redding the required `lint`
                                     #   context on the merge head.
                                     #   2026-12-07: adopt_do_harness_cleanup_for_worktree_hygiene landed as PR
                                     #   #1123 and its action was retired here — an in_progress entry left
                                     #   behind a `Fixes #1121` line is what redded `lint` on #1114's own
                                     #   merge head. 2026-12-04: retry_cancelled_macos_runner_jobs landed
                                     #   as PR #1114 -> c4107b63 and issue #1113 is closed. The 2026-11-25 audit
                                     #   backlog is tracked as open issues #1062-#1070 (issue-first rule: an
                                     #   action enters this queue only when work on it starts).
  # ── Open work (flags currently false — the real backlog) ──────
  deferred_namespace_isolation: false             # ADR-0026 multi-tenancy (trigger: user demand)
  deferred_phase2_optimizations: false            # ADR-0024 (trigger: >200k concepts + latency issues)

  # ── Landed invariants that constrain future changes ───────────
  no_missing_implementations: true            # no TODO/unimplemented! in src/ crates/
  workspace_implementation_owners_unique: true  # root owns bodies; crates own binaries/facades
  no_default_features_is_lean: true             # no libsql/rayon in the no-default tree (ADR-0094)
  msrv_workspace_aligned: true                  # workspace rust-version 1.88 single-sourced
  persistence_disabled_false_success_removed: true  # disabled persistence rejects, never no-ops
  combined_field_update_is_one_mutation: true   # 2026-12-11: `update_concept_fields` validates both
                                     #   fields, then saves them in one `save_concept` call; both public
                                     #   update methods delegate to it. `csm update <id>
                                     #   --vector-from-text X --metadata Y` used to call
                                     #   update_concept_vector and then update_concept_metadata: two
                                     #   versions per command (the intermediate new-vector/old-metadata
                                     #   state became a real history row) and, on a malformed Y, exit 5
                                     #   over a database whose vector had already been replaced. Measured
                                     #   before the fix with that exact command: vector_preview changed
                                     #   and csm_versions went 1 -> 2. A rejected field must never leave a
                                     #   half-applied concept behind.
  wasm_ci_release_artifact_identical: true      # CI and release both build release/web via build-wasm.sh
  performance_claims_have_current_artifacts: true  # plans/evidence/scale_2026_09_17
  critical_skill_evals_passing: true            # 2026-10-20: 5 skills x 4 cases = 20/20
  binary_export_codec_maintained: true          # ADR-0100: Postcard writer, legacy bincode reader
  import_apply_path_shared_across_targets: true # one validate-then-install path for native/bytes/WASM
  mcp_transport_is_current_protocol: true        # ADR-0101: Streamable HTTP; Host/Origin/token policy
  otlp_export_is_bounded_and_observable: true    # ADR-0102: bounded batch processor; flush reports failure
  fuzz_short_runs_on_pr: true                    # fuzz.yml fuzz-short: 30s on changed targets
  ci_auto_retry_covers_runner_cancellation: true   # #1113/#1114 (2026-12-04): ci-auto-retry.yml reruns a
                                     #   main-push run's failed jobs when every non-success job is a
                                     #   cancelled macOS CLI build (actions/runner#4833 acquisition
                                     #   flake) and no job carries run_attempt > 1 — one retry per run
                                     #   id; a second flake stays red for a human.
  worktree_hygiene_reclaimed_through_the_cli: true   # #1121/#1123 (2026-12-07): scripts/worktree-hygiene.sh
                                     #   drives the hub's `do-harness cleanup` (one pass per invocation:
                                     #   --worktrees, then --orphans) instead of the manual
                                     #   `git worktree remove --force` dance; a merged PR whose headRefOid
                                     #   equals the worktree HEAD is the squash-merge proof
                                     #   `git branch --merged` cannot see, orphans are identity-guarded, a
                                     #   rescue pack is written before any delete, and a dry run writes
                                     #   nothing. plans/invariants.json is the harness-root record.
  main_head_ci_coverage_recovered: true          # #1126/#1127 (2026-12-07): ci.yml accepts
                                     #   workflow_dispatch (a dispatch maps to detect-changes
                                     #   mode=all), and ci-auto-retry.yml's every-other-hour
                                     #   schedule runs scripts/ci-main-head-coverage.sh, which
                                     #   qualifies coverage by workflow path + event + branch
                                     #   (the CodeQL run displayed as "Push on main" is not
                                     #   coverage) and dispatches a missing head once per head.
  mutation_sweep_has_no_hang_class: true        # #1125/#1130/#1131 (2026-12-08): the two genuine hangs
                                     #   are bounded (an import retry that walks 0..16 instead of
                                     #   looping, a subscription recv with a deadline); the other 11
                                     #   "hangs" were build timeouts, so the full profile builds under
                                     #   600 s and the scheduled sweep shards 6 ways to fit 180 min.
  fuzz_scheduled_full_runs: true                 # weekly cron Sun 03:00 UTC; first green 2026-09-13
  duckdb_companion_published: true               # csm-duckdb 0.3.8 first-published (owner d-o-hub)
  bhvec_xor_simd_measured_slower: true           # #808 closed no-impact: 113.3 ns vs 89.5 ns scalar
  bm25_posting_length_sort_measured_slower: true # #917 closed no-impact: +8% on a skewed corpus
  benchmarks_prove_performance: true             # canonical criterion baseline + scale/npm evidence
  perf_pr_evidence_gate_enforced: true           # `perf(...)` titles need `## Performance Evidence`
  squash_subject_length_checked_before_merge: true  # #965/#980: title + " (#N)" within 100 chars
  dependency_bumps_checked_against_pinned_msrv: true # #988: uuid >= 1.27 needs MSRV 1.89; bumps checked
  retrieval_implementation_owner_unique: true     # csm-retrieval owns contracts
  ann_scale_evidence_current: true                # exact/hnsw/lsh/bucket at 1k/10k/50k
  persistence_contention_evidence_current: true   # error rate 0.905 -> 0.000 after busy timeout/retries
  measured_memory_model_exists: true              # 4691 B RSS + 2850 B storage per concept (held-out 0.29%)
  canonical_test_owners_unique: true              # no facade copies of owner tests (#1075: the 12
                                                  # shared-name leads are dispositioned - 3 copies
                                                  # removed, 9 renamed per subject; inventory now
                                                  # reports 0, and its fixture locks count==listing)
  coverage_methodology_behavior_based: true       # unique compiled behavior + llvm-cov, not test LOC
  bucketed_recall_scales_with_corpus: true        # adaptive probe; declines to exact scan, never truncates
  ten_million_memory_claim_evaluated: true        # NOT supported: 43.7 GB RSS / 26.5 GB storage projected
  ann_snapshot_revision_validated: true           # ADR-0093: IndexSnapshotEnvelope + ns revision
  ann_config_is_fallible: true                    # validate_index_backend
  persistence_failure_leaves_memory_unchanged: true # durable-first/reconcile invariant
  persistence_failure_semantics_tested: true      # inject/delete/batch failure tests (src/framework_persistence_tests.rs)
  persistence_implementation_owner_unique: true   # root re-exports csm-persistence; no second body
  remote_backup_restore_divergence_documented: true  # 2026-11-25 (#1065/ADR-0105): backup/restore
                                              #   are local-only by construction; the refusals name
                                              #   the export/import round-trip, unit tests pin the
                                              #   contract (remote shape = live handle, no local path),
                                              #   and the README documents the divergence.
  mcp_full_width_vector_wire_contract: true       # base64 1280-byte HVec + high-bit tests
  no_state_lock_across_io_await: true             # durable I/O before singularity locks
  benchmark_metrics_mathematically_correct: true  # multi-label recall/NDCG/abstention with hand checks
  public_f32_apis_validate_input: true            # public f32 entry points reject NaN/inf/out-of-range
  workspace_ci_matrix_complete: true              # csm-chaos + benchmarks covered; matrix machine-derived
  cargo_deny_required_in_ci: true
  fuzz_build_required_in_ci: true
  ruleset_requires_core_ci_gates: true            # ruleset 12897801: lint/test/mutation-test + 3 more
  scheduled_evidence_tier_runs: true              # weekly scale evidence + full mutation sweep
  mutation_inventory_published: true              # module-level table + artifacts
  mcp_module_mutation_baselined: true             # #833: src/mcp/* out of the exclusion list
  link_validators_single_and_wired: true          # one checker + 9-case fixture (#840/#869)
  skill_catalog_generated_and_gated: true         # generated CATALOG.md + context.yaml drift gate
  release_wait_event_driven: false                # 2026-11-27: ADR-0106 supersedes ADR-0042's trigger -
                                                  #   release.yml is tag-push triggered and never creates
                                                  #   the tag; auto-release.yml derives the bump, opens
                                                  #   release/vX.Y.Z, and `ship` tags the verified main
                                                  #   tip + dispatches. The same-SHA CI + Pre-Release Gate
                                                  #   requirement is retained; crates.io stays on the
                                                  #   publish-crates.yml dispatch (ADR-0104).
  crates_publish_precheck_ownership_aware: true   # owners API; unknown HTTP fails closed
  csm_duckdb_in_release_publish_order: true       # dedicated step after root; failures exposed
  ttl_cleanup_has_bounded_shutdown: true          # ADR-0099: cooperative cancel + bounded await
  absence_records_invalidated_on_insert: true     # namespace + revision scoped; migration v12
  ttl_clamped_on_the_live_builder: true           # production builder clamps to MAX_TTL_SECONDS_LIMIT
  concept_builder_owner_unique: true              # one struct; five public spellings resolve to it
  servers_reap_expired_concepts: true             # --ttl-cleanup-interval; default 0 = reaper off
  rustdoc_warnings_gated: true                    # RUSTDOCFLAGS=-D warnings cargo doc in validate.sh
  mutation_profile_compiles_feature_gated_mcp: true  # fast profile passes the mcp feature
  sse_transport_has_exit_path: true               # #821: serve_with_shutdown + graceful shutdown
  servers_exit_on_sigterm: true                   # #824: SIGINT and SIGTERM share operator_shutdown()
  script_catalog_sees_suffixless_hook_callers: true  # #1169 (2026-12-17): a git hook has no
                                     #   suffix, so the caller scan includes suffixless files and still
                                     #   skips unrelated suffixes; the header states that a caller
                                     #   *names* a script rather than executing it.
  dependabot_merge_gate_needs_evidence_and_a_head_pin: true  # #1166 (2026-12-17): a merge
                                     #   happens only on evidence that was read (an empty checks
                                     #   payload defers), on no pending bucket, and with
                                     #   `--match-head-commit` naming the head the verdict covers.
  skill_mapping_validator_fail_closed: true    # #1167 (2026-12-17): the installed Claude adapter is
                                     #   compared with the canonical set in both directions, by resolved
                                     #   destination, so a missing, partial, misdirected or unexpected
                                     #   entry fails; an empty expectation set exits 2 instead of passing
                                     #   every adapter. `.githooks/pre-commit` is the caller.
  skill_validation_fail_closed: true              # validator + fixture in validate.sh + CI + pre-commit
  llms_dependency_versions_current: true          # llms.txt regenerated + drift-gated
  retrieval_string_clones_removed: true           # #781: borrowed expansion ids/labels (2209 -> 151 allocs)
  retrieval_cache_invalidated_on_mutation: true   # insert/upsert/association mutations clear cached results
  capacity_upsert_preserves_existing: true        # existing ids survive max_concepts eviction
  mutation_ci_enforced: true
  workspace_default_members_cover_all: true       # #910/#992: bare root cargo commands select all 13 members
  pre_release_gate_no_verdict_for_skipped_runs: true  # #903: non-success CI is no verdict, not a failure
  audit_ignore_sets_gated_in_parity: true         # deny.toml and .cargo/audit.toml ID sets compared
  mutation_threshold: 85
  actions_pinned_to_sha: true
  harness_msrv_current: "1.88"
  adr_0095_accepted: true                         # plans/adr/0095-evidence-driven-quality-gates.md
  dependabot_alerts_open: 2                       # 2026-11-26 measured via
                                                  #   gh api repos/{owner}/{repo}/dependabot/alerts?state=open
                                                  #   => libsql-sqlite3-parser 0.13.0 x2
                                                  #   (GHSA-8m95-fffc-h4c5, no patched version,
                                                  #   <= 0.13.0) in Cargo.lock (#1) +
                                                  #   fuzz/Cargo.lock (#19). lru (#1078 retired
                                                  #   its ignore) and benchmarks/Cargo.lock (#4,
                                                  #   dep dropped) both resolved.
  npm_attestations_verified_and_retry_dropped: true  # 2026-11-03 (#955): both packages' provenance is
                                                  #   read from the abbreviated packument; no retry publish
  mutation_test_sharded_behind_one_context: true  # 2026-11-04 (#951): 8 shards + required-name aggregator
  new_cfg_disabled_mutants_detected_by_inventory: true  # 2026-11-04 (#952): diff-scoped cfg-pair sensor
  mutation_threshold_independent_of_draft_flag: true    # 2026-11-04 (#959): one 85% bar
  zip_bundled_assumption_gated: true              # 2026-11-03 (#966): stale zip ignores removed; gate ties any
                                                  #   future ignore to zip-in-lock + csm-duckdb/bundled
  mutation_arms_enable_crate_features: true # 2026-11-04 (#1006): feature arms with --all-features for csm-chaos/csm-core-lib
  chaos_input_dim_rejected_not_clamped: true      # 2026-11-04 (#961/#1008): ChaoticLsh/VoronoiLsh share one
                                                  #   MAX_INPUT_DIM = 4096 in hashing/mod.rs. try_new() -> Result
                                                  #   rejects 0 and > 4096; the infallible new() still clamps but
                                                  #   is doc-commented and detectable via the new input_dim()
                                                  #   accessor, so an oversized caller cannot get all-zero codes
                                                  #   without either an error or a readable shape mismatch.
  duckdb_cache_unpack_repaired: true          # 2026-11-08 (#1004): clean-incomplete-duckdb-unpack.sh
                                              #   purges <target>/duckdb-sources/<hash> trees lacking .complete
                                              #   and staging dirs before cargo builds across test/lint/test-duckdb.
  script_catalog_fixture_pairs_resolved: true  # 2026-11-11 (#1003): gen_script_catalog.py probes alternate
                                              #   hyphen/underscore stem variants, correctly pairing mutation_union.py,
                                              #   check_cfg_mutants.py, and mutation_inventory.py with their fixtures.
  script_catalog_referenced_by_gate: true      # 2026-11-25 (#1069): every scripts/ entry needs a
                                              #   caller, a fixture, or an evidenced scripts/SCRIPT_WIRING.md
                                              #   row; orphans and stale rows fail --check (wired into
                                              #   check-script-catalog.sh and validate.sh, with fixture
                                              #   cases in test-script-catalog.py). The tracked
                                              #   .opencode/agents mirror has its own content-based
                                              #   drift gate: generate-agents.sh --check (mktemp + diff
                                              #   -r, mtime-free) in validate.sh.
  dead_manifest_fields_removed_for_stable_1_100: true  # 2026-11-13: the `stable-toolchain` canary denies new
                                              #   cargo manifest lints (run 43403864562, rc 101). csm-core-lib dropped
                                              #   `bincode`/`rand_chacha` and csm-retrieval dropped `async-trait`
                                              #   (referenced nowhere), `[workspace.package]` keeps only the
                                              #   `rust-version` that members inherit, and the root `[package]` lost
                                              #   its redundant `homepage`. Verified with the job's own command at
                                                  #   1.100.0 + CARGO_BUILD_WARNINGS=deny (rc 0, zero warnings).
  dead_capability_switches_removed: true      # 2026-11-25 (#1066): csm-retrieval's `bm25`
                                              #   feature never had a cfg (tantivy optional dep, 0
                                              #   references) and benchmarks' `reader-lite` gated
                                              #   nothing (Mode::ReaderLite compiles unconditionally);
                                              #   both manifests are truthed up. Removing the dead
                                              #   tantivy dep dropped its whole subtree from
                                              #   Cargo.lock (392 lines: tantivy*, zstd*, time,
                                              #   lru exit) and retired the 6 advisory ignores that
                                              #   existed only for its pins from BOTH deny.toml and
                                              #   .cargo/audit.toml (parity-checked sets, 5 ids
                                              #   remain, all live in the lock). csm-duckdb's
                                              #   "(core stub)" manifest label and ExportPayloadStub
                                              #   naming were lies about production output and are
                                              #   truthed up without behavior change.
  ci_path_selection_typed_and_tested: true    # 2026-11-15 (#992): crates/csm-ci-selection
                                              #   owns the seven detect-changes outputs (a declared
                                              #   glob table with a stated reason per job, fail-closed
                                              #   on a failed or unresolvable diff); ci.yml resolves
                                              #   only the change range and enables every job when
                                              #   the selector cannot classify. Re-creates the
                                              #   closed PR #999 (shell classifier).
  mutation_bin_targets_excluded_from_lib_profile: true  # 2026-11-15 (#1038): --lib never builds
                                              #   a bin target, so every `src/main.rs` /
                                              #   `src/bin/*.rs` mutant is MISSED whatever the tests
                                              #   do (32 of 34 on the #1038 diff = ceiling 65% < 85).
                                              #   `scripts/mutation_test.sh` excludes both shapes;
                                              #   binaries stay covered by CLI/integration targets.

  # ── GOAP bookkeeping ─────────────────────────────────────────
  goap_reconciliations_complete:
    - adr_0084_2026_05_20
    - adr_0085_2026_06_06
    - adr_0089_2026_06_16
    - adr_0092_2026_07_11
    - adr_0097_2026_08_08
    - adr_0103_2026_11_03
  goap_state_duplicate_key_fixed: true

  # Must remain the LAST key and appear exactly once (see header).
  action_last_completed: roast_pr_1206  # 2026-12-30: keep, merge by squash; plans/PR_ROAST_2026_12_30.md
                               # Previous: green_markdownlint_and_yamllint_hooks_1197, 2026-12-26 (#1197, option 1):
                               #   the two hooks that needed `SKIP` on every commit are green on
                               #   `main`'s own tree, measured: `markdownlint` reported 8911 findings
                               #   across 27 rules (not the 7422 MD013 the issue tabulated — MD032/
                               #   MD022/MD031/MD018/MD038 fired too, and the `--fix` autofix corrupted
                               #   content in the records: `#1078` became `# 1078`, `src/** or`
                               #   became `src/**or`), and `yamllint -d {line-length: 120}` reported
                               #   51 long lines across 7 workflow files, not only `ci.yml`'s 12.
                               #   `.markdownlint.json` sets the profile (MD013 120 with tables/
                               #   code_blocks/headings off; MD014/MD018/MD029/MD041 off with the
                               #   argument recorded in `scripts/markdownlint-gate.sh`), and that
                               #   wrapper owns the file set for all three call sites (pre-commit
                               #   `entry`, `validate.sh`, `quality-gates.sh`): the append-only
                               #   records (`progress/`, `plans/`), `CHANGELOG.md`,
                               #   `scripts/SCRIPT_CATALOG.md`, `.agents/skills/CATALOG.md` and the
                               #   agent-client state dirs are out of scope. 722 in-scope findings
                               #   fixed across 77 files; the two skills the wrapping pushed past the
                               #   250-line cap moved detail into `references/`
                               #   (`duplicate-detection.md`, `post-publish-verification.md`);
                               #   AGENTS.md stayed under its own 200-line rule by pointing rules 4,
                               #   10, 11, 15 and 20 at the skills that already held the detail.
                               #   Fixture `scripts/test-markdownlint-gate.sh` (5 cases) runs in
                               #   `validate.sh`; the workflow wraps are formatting-only, proved by
                               #   parsing each file before and after and by `bash -n` on every step.
                               #   Prior: move_macos_cli_builds_to_nightly_1189 (#1189, owner option 1, 2026-12-26) ->
                               #   `Build CLI (macos-arm64|x64)` left `ci.yml`'s `build-cli-cross`
                               #   matrix for `.github/workflows/cli-macos-nightly.yml` (nightly
                               #   05:00 UTC cron + `workflow_dispatch`, `fail-fast: false` so one
                               #   arch's lost runner cannot cancel the other). A queued hosted
                               #   macOS job is given up on after ~15 min of runner acquisition
                               #   with `steps: []`; 3 of 11 completed `main` push runs on
                               #   2026-12-22/24 went red on exactly that signature with every code
                               #   job green, and each red held every `workflow_run` consumer
                               #   (auto-release's `prepare`/`ship`) for a job that tested nothing.
                               #   Nothing gates on the nightly, so a lost runner there costs one
                               #   red nightly and the next tick is the retry.
                               #   Corrected while recording the decision: this tree has **no macOS
                               #   test job** — `test-core-arm64` runs on `ubuntu-24.04-arm`, i.e.
                               #   Linux/NEON — so #1189's "already covered by the macOS test job"
                               #   premise does not hold, and the nightly build is now the only
                               #   macOS compile signal. `ci-auto-retry.yml` keeps its decision for
                               #   in-repo PR heads (the scope #1115 added): no `ci.yml` run can
                               #   carry a macOS CLI job any more, so its `main` scope is historical.
                               #   Recorded in agents-docs/ci-workflows.md, the
                               #   scripts/ci-auto-retry-macos.sh header and validate.sh's fixture
                               #   note.
                               #   Prior: fuzz_selection_fail_closed_1195  # 2026-12-25 (#1195): the Fuzz workflow ->
                               #   reported green while fuzzing nothing. A depth-1 clone made
                               #   `git diff origin/main...HEAD` fail, `|| true` turned that into
                               #   "no targets changed", a manifest/lockfile change selected zero
                               #   targets as well, a failed `cargo fuzz list` inside a nested
                               #   `bash -c` left the loop empty at exit 0, and `timeout` 124 was
                               #   counted as a completed run when compilation had eaten the budget.
                               #   Selection and the run loop now live in scripts/fuzz-run.sh:
                               #   event base/head SHAs, full-list fallback on any uncertainty,
                               #   failed/empty discovery is exit 2, build before timing, watchdog
                               #   headroom over libFuzzer's limit, a kill is incomplete, and
                               #   crash artifacts upload on failure. Fixture
                               #   scripts/test-fuzz-run.sh drives temporary git repositories and a
                               #   stubbed `cargo fuzz`: 61 cases, 0 failures, and no stub
                               #   failure path can exit green.
                               #   Prior: dependabot_fuzz_grouped_1190  # 2026-12-24 (#1190): with #1188 merged ->
                               #   (`bcfa259c`, by the owner), a `/fuzz` lockfile bump selects
                               #   `fuzz-build` alone, but the three weekly bumps still arrived as
                               #   three heads to rebase against a moving `main` under the strict
                               #   policy. The `/fuzz` cargo ecosystem now carries the same
                               #   `patch-updates` / `minor-updates` groups as the root one, so one
                               #   PR per update type replaces three; security updates stay
                               #   individual because dependabot ignores groups for advisories.
                               #   Verified: `yaml.safe_load` reports both cargo ecosystems with
                               #   `['patch-updates','minor-updates']`; the merge diff was 15 added
                               #   lines in `.github/dependabot.yml` and CI ran 27 pass / 9 skip /
                               #   0 pending.
                               #   Also this session: `main` was red at `bcfa259c` from a
                               #   hosted-macOS acquisition flake (`Build CLI (macos-x64)` cancelled
                               #   on attempts 1-3, `ci-auto-retry` gives up after one), and attempt 4
                               #   passed. That frequency is now measured and filed as #1189 with
                               #   three owner options; no workflow change was made unilaterally
                               #   because each option changes coverage.
                               #   Prior: fuzz_workspace_not_a_shared_input_1187  # 2026-12-22 (#1187): the roast ->
                               #   of the three dependabot bumps found the reason each took ~40 minutes.
                               #   `fuzz/Cargo.toml` declares a bare `[workspace]` and `fuzz` is not a
                               #   root member, yet `**/Cargo.lock` sits in `SHARED_BUILD_INPUTS` and
                               #   `rust_src` names `**/Cargo.lock` and `**/*.rs`, so a two-line
                               #   `fuzz/Cargo.lock` bump selected 34-41 check runs - five `Build CLI`
                               #   builds, `miri`, nine `Test Workspace Crates`, `duckdb`, `wasm`, `mcp`
                               #   - none of which compiles or can observe the fuzz workspace (#1180:
                               #   `test` 25m14s). Fixed by `SEPARATE_WORKSPACE_PATHS = ["fuzz/**"]`:
                               #   a separate-workspace path may not select a job *through* a shared
                               #   input, while a job's own patterns still match it (the `fuzz` job
                               #   keeps `fuzz/**`), and `rust_src` lists the same exclusion. Now
                               #   `fuzz/Cargo.lock` selects `fuzz` alone; root `Cargo.lock` and
                               #   `src/lib.rs` are pinned unchanged as controls. `policy.rs` passed 400
                               #   LOC while doing it, so the job table moved to `policy/jobs.rs`
                               #   (408/97) rather than trimming rationale. Verdict:
                               #   plans/PR_ROAST_2026_12_22.md.
                               #   Prior: roast_and_merge_dependabot_bumps  # 2026-12-22: the tracker held 4 open ->
                               #   items - three PRs (dependabot lockfile bumps inside `fuzz/`, a
                               #   separate workspace) and one issue (#1070, owner-only: its closing
                               #   criterion is a further tagged release publishing 9/9 crates through
                               #   OIDC, and `[Unreleased]` is empty). Roasted with a re-resolution
                               #   probe (`cargo metadata --locked --offline` after restoring a
                               #   selector) rather than a reading: #1178's `syn 2.0.119 -> 3.0.10`
                               #   inside `tracing-attributes 0.1.32` is REQUIRED (restoring syn 2 makes
                               #   cargo refuse the lock), while #1179's four `windows-sys` downgrades
                               #   (`errno`, `nu-ansi-term`, `rustix`, `tempfile`) are churn (the same
                               #   probe resolves with 0.61.2 restored) and were dropped in `7d387bf8`,
                               #   which also merges main so the PR diff is the three bump lines.
                               #   `**/Cargo.lock` is a `SHARED_BUILD_INPUTS` path, so each bump ran the
                               #   full 34-job matrix by design (#992); `test` alone was 25m14s.
                               #   Merged 22c9a371 (#1180, by the owner, with `Build CLI (macos-x64)`
                               #   cancelled at 12:57 after 28 minutes queued - the #1113 acquisition
                               #   flake, auto-retry run 51063164706), d372fb84 (#1178, all six required
                               #   contexts green, two macOS builds still queued - the one deviation,
                               #   recorded in §7 of the roast), and #1179 on 7d387bf8. Verdict:
                               #   plans/PR_ROAST_2026_12_22.md; learnings in progress/LEARNINGS.md.
                               #   Prior: inject_database_default_documented  # 2026-12-21: `csm inject` printed ->
                               #   `✓ concept injected` and wrote nothing to `.agents/csm-memory/`
                               #   `skill-memory.db`, which stayed at 41 rows with its previous mtime.
                               #   Not a CLI defect: `inject --help` states that an absent `-d`
                               #   falls back to git-local `.git/memory-index/csm.db`, and that store
                               #   already held a 2026-12-04 entry, so three writes silently added rows
                               #   to a second database the page's workflow never reads. The page
                               #   carried `--database "$CSM_MEMORY_DB"` on all nine of its commands
                               #   but never said the flag was load-bearing. One bullet added; the
                               #   doc gate already covered this class because its `stats`/`get`
                               #   assertions read the redirected database (11 cases, 0 failures
                               #   after the edit, 33/33 pages still valid). Self-roast corrected two
                               #   of my own claims before merge: the per-clone database pre-existed
                               #   rather than being created, and the page has nine `--database`
                               #   commands, not ten - the extra matches were prose. Merged d892b3f4.
                               #   Verdict: plans/PR_ROAST_2026_12_21.md.
                               #   Prior: shellcheck_warnings_cleared  # 2026-12-20: the 14 warnings recorded in ->
                               #   section 10 are gone - `shellcheck --severity=warning` over
                               #   `scripts/*.sh` + `.githooks/pre-commit` reports 0 and the enabled gate
                               #   exits 0 where it exited 1. Three were defects, not style:
                               #   `propagate-version.sh`'s `update_file` assigned `$3` and never used it,
                               #   while the README call site passes "g", so a global sed ran non-global
                               #   (demonstrated: before, only the first of two occurrences on a line
                               #   changed); `pre-release-validate.sh`'s `2>&1 > /dev/null` could not
                               #   silence stderr and now says `> /dev/null`; `sync-docs.sh` kept a
                               #   `FAILED` counter nothing read. Ten SC2155 splits plus one quoted
                               #   `[ "$(ls ...)" -gt 5 ]`, and `for file in $(find ...)` became a
                               #   `while read` over process substitution so LOC_FAILED still
                               #   accumulates. One self-inflicted defect caught by RUNNING the script:
                               #   `readonly X` before assignment aborts under set -e ("line 25:
                               #   SCRIPT_DIR: readonly variable"); assign first, mark second, and the
                               #   file now says so. Verified per script (sync-docs --check and
                               #   propagate-version --check green, plans-manager status/count, the loop
                               #   rewrite proven identical). ShellCheck stays opt-in: making it
                               #   required needs a ci.yml install step and is a policy call.
                               #   Verdict: plans/PR_ROAST_2026_12_17.md section 11.
                               #   Prior: shellcheck_gate_can_fire  # 2026-12-18: the opt-in ShellCheck gate ->
                               #   `run-shellcheck-optional.sh` ran `shellcheck --severity=error`, and the
                               #   whole `scripts/*.sh` + `.githooks/pre-commit` set has 0 findings at
                               #   that severity versus 15 at `warning`: every finding here is a warning,
                               #   so even a session that enabled the gate learned nothing, which is how
                               #   `SC2046` (quote `$(dirname ...)`) sat at `generate-agents.sh:43`. The
                               #   recorded finding said SC2086 - corrected by reading the line. Threshold
                               #   is `warning` now, the line is fixed, and the fixture gains two cases
                               #   (a stub shellcheck that answers by severity, plus argument forwarding);
                               #   mutation-proved: reverting to `=error` prints FAIL, restoring it
                               #   passes. Residual measured, not implied: 14 warnings in 5 files
                               #   (plans-manager 6, release-manager 3, pre-release-validate 3,
                               #   sync-docs 1, propagate-version 1; SC2155 x8, SC2034 x3, SC2069 x2,
                               #   SC2046 x2, SC2044 x2), visible when enabled and not gated - a
                               #   separate sweep because each file is release/GOAP tooling with its
                               #   own fixtures. Verdict: plans/PR_ROAST_2026_12_17.md section 10.
                               #   Prior: unify_cli_dispatcher_0110  # 2026-12-17 (sixth): the two `csm` binaries ->
                               #   `src/bin/csm.rs` (247 lines) and `crates/csm-cli/src/main.rs` (250)
                               #   were copies of the same program - a full diff returned a file-level
                               #   allow and one rustfmt difference, nothing else. The dispatcher moved
                               #   into `src/cli/entry.rs` (249), both bins are shims (5 and 12 lines),
                               #   and the 497 lines of glue are now 266 in one place. Neither target was
                               #   removed: the root facade serves `cargo install --path .`, csm-cli serves
                               #   `cargo install csm-cli` and the npm channel. Every `--bin csm` now names
                               #   its package (`-p`), because `cargo build --bin csm` matches both: measured
                               #   two "output filename collision" warnings unqualified vs zero with `-p`,
                               #   and target/debug/csm is whichever finished last. validate.sh greps
                               #   scripts/ and .github/workflows for the unqualified form (verified both
                               #   directions, including against an injected bad line and its own comment
                               #   prose). ADR-0110. Verified at the seam: the skill page fixture runs 14
                               #   documented commands through the binary (11 cases), cli_parity passes, and
                               #   inject/query/get/stats/probe/completions/export plus the error path's
                               #   exit 3 were run against the shim. Verdict: plans/PR_ROAST_2026_12_17.md
                               #   section 9.
                               #   Prior: document_lexical_text_vector_1171  # 2026-12-17 (fifth): #1171 ->
                               #   the text vector is a position-sensitive bag of hashed tokens, and the
                               #   docs sold it as "recall by meaning". The issue was right at every line
                               #   (encoder.rs:88-96 defaults, permute(pos*stride), no n-gram overlay, the
                               #   encoder doc's "Similarity-preserving", the skill page's "Recall by
                               #   meaning") and WRONG about the fix: it proposed a ~0.1 floor that
                               #   "separates every real hit from every noise hit", but re-measured on
                               #   6edfec6b the correct 0.0963 and the unrelated 0.0816 sit in the same
                               #   band, and a correct paraphrase (0.0541) sits BELOW an unrelated
                               #   same-domain hit (0.0566). The bands interleave across 0.054..0.109,
                               #   so a filtering floor manufactures false negatives. Shipped instead:
                               #   `--confidence-floor` (default 0.15, in the empty band 0.1084 -> 0.1354)
                               #   prints one `low confidence` line on stderr for --semantic-only and
                               #   removes nothing; hybrid is never judged (a fusion score is not a
                               #   similarity: an unrelated concept measured 0.8000 on a metadata hit).
                               #   Docs rewritten with the measured table (skill page, csm query --help,
                               #   book/src/cli.md, AGENTS.md step 15), encoder doc comment corrected,
                               #   ADR-0109. Fixture gains 4 cases (verbatim not flagged, paraphrase
                               #   flagged, floor 0 silences, no page may claim recall by meaning) and
                               #   had to stop merging stderr into the JSON it parses - the new notice
                               #   turned a correct score into a JSONDecodeError on the first run.
                               #   Lib tests: 291 pass, inc. 7 for query_confidence and 4 validation.
                               #   Verdict: plans/PR_ROAST_2026_12_17.md section 8.
                               #   Prior: compare_benchmark_runs_offline_1165  # 2026-12-17 (fourth): #1165 ->
                               #   `benchmarks/` could run a dataset and print metrics, but could not answer
                               #   "did this change make retrieval better?" - and the obvious diff of two
                               #   `results.jsonl` files compares two different experiments: the file keeps
                               #   rankings and scores but NO gold labels, and the run config (top_k, mode,
                               #   abstain threshold) lived only in `report.md` prose. Every run now writes
                               #   `run.json` (dataset + gold-label digests, task mix, top_k, mode, abstain
                               #   threshold, scorer version, adapter, revision) and `compare` GATES BEFORE IT
                               #   DIFFS: a comparable field that differs yields INCONCLUSIVE with each reason
                               #   named and no quality deltas. Metrics are diffed as recorded, never
                               #   rescored - recomputing them would need the gold labels the run never kept.
                               #   Exit 0 comparable / 1 inconclusive or a caller-declared bar / 2
                               #   unreadable; a refusal is never 0. Evidence: 53 unit tests; two frozen runs
                               #   -> byte-identical `run.json`, exit 0; `--top-k 3` -> exit 1 naming the field;
                               #   threshold 0.9 -> abstention bucket `Answered then abstained: 5` with
                               #   retrieval quality unchanged; ranking-only tampering -> zero metric delta
                               #   beside `3 case(s) gained ids, 3 lost` (documented, not hidden); clippy
                               #   `--all-targets -D warnings` and fmt clean; compare.rs/compare_diff.rs split
                               #   398/281 lines with their tests 293/268. ADR-0108. Verdict in
                               #   plans/PR_ROAST_2026_12_17.md section 7.
                               #   Prior: see_extensionless_hook_callers_1169  # 2026-12-17 (third): #1169 ->
                               #   `gen_script_catalog.py`'s caller scan skipped any file whose suffix was
                               #   not in `SCRIPT_SUFFIXES | {.yml,.yaml}`, and `.githooks/pre-commit` has
                               #   no suffix - so a pre-commit GATE was catalogued `operator-only (no
                               #   caller/fixture detected)`. That column is what a human reads to decide
                               #   whether a script is safe to change, and it said nobody ran
                               #   `scripts/validate-skills.sh` while the hook ran it and blocked commits.
                               #   Suffixless files are scanned now, unrelated suffixes still are not, and
                               #   the generated header says the column means NAMES not executes (a
                               #   substring match: `scripts/validate.sh` is listed as a caller of
                               #   `setup-skills.sh` for a hint it prints). Regenerating moved 8 rows;
                               #   `coverage-report.sh` flipped to `called`, so its SCRIPT_WIRING row went
                               #   stale and the referenced-by gate failed until this diff removed it.
                               #   Four new cases in `scripts/test-script-catalog.py` (11 total), two of
                               #   them red against the pre-fix detector.
                               #   Prior: require_merge_evidence_and_head_pin_1166  # 2026-12-17 (second): #1166 ->
                               #   `.github/workflows/dependabot-auto-merge.yml` counted failures with
                               #   `gh pr checks ... 2>/dev/null || echo 0`, so a failed lookup read as
                               #   "zero failed checks": replaying the extracted step body against a
                               #   stubbed gh with mergeStateStatus CLEAN, a checks call that failed
                               #   with empty stdout still reached `gh pr merge 42 --squash
                               #   --delete-branch` and exited 0. One `pending` bucket merged too
                               #   (only fail/cancel were counted), and the merge carried no
                               #   `--match-head-commit`, so a bot push between the inspection and
                               #   the merge landed a commit no check had seen. The step now reads
                               #   the state WITH headRefOid, treats an empty checks payload as a
                               #   missing verdict (bounded retry, then refuse), refuses a pending
                               #   bucket, validates the head against `^[0-9a-f]{7,40}$` (a missing
                               #   field interpolates to the literal `null`, which `-z` accepts) and
                               #   pins `--match-head-commit`. Fixture
                               #   `scripts/test-dependabot-automerge-step.sh`, 22 cases, 10 red
                               #   against the shipped body, with a control that reverts the body to
                               #   the shipped shape and demands the defect back.
                               #   Prior: validate_claude_skill_mapping_1167  # 2026-12-17: #1167 -> `fix(agents)`
                               #   (never `fix(skills)`: `skills` is not in `scope-enum`, the fault that
                               #   forced #1156 to be re-created). `scripts/validate-skills.sh` enumerated
                               #   only installed entries, so with two canonical skills an empty adapter
                               #   exited 0, a partial one passed, and `a -> <canonical b>` exited 0 with
                               #   "All symlinks valid" (the wrong-target comparison was a `--verbose`
                               #   warning that never reached the exit code) - while
                               #   `.githooks/pre-commit:107` runs that script and blocks the commit. The
                               #   same unquoted `for entry in $(find ...)` split `/tmp/checkout with
                               #   space` into three bogus "not a symlink" findings, failing a *correct*
                               #   relative link. It now iterates the expected names (`.agents/skills/*`
                               #   carrying a SKILL.md, setup-skills' own eligibility), rejects entries
                               #   with no canonical skill, compares resolved destinations
                               #   (`cd -P && pwd -P`, since absolute and relative links are equivalent),
                               #   and exits 2 when the expectation set is empty. Fixture
                               #   `scripts/test-validate-skills.sh`, 37 cases, 23 red against the pre-fix
                               #   script, wired into validate.sh; the stale SCRIPT_WIRING row was what the
                               #   referenced-by gate caught.
                               #   Prior: fix_precommit_shellcheck_pin_1162   # 2026-12-16: the pre-commit framework
                               #   could not build ANY hook environment on a clean clone because
                               #   `.pre-commit-config.yaml` pinned `shellcheck-contrib/`
                               #   `shellcheck-precommit` v0.10.0 and that repository is a 404.
                               #   Measured on origin/main 0a67f0b4: `pre-commit run shellcheck`
                               #   exits 3 with `remote: Repository not found.` before a single
                               #   hook runs. The pin is gone; shellcheck is now a `repo: local`
                               #   hook that delegates to `scripts/run-shellcheck-optional.sh`,
                               #   the same opt-in gate `validate.sh` calls (--severity=error,
                               #   skips when the binary is absent), so no third-party pin and
                               #   no docker image are needed. Verified after the change: all
                               #   five environments initialise, the hook passes with the opt-in
                               #   off and on, forwards `--severity=error <shell files>` (argv
                               #   captured with a stub), and does not select non-shell files.
                               #   #1162 closes with this PR; #1070 stays owner-only (revoke the
                               #   legacy crates.io token).
                               #   Prior: implement_open_issues_1158_1152_1148_1149_1150
                               #   (2026-12-15): the five
                               #   code issues the 2026-12-14 roast deferred, merged as three PRs —
                               #   #1159 -> a7c0118 (#1158), #1160 -> 4daa30a (#1152) and #1161 ->
                               #   0a67f0b (#1148/#1149/#1150). Each head was green when the owner
                               #   merged it, and main's ci.yml run is green on all three merge
                               #   commits (49602138436, 49636020307, 49652695374).
                               #   #1158: `index-dir --sync` treated "carries a source" as
                               #   ownership, so shrinking docs/a.md deleted a manual concept and a
                               #   JSONL import that merely pointed at it (measured red: 3 deletions
                               #   where 1 was obsolete), and a glob match overrode another run's
                               #   explicit scope (2 instead of 1). Ownership is evidence now — the
                               #   `producer: index-dir` marker, or a legacy `md:<path>:<level>:<idx>`
                               #   id whose own metadata names that path — and a present `scope` that
                               #   differs vetoes deletion.
                               #   #1152: both purges re-scanned the graph until the set stopped
                               #   growing, and the in-memory path counted its plan before deleting, so
                               #   a dangling edge reported 3 removals for the 2 concepts it could
                               #   remove. One read-only planner (plan_expired_purge) walks a work
                               #   queue plus visited set, shared by both paths, and both count only
                               #   successful deletions.
                               #   #1148/#1149/#1150 shipped as one sequence because they share the
                               #   same four functions in src/framework_persistence.rs: loads validate
                               #   rows and assemble a candidate before publishing (a rejected lazy
                               #   load no longer leaves an empty namespace behind), persist,
                               #   load_replace and load_merge take the mutation coordinator, and
                               #   capped reloads are deterministic — ORDER BY created_at, id,
                               #   (created_at, id) eviction, resident-only edges, and a retention
                               #   fingerprint in the index envelope (version 2) so a capped
                               #   checkpoint is never mistaken for a full index. Four of the six new
                               #   cases were red without the fix.
                               #   Prior: implement_open_issues_1147_1141   # 2026-12-14: two of the eight open
                               #   issues implemented to PRs, each roasted against a measured
                               #   reproduction before any code was written
                               #   (plans/PR_ROAST_2026_12_14.md).
                               #   #1147 -> PR #1153: `with_namespace` used to validate, warn and
                               #   keep `_default`, so `csm delete --force --namespace <129 bytes>
                               #   b1` exited 0 after deleting `b1` from `_default`. It now stores
                               #   the value verbatim, `build()` validates it before opening
                               #   storage, and the CLI funnel returns Validation (exit 5) first.
                               #   Five of eight lib cases and five of six CLI cases are red
                               #   without the fix.
                               #   #1141 -> PR #1154: `--extra --apply` forwarded `--apply` to
                               #   both `do-harness cleanup` passes while the wrapper's APPLY
                               #   stayed 0, `--base` reached the orphans pass that refuses it,
                               #   and both passes ran in the caller's cwd instead of the
                               #   validated root. `--extra` is now an allowlist router, the
                               #   passes run from REPO_ROOT, and the first failure stops the
                               #   run; fixture 18 -> 45 cases, 18 of them red against the old
                               #   wrapper. The six remaining issues (#1148/#1149/#1150/#1151/
                               #   #1152, plus owner-only #1070) are sequenced in the roast
                               #   record: #1151 before #1152's count half, #1148 with #1149.
                               #   Prior: make_combined_concept_update_atomic   # 2026-12-11: one `csm update`
                               #   touching vector and metadata is now one mutation. `update_concept_fields`
                               #   validates both fields, then performs a single `save_concept`, so the
                               #   command records one version instead of two and a rejected metadata
                               #   payload no longer persists the accepted vector half. Proved before the
                               #   fix with `csm update b1 --vector-from-text beta -m not-json`: exit 5,
                               #   a changed vector_preview, and csm_versions 1 -> 2.
                               #   Prior: align_hybrid_fusion_contract — `merge_results` summed a
                               #   document's two weighted scores while its doc claimed `max`;
                               #   the comment now states the sum and the exact-score test asserts
                               #   a both-signals document beats either single weight.
                               #   Prior: audit_bm25_removal_consistency — differential audit of
                               #   Bm25Index against a from-scratch BM25 scorer over 400 randomized
                               #   add/remove/re-add steps, plus a structure-consistency sweep; no
                               #   defect found, the guard is the deliverable
                               #   (crates/csm-retrieval/src/bm25/tests_differential.rs).
                               #   Three PRs: #1130 -> 1fec7e51 and #1131 -> c136e0a0. The roast
                               #   (plans/PR_ROAST_2026_12_08.md) re-measured the issue's headline and
                               #   found the plan aimed at the wrong target: of shard 1's 14 `Timeout`
                               #   outcomes 8 never executed a test (a `--build-timeout 180` expiring
                               #   mid-link under MUTANTS_JOBS=4), 3 were retried build timeouts, and
                               #   only 3 were hangs. framework_import_apply.rs now walks
                               #   0..IMPORT_NAMESPACE_ATTEMPTS instead of an unbounded loop (with the
                               #   inversion applied by hand the import test fails in 0.01 s rather
                               #   than timing out), the subscription test's recv() has a deadline, the
                               #   full profile builds under 600 s, and the scheduled sweep shards 6
                               #   ways so a slice fits its 180-minute cap. #1125 was closed as
                               #   completed by the owner; retired here rather than left STALE.
                               #   Prior: cover_main_head_ci_runs (#1127 -> 3a1e14ea, 2026-12-07).
                               #   A dropped push event left main's head e82948c7 with no ci.yml
                               #   run at all — three runs for the head, none of them `CI` (two
                               #   retry skips and a dynamic CodeQL run GitHub displays as "Push
                               #   on main"). #1127 -> 3a1e14ea added workflow_dispatch to ci.yml
                               #   (detect-changes already maps a dispatch's empty before-sha to
                               #   mode=all, so recovery runs every job) and a scheduled
                               #   main-head-coverage job in ci-auto-retry.yml driving
                               #   scripts/ci-main-head-coverage.sh: covered / recovered /
                               #   missing, one dispatch per head because the recovery run is its
                               #   own guard, fixture scripts/test-ci-main-head-coverage.sh (24
                               #   cases, 6 red under a mutated path filter). Retired in a
                               #   follow-up: the entry shipped behind its own `Fixes #1126`
                               #   line, the second occurrence of that defect in one day.
                               #   Prior: adopt_do_harness_cleanup_for_worktree_hygiene (#1123 ->
                               #   ec747fdd, 2026-12-07).
                               #   AGENTS rule 12's manual order (patch residue -> `git worktree remove
                               #   --force` -> prune -> verify) proved nothing: not that residue was
                               #   saved, not that the work landed. Measured 2026-12-04/05: the hub's
                               #   worktrees/ held 26 stale checkouts (~58G); its four remaining 15G
                               #   checkouts are do-harness's own and are still refused by the identity
                               #   guard, so this change is process, not disk (recorded rather than
                               #   claimed). #1123 added plans/invariants.json (the harness-root record)
                               #   plus scripts/worktree-hygiene.sh: one `do-harness cleanup` pass per
                               #   invocation (--worktrees, then --orphans), merged-PR headRefOid proof
                               #   for the squash case, identity-guarded orphans, rescue pack before any
                               #   delete, dry run by default that writes nothing. Fixture
                               #   scripts/test-worktree-hygiene.sh, 18 cases, wired into validate.sh.
                               #   #1121 closed by the same PR that retired this entry; #1070 keeps only
                               #   the owner's legacy-token revoke.
                               #   Prior: retry_cancelled_macos_runner_jobs (#1114 -> c4107b63,
                               #   2026-12-04) — ci-auto-retry.yml reruns a main-push run whose only
                               #   non-success jobs are cancelled macOS CLI builds, one retry per run id.
                               #   Three main push runs (2026-12-02/03: b5d19056, ef8aa911, b7d71127)
                               #   failed with every code job green and only `Build CLI (macos-*)`
                               #   cancelled with `steps: []` — the hosted runner never picked the job
                               #   up (actions/runner#4833; ~15 min acquisition ceiling, not the
                               #   45-minute step budget). #1113 closed.
