# LEARNINGS - Chaotic Semantic Memory

## Audit and workflow patterns
- **Narrating an edit is not making one (2026-11-05)**: a turn described rewriting `release.yml`'s matrix step and creating its fixture, and the next command found `git status --short` clean with `sed` printing the original `echo` line — the edits existed in the prose, not the filesystem. Nothing counts as done until `git status --short` lists the path and the change is read back from disk; self-verification is a command, not a claim.
- **`grep -c` counts lines, so a duplicated sentence inside one long line reads 1 (2026-11-05)**: rewriting AGENTS.md step 4 left the old sentence trailing the new one, and `grep -c 'magic-nix-cache' AGENTS.md` printed `1` — nearly recorded as "no duplication". These instruction lines run hundreds of characters, so occurrence counting needs `grep -o … | wc -l`. Same family as piping a validator into `tail`: the number you read is the unit grep reports, not the unit you meant.
- **Deleting a stored flag needs a sensor, not a note (2026-11-05)**: `ci_all_checks_passed`/`main_head` were removed from `plans/GOAP_STATE.md` because a stored per-head verdict is a claim that decays silently — but a comment saying "don't store these" would decay too. The durable form is the gate: `check-goap-queue-issues.sh` fails closed on `^  <banned_key>:` (anchored, because the header prose legitimately names both keys), and the fixture pins all four directions — absent passes, each key stored fails, and the explanatory comment is *not* a key. Mutation-proved: disabling the loop turns 3 fixture assertions red.
- **A compaction rule without a sensor re-grows (2026-11-03):** ADR-0097 split `GOAP_STATE.md` into current truth and `ACTIONS.md` into the active queue, but nothing failed when they grew back to 638 lines and 55 KiB of "Last completed" prose. Re-apply the split mechanically: verbatim snapshot first, one-line dated comment per live key, move completed dated records under a new `plans/.archive/<date>-historical/` root, and let the existing bidirectional manifest + queue gates prove the move. Re-measure counters (`main_head`, test inventory, open alerts) while rewriting instead of copying the old value forward.
- **One parity checker, one fixture (2026-10-19):** a standalone ADR gate and a second inline validator had diverged: the standalone script rejected the intentional `Superseded | N/A` row while `validate.sh` hard-coded an exception. Delegate the main gate to the canonical checker and fixture both the allowed sentinel and a real missing file; otherwise CI can pass while the required operator command is red.
- **Parse structured plan blocks, not prose (2026-10-19):** `grep -c 'status: in_progress'` counted historical narrative in `ACTIONS.md`, and greedy `sed 's/.*: //'` treated colons in comments as state. GOAP status must parse action blocks and strip inline comments before exposing counts to agents.
- **Inventory is not passing-test evidence (2026-10-19):** the repository inventory measured 1,099 registered tests while the canonical state retained 1,054 last-known passing tests. Keep source inventory, executed test counts, and coverage behavior evidence separate; do not promote a static attribute count to “passing” without running the target.
- **Official workflow semantics matter (2026-10-19):** Cargo workspace `default-members`, `--workspace`/`-p` selection, Cargo's default doctest/test targets, and GitHub path-filter/workflow-run behavior should be cited in contributor guidance. A command that looks portable can silently select a different package set or leave a required check pending when its path filter skips.

- **A validator that enumerates the artifact cannot see absence (2026-12-17, #1167):** `scripts/validate-skills.sh` walked `.claude/skills/*` and checked each entry, so with two canonical skills an empty adapter exited 0 (`⚠ No skills found`), a partial adapter passed, and `a -> .agents/skills/<b>` exited 0 with `✓ All symlinks valid` — the only wrong-target comparison sat under `--verbose`, printed a warning and never reached the exit code. Not cosmetic: `.githooks/pre-commit` runs that script and blocks the commit. Iterate the *expectation* (names under `.agents/skills` carrying a `SKILL.md`, the same eligibility `setup-skills.sh` applies), reject extras, compare resolved destinations (`cd -P … && pwd -P`, portable where `realpath` is absent) instead of link text, iterate `while IFS= read -r -d ''`, and exit 2 on an empty expectation set, because an empty expectation passes every artifact. The same unquoted `for entry in $(find …)` made a *correct* relative link in `/tmp/checkout with space` fail as three `not a symlink` findings. Fixture `scripts/test-validate-skills.sh`: 37 cases, 23 red against the pre-fix script.
- **`operator-only` in the script catalog is not proof nobody runs a script (2026-12-17):** `scripts/gen_script_catalog.py`'s caller scan skips any file whose suffix is not in `SCRIPT_SUFFIXES | {.yml,.yaml}`, and `.githooks/pre-commit` has no suffix — so `validate-skills.sh`, a pre-commit gate, was catalogued `operator-only (no caller/fixture detected)`. Grep the extensionless hook files before trusting that column; eight `.sh` scripts are named there. Widening the detector would move `coverage-report.sh` out of `scripts/SCRIPT_WIRING.md`, so it is its own change (measured in `plans/PR_ROAST_2026_12_17.md`, not filed).
- **A lookup whose output is the evidence must be read, not coerced (2026-12-17, #1166):** `dependabot-auto-merge.yml` counted failures with `gh pr checks … 2>/dev/null || echo 0`, so a failed call read as "zero failed checks" and the step merged — measured by replaying the extracted body with `mergeStateStatus: CLEAN` and a checks call that printed nothing and exited 1: `gh pr merge 42 --squash --delete-branch`, exit 0. `gh pr checks` exits non-zero for failing *and* pending checks and prints nothing when the API fails, so its exit code is evidence in neither direction and a bare `|| true` would discard both — branch on stdout presence, retry bounded, then refuse. It also counted only `fail`/`cancel`, so one `pending` bucket merged, and it merged without `--match-head-commit`, so the head inspected was never the head merged.
- **A missing JSON field becomes the literal string `null` (2026-12-17, #1166):** `--jq '"\(.headRefOid)"'` on a payload without the field prints `null`, so the natural `[ -z "$sha" ]` guard passes and the merge is pinned to `--match-head-commit null`. Validate the shape (`^[0-9a-f]{7,40}$`) instead of emptiness, and make the fixture assert the refusal *message* — the case was found because the assertion was not merely "no merge happened".
- **A workflow step's only honest test is a replay of its extracted body (2026-12-17, #1166):** `.github/workflows/*.yml` is outside both the Rust test targets and the `--lib` mutation profile, so the defect lived in a step that no test could see. Extract it with PyYAML (never transcribe: a fixture that tests a copy proves the copy), stub `gh` so the body's own `--jq` expressions run, stub `sleep`/`date` so a 45-minute wait finishes in milliseconds, and keep a control that transforms the body back to the shipped shape and requires the defect to reappear.
> **Compacted 2026-09-08**: dated narrative entries folded into topical sections; full
> narrative history lives in git and `plans/PR_ROAST_*.md`. One tight bullet per
> distinct lesson; new lessons append to the matching section, not new dated blocks.

## Security Patterns
- **Optimization domains must match the public API (2026-09-30, #790/#793):** positive weights from one internal caller do not justify raw-score top-k selection in a public arbitrary-weight API; negative weights reverse ordering. Close incorrect duplicate submissions as submitted, while distinguishing their independent unmeasured ideas from proven no-ops. Require parity tests over supported inputs and benchmarks reaching the changed branch.
- **Path hijacking (CWE-426)**: resolve executables to absolute paths; filter PATH to exclude relative entries.
- **Public API input bounds (2026-08-07/17 cluster)**: NaN `threshold` in `prune_decayed_associations` silently deleted all associations; unguarded `n: usize` in `encode_with_ngrams` overflowed `windows(n+1)`; unbounded `ConceptBuilder::with_ttl` overflowed `now + ttl`. Prevention: finite-limit validation on all public f32/f64 rate/score/threshold params (even when helpers like `validate_association_strength` exist — non-inserting APIs skip them); named `MAX_*` constants for usize size/window params; saturating arithmetic on all time/size intervals.
- **A duplicated type makes a clamp fix half-done (2026-10-03, #806 → #816)**: two `ConceptBuilder`s existed — the owner (`crates/csm-memory/src/concept_builder.rs`) already clamped TTL, the generic copy in `singularity_types.rs` did not, and *the copy* is what `src/framework.rs`, `src/framework_ttl.rs` and `src/framework_ops.rs` imported. #806 patched the copy and the bug closed, while the reason it existed (one name, two bodies) stayed. Collapsing is the actual fix, and three things made it safe rather than heroic: (1) the generic parameter was never instantiated at a non-default `H`, proved by grepping every `ConceptBuilder<` spelling — otherwise deleting it is a real API break; (2) every public path keeps resolving, via `pub use crate::concept_builder::ConceptBuilder;` added to `singularity.rs`, so `chaotic_semantic_memory::{singularity::,prelude::}ConceptBuilder` survive and "not breaking" is verified rather than hoped; (3) two `tests/arch_fitness.rs` guards make re-duplication fail loudly — one asserts exactly one `struct ConceptBuilder` workspace-wide, the other passes all five public spellings to a function taking the owner type, so a second lookalike becomes a compile error instead of a silent behavioural split. Also audit the *behavioural* deltas a collapse applies to production: the copy derived `Clone` (no call site used it) and its `with_metadata` took `impl Into<Value>` infallibly, while the owner takes `impl Serialize` and captures the failure into `build()`'s `Result` — correct per ADR-0012, but a semantic change on every path, so it belongs in the changelog rather than under a "pure dedup" title.
- **Facade copies can be newer than the owner (2026-09-18)**: PR #700 fixed the `std::env` mutation race only in the root facade copies of the embedding tests; `crates/csm-embedding` still carried the racy pattern *and the false "single-threaded test is sound" SAFETY comment*. Deleting the facade copies first would have deleted the fix. Diff a duplicate pair in both directions before removing either side; port owner-side first.
- **"Verbatim duplicate" is a claim, not a finding (2026-09-18)**: a scout proposed six root integration files as duplicates of other root files; normalized body comparison found **zero** identical bodies, and hand review showed the pairs assert different things (metrics accounting vs result membership, error variants vs accept/reject edges, retrieval-after-TTL vs stored expiry). Use a body comparator first (`comment/whitespace-normalized`, braces matched) and read the survivors; same test name across two files is a lead only.
- **An empty feature hides a second implementation (2026-09-18)**: `csm-core-lib` declared `experimental-neural-circuit = []` while holding a full copy of the `csm-chaos` CDNCM map; the root forwarded the feature to `csm-chaos` only, so the copy was unreachable and invisible to normal builds. Grep for features that enable nothing (`= []`) and check whether their modules duplicate an owner.
- **Namespace validation (CWE-770)**: 128-byte limit, non-empty, no control chars — apply to any param that becomes a DB key.
- **DoS bounds**: Graph `MAX_DEPTH=32`, `MAX_RESULTS=10K`; batch `max_batch_size=1000`.

## Performance Patterns
- **Cache invalidation is part of retrieval correctness (2026-09-29)**: a similarity cache keyed only by query and `top_k` becomes a false-negative cache when inserts or graph mutations do not clear it. Invalidate on every mutation that changes candidates, including extension methods such as `clear_associations`, and test probe → mutate → identical probe; capacity eviction must also distinguish a new ID from an upsert before evicting.
- **Bucketed candidate recall is a function of corpus size (fixed 2026-09-21)**: `bucket_probe_width` fixes the bucket mask, so recall@10 fell as the corpus grew — 0.604 (10k) → 0.576 (50k) → **0.208** (200k) at floor 8, and **0.016** at the floor-2 default. The sweep showed the dominant cause was **index-order truncation** of an oversized bucket (widths 2–6 all returned exactly `max_candidates`), not the width per se. Fix: the configured width is a floor that scales with N, candidates within one masked bit are accepted, and a probe beyond 2× the budget declines so the caller scans exactly. Same class: HNSW at fixed `ef_search` drifts 0.908 → 0.800 over the same range.
- **Measure the site the workload hits, not the site the hypothesis names (2026-09-27, #781)**: the queued clone-hunt target from the #754 roast (`score_specific_candidates`, 257 allocs at n=256) is ~25 of the 2 209 allocations a default bridge query performs; the dominant sink was `ConceptGraph::match_tokens`/`expand` materialising every matched id and expanded label before the caller truncates to `top_k`. Borrowing the path (`match_tokens_ref`/`expand_ref`, positions-based scoring, `&str` merge keys) took 2 209 → 151 allocs/query and 881 → 577 µs on the wide-fan-out bench. Adjudicate by tracing bench → function → workload; keep owned wrappers so published signatures survive.
- **Paired A/B on a noisy box: trust the direction, discard polluted legs (2026-09-27, #781)**: the same expansion bench measured 826–918 µs, 555–621 µs, 733–826 µs and 870 µs–1.58 ms across four windows while the cached comparator drifted 9.1–13.4 µs (±30%): adjacent paired comparisons agreed (new faster by 25–45%), and the leg whose first sample sat outside every other window was discarded. Report the paired change with its CI, name the comparator drift, and never quote a lone absolute.
- **A flat corpus blinds a reorder claim even when the bench reaches the line (2026-10-19, #917)**: `query_weights.sort_unstable_by_key(|(_, entries)| entries.len())` executes on every bm25 benchmark in this repo — `query_weights.len() > 1` holds — but `benches/benchmark.rs:711-719` indexes all four tokens into every document (both postings = `doc_count`), `benches/bm25_benchmark.rs:19-29` gives doc `i` token `j` iff `(i + j) % 2 == 0` (every token exactly 500 of 1 000 docs), and the `selective_100000` corpus `(7i + 13j) mod 1000` yields exactly 2 000 postings per term. Sorting equal keys swaps nothing, so the claimed L1/L2 effect is invisible rather than slow. Third blindness cause in this repo's inventory — after wrong arguments (#800: `permute(321)`) and the callee's fast path (#909/#891: prefilled `score = 1.0`) — and it is only findable by reading the **corpus generator**, not the call site. Before measuring any ordering/selection claim, print the key distribution the comparator feeds it.
- **Interleave two saved binaries; A-then-B across a rebuild is not a measurement (2026-10-19, #917)**: on `csm-ref-01` the first pair read 190 µs (with sort) against 255 µs (without) — a fake 25 % **win**, taken across a rebuild while desktop load fell. Absolute times moved ~50 % over the session and the canonical `bm25_search/search_1000_docs` A/B/A/B sign-flipped (11.59 / 10.87 / 11.81 / 14.82 µs). The control that works: build each arm, `cp target/release/deps/<bench>-<hash>` to two paths, then run `A B A B …` with **no rebuild between**, so thermal/DVFS drift hits both arms equally, and print `/proc/loadavg` per leg. Four such pairs put the sort at **+5.1 / +9.0 / +10.1 / +7.2 %** — consistent sign, and the opposite of the claim. Cargo reuses the same hashed filename per variant, so re-resolve the binary path after every build.
- **Test the correctness objection before writing it (2026-10-19, #917)**: reordering `f32` accumulation (`DOC_SCORES_BUFFER: RefCell<Vec<f32>>`, `bm25.rs:41`) plus a changed `touched_indices` order feeding `select_nth_unstable_by` + `sort_unstable_by` (`bm25.rs:342-361`) looks like a guaranteed tie-break change. Measured against a purpose-built tie corpus (`alpha` 2 000 / `beta` 2 000 / `gamma` 1 000, `top_k` = 5 inside 1 000 exactly-tied docs) both arms returned the same `doc_0, doc_2, doc_4, doc_6, doc_8` with identical `to_bits()`. The objection was dropped and the PR closed on impact alone; record non-findings so the next reviewer does not re-raise them.
- **ILP over SIMD**: 4 independent accumulators in hot loops often beat SIMD (avoids STLF stalls).
- **Branchless bitmasks**: `w |= (cond as u128) << j` minimizes branch misprediction.
- **Zero-alloc interning**: `Arc<str>` + `get_mut`/`get_key_value` double-lookup for BM25 terms; `HashSet<&str>` + single-pass `insert()` kills the contains+insert double lookup (PR #679).
- **Rayon gating**: parallelize only when N >= 32; scheduling overhead dominates small ops.
- **Bitmask modulo**: power-of-2 buckets → `& (N-1)` instead of `% N`.
- **f32::min/max vs operators**: `.min()`/`.max()` compile to `llvm.minnum`/`llvm.maxnum` — MORE vectorizable than if/else. Do NOT "simplify" to `<`/`>` (reverses mutation-test design, strips docs, adds exclusion debt).
- **A perf gate that asserts arithmetic is worse than no gate (2026-09-17)**: `projected_10m_concepts_memory_stays_under_12mb` multiplied a configured bytes/concept constant and passed for months while the shipped representation needed ~1 000x more memory (measured: 4 691 B RSS / 2 850 B persisted per concept, 43.7 GB / 26.5 GB at 10 M). The constant described an unimplemented design (ADR-0024 phase-2 product quantization). If a claim cannot be measured in CI, mark it unverified rather than encoding its arithmetic as a test — and when the measurement lands, publish the manifest next to the number.
- **Conversion elimination beats kernel tuning**: BHVec10240::hamming's ~2.6–2.75× came from removing two 1,280-byte `to_hvec()` copies, not new SIMD. Measure the full call path, not just the kernel.
- **Separate zero-fill elimination from scheduling effects (2026-09-28, PR #783)**: in the inspected x86_64/rustc 1.98.1 builds, LLVM dead-store-eliminates the `[0u64; N]` initializer overwritten by a full-width `memcpy`: an old-only build disassembles to a bare `memcpy`, and old/new `from_hvec`/`from_bytes` variants fold to the **same address** (byte-identical code). `to_bytes` keeps the same alloc+memcpy but changes instruction scheduling, so there is no demonstrated zero-fill-elimination benefit, not a blanket zero-codegen-delta finding. Disassembly cannot dismiss every timing delta as noise; any scheduling-speedup claim needs reproducible affected-path benchmarks. Inspect the mechanism first; raw `rustc --emit obj/asm` (rustc 1.98.1) drops unreferenced `pub fn`s, so compile variants `#[no_mangle] #[inline(never)]` into a linked binary instead.
- **"Avoids reallocations" is a claim about specialization, not about the diff (2026-09-15)**: `.iter().map(..).collect::<Vec<_>>()` over a slice is `TrustedLen`/`ExactSizeIterator`-specialized, so `Vec::from_iter` already performs a single exact-capacity allocation — `Vec::with_capacity(len)` + `push` is byte-identical (PR #706: 13 vs 13 allocs, 131,626 vs 131,626 bytes on the map path; 12 vs 12, 24,410 vs 24,410 on the fast path). Evidence protocol for such claims: a counting `GlobalAlloc` + `black_box` beats reading the loop shape, and the timing must agree in sign across shapes (PR #706 measured −4.4% and +4.3% in the same run = noise). Same class of unverified `perf(...)` PRs: #529 → #605 → #689 → #706 (and #737, closed with an empty diff). **`filter_map` is not `TrustedLen`**, so there the premise *does* hold a little: over 126 valid candidates, `filter_map(..).collect()` costs 132 allocs / 8 584 B against 127 allocs / 4 552 B for `with_capacity` + push (the remaining 126 allocations are the per-item `id.clone()`), while a `TrustedLen` `map(..).collect()` control costs 1 alloc. Pre-size when the iterator filters; measure before claiming either way. A second, independent measurement on `csm-retrieval::hybrid::merge_single_list` (`&[(String, f32)]` -> `Vec<(&str, f32)>`, no filter) confirmed it: 102 allocs / 6 090 bytes at n=100 and 1 002 / 61 890 at n=1000, **identical** with `with_capacity` + push — the allocations are the per-item `id.to_string()` downstream, so two PRs (#739, #740) that "removed reallocations" were no-ops.

## Baselines (x86_64)
| Operation | Latency |
|-----------|---------|
| HVec10240 hamming | ~219 ns |
| BHVec10240 hamming (direct dispatch, #597) | ~37.7 ns idle / ~54.5 ns loaded (~2.6–2.75× vs to_hvec path) |
| HVec10240 cosine | ~238 ns |
| Reservoir step 50k | ~136 µs |
| BM25 search 10k | ~113–116 µs canonical `bm25_search/search_10000_docs` (`csm-ref-01`, 2026-10-19, `--measurement-time 3`); the ~406 µs this row previously carried predates the thread-local buffers and adaptive probes |


## CI/CD Patterns
- **A dropped `#[test]` is invisible to every Rust sensor, so the detector has to be textual (2026-10-04, #822)**: `cli_each_subcommand_has_help` sat in `tests/cli_parity.rs` with no attribute, so `-- --list` registered 2 of the file's 3 test bodies and the suite stayed green. No compiler help exists: in a `--test` build rustc does not emit `dead_code` for a private `fn` whose only caller would be the harness, so clippy `--all-targets -D warnings` and `validate.sh`'s `cargo test --no-run` warning scan are both blind to it. `scripts/check-test-attributes.sh` (awk, column-0 `fn` whose attribute block registers nothing and whose name appears in no other non-comment line) now runs in `validate.sh` **with its negative fixture**, because a gate whose failure mode is untested can rot into a pass-for-the-wrong-reason check. Generalize: when a defect class has no compiler signal, the gate is a source scan plus a fixture that removes the thing and asserts the scan goes red.
- **gh multi-account (2026-09-08)**: keyring can hold `d-oit` + `d-o-hub`; after `gh auth switch` the CLI may still 401 on GraphQL. Verify identity with `gh api graphql -f query='{viewer{login}}'` and pin operations with `export GH_TOKEN=$(gh auth token -u d-o-hub)`. Dependabot silently ignores commands from accounts without write access — post `@dependabot rebase` as the repo owner.
- **Branch sync without `gh pr update-branch`** (subcommand absent in installed gh): `gh api -X PUT repos/<owner>/<repo>/pulls/<n>/update-branch`.
- **Dependabot rebase ordering (2026-09-08)**: batch `@dependabot rebase` comments only AFTER all human PRs land (single rebase onto final main). Cargo.lock-group rebases lag workflow-file rebases (dependency resolution); drafts must be `gh pr ready` before any merge attempt.
- **CI queue wedge + rerun refusal (2026-09-08, twice)**: stuck `QUEUED` runs (0 in_progress, 0 completions, >1hr) block required checks; `gh run rerun` refuses them ("workflow file may be broken" — generic for never-started jobs). Remedy: `gh run cancel` all wedged runs, then re-trigger — empty-commit push for human PRs, `@dependabot recreate` for dependabot PRs (`rebase` replies "already up-to-date" and does nothing). Verify with `gh run list --status in_progress` > 0 and a fast workflow (Tooling Guard) completing.
- **Green checks on an empty diff prove nothing (2026-09-18)**: #737 showed 35/35 checks passing against a branch whose commit changed no files (`gh pr view <n> --json files` → `[]`), i.e. the matrix ran against tree == main. Verify the diff before the CI status when triaging: `gh pr view <n> --json files,additions,deletions` first, badges second.
- **A green run per SHA is not a green run per workflow (2026-10-03)**: `gh run list --branch <head>` returns *every* workflow for that commit. #812's `25a5948` had "Tooling Guard: success" and "CI: queued" at the same moment, and reading the first as the second made the PR look blocked-with-green-CI. Filter on `workflowName` (`--json workflowName,headSha,status,conclusion`), and when a merge is blocked, list the still-non-completed contexts from `statusCheckRollup` — that names the job, the run id, and therefore the workflow unambiguously.
- **`mergeStateStatus: BLOCKED` also means draft (2026-10-03)**: on this repo — `branches/main/protection` → 404 and a ruleset with `required_status_checks: null` — a draft PR reports `BLOCKED` with no visible reviewer requirement, and `mergeStateStatus` can flip to `CLEAN` while `gh pr merge` still refuses with *"Pull Request is still a draft"*. Include `isDraft` in the same `gh pr view --json` probe as `mergeable,mergeStateStatus,reviewDecision` before diagnosing protection rules.
- **Regenerate `llms.txt`/`llms-full.txt` in the same branch as the public-doc change (2026-10-03, #813)**: those files embed the public API surface and `Cargo.toml` text, so removing `impl Clone for McpHandler` or moving a cargo feature makes them stale. `scripts/check-llms-sync.sh` runs late inside `validate.sh`, so the drift surfaces as a *second* red on a head that was just fixed — `gh pr diff`-clean commits still fail the gate. Fix: `scripts/gen-llms-txt.sh` in the change branch, not a follow-up.
- **Unit-only coverage understates behavior coverage (2026-09-18)**: `cargo llvm-cov --lib` measured 68.39 % lines / 53.17 % branches on this workspace, while adding `--tests` (the 71 integration binaries, 538 of 1029 test functions) gave 74.33 % / 64.08 %. Report the target set with the number; branch coverage itself needs nightly (`-Z coverage-options=branch`), so the script falls back to line coverage elsewhere.
- **Concurrency on main**: `cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}` — never cancel main pushes.
- **WASM dual-target**: `--target nodejs` for CI smoke, `--target web` for release. **Both must come from one script (2026-09-20)**: CI validated a `--dev --target nodejs` build (4 077 828 B) while the release published `--release --target web` + wasm-opt (656 657 B) and the size gate measured a raw `cargo build` output (1 133 971 B) — three artifacts, none of them the shipped one, so a release-only failure could not fail CI. `scripts/build-wasm.sh <dev-nodejs|dev-web|release-web>` is now the only build definition; use it in workflows, gates and local runs.
- **CI lint scope ≠ mandatory local gate scope (2026-09-23)**: ci.yml's `lint` job *and* `./scripts/validate.sh` both run clippy on the **root package only** (`cargo clippy --all-targets --all-features -- -D warnings`, no `--workspace`); the workspace-wide command exists only in `scripts/harness-check.sh` (`clippy` sensor, `--workspace` flag). That gap let two `manual_range_contains` errors in `csm-core-lib` unit tests go unnoticed by CI and by `validate.sh` while `harness-check.sh all` stayed red on main. When a lint is green in one gate but red in another, diff the **scope** before diffing the code.
- **A gate behind a path filter is a gate nobody hits (2026-09-23)**: the four `perf(...)` PRs in the #737/#739/#740/#754 class each carried a percentage claim with no Criterion output or flamegraph, and none of the measurement machinery fired on them — `benchmark-ci.yml` is paths-filtered, `bench-*` jobs need `detect-changes`. Fail-closed presence checks belong in the always-on `commitlint` job (title/body through env vars, never shell interpolation); keep real measurement gates (`benchmark-ci.yml` thresholds, `scripts/bench-baseline.sh compare`) separate. A presence/shape check deliberately does **not** validate provenance or assert improvement — a hardware-sensitive speed threshold on shared runners fails honest PRs and passes the ones that never ran a bench.
- **Python `strip` gotchas (2026-09-23)**: a string set ending in `\\`+`"` (`"*_\`~#<>|\\"`) drops the backslash entirely — it escapes the closing quote instead of adding the character; build sets with `chr(92)` when in doubt. And `.strip()` is non-greedy across passes: `"` + backtick + `.strip(decorators)` leaves the backtick when a period follows it, so strip decorators and punctuation in **one** call before matching tokens like `target/criterion/...`.
- **A gate that regenerates its subject cannot detect drift (2026-09-27)**: `scripts/validate.sh` ran `scripts/gen-llms-txt.sh`, which rewrote `llms.txt`/`llms-full.txt` in the working tree and exited 0 whatever the committed copies said — so CI stayed green while the committed files still listed `opentelemetry 0.27` / `rmcp 1.7` across the #728/#729 bumps (last regenerated at #714). The check shape is snapshot → regenerate → `cmp` → fail naming each stale file (`scripts/check-llms-sync.sh`); missing inputs must fail instead of becoming an empty baseline, and generator failure must propagate its exit code rather than be reported as success. Fixture tests (`scripts/test-llms-sync.sh`, stub generator, no Cargo) cover those branches. Never hand-edit the generated files — fix the generator or its inputs.
- **Cargo.lock atomicity**: always commit lockfile with Cargo.toml changes or `--locked` jobs fail.
- **Node 20 deprecation**: use Node 24-capable actions (`checkout@v5+`, `rust-cache@v2.9.1+`).
- **Miri timeout**: 60 min minimum for ~220 tests.
- **Action pinning**: `git ls-remote --tags <url>` for exact SHA.
- **Native arm64 runners**: cross-compiled NEON is not tested NEON; `ubuntu-24.04-arm` runs `cargo test -p csm-core-lib` on real aarch64 (PR #599).
- **YAML plain-scalar trap**: `: ` inside single quotes still terminates a plain scalar — double-quote the whole `run:` value.
- **Benchmark under load**: absolute ns shift with load (37.7 → 54.5 ns idle→loaded). Report ratios under identical conditions, never bare absolutes.
- **Stale-binary detection**: cargo silently reuses builds across worktrees sharing a target dir; a result contradicting theory means the wrong binary ran — grep the log for `Compiling csm-memory (path)` before trusting a number.
- **Forced clean A/B**: `touch` changed sources per side, grep the linked lib path, interleave A/B/A/B, record `loadavg`, discard runs during spikes (excluded 281/301 runs at loadavg 2.7).
- **Deterministic test graphs**: hash-based pseudo-random edges (not ring/wrap successors) model association graphs realistically and reproduce across branches — ring graphs understated BFS wins ~7×.
- **A memory model has a valid range, not a slope (2026-09-21)**: the bytes-per-concept fit was linear within 0.29 % at 100k but under-predicted the measured 500k point by 15.6 % (2.80 GB actual vs 2.36 GB predicted) — publish the measured points and the fit's domain; a single slope extrapolated to 10M is a lower bound, not a claim.
- **Storage medium dominates latency gates (2026-09-11)**: `local_persistence_roundtrip_p50_under_20ms` measured 1.2 ms on RAM-backed `/tmp` and 13.9 ms on ext4 for the same revision, and 24.47 ms on the CI runner — main run 34610334012 failed the 20 ms ceiling with no code change. The CI `test` job now mounts tmpfs at `/tmp` so the gate measures a fixed medium on the path the suite already uses (the path validator accepts absolute paths only under cwd or `/tmp`, so `TMPDIR=/dev/shm` breaks export/import tests). A "20x regression" that appears only in CI is usually a different filesystem, not slower code.
- **A mitigation applied to one job is not applied to the second job running the same suite (2026-09-23)**: ci.yml's `lint` job finishes with `bash scripts/validate.sh`, which itself runs `cargo test --all-targets --all-features` — the same `local_persistence_roundtrip_p50_under_20ms` gate as the `test` job, but `lint` had no tmpfs mount, so run 35846414646 failed it with zero Rust diff (the `lint` step before it, Format/Clippy/Skill-format, all passed). When a gate fails with no code change, check whether **every** job that executes the suite carries the mitigation, not just the job named after it.
- **Scheduled-workflow blindness (2026-09-12)**: "latest CI green" checks that only look at ci.yml hide weeks-old reds — fuzz.yml's scheduled full run failed six consecutive Sundays (08-02 → 09-06) because the nix devshell pinned a stable toolchain while `cargo fuzz` needs nightly (`-Zsanitizer=address`), and PR-time fuzz-short is paths-filtered so normal development never sees the job. Sweep every workflow's *latest* main run. Fix shape: drop nix from the fuzz jobs, reuse ci.yml's pinned `setup-rust-toolchain` action with `toolchain: nightly` + `cargo install cargo-fuzz --locked` (PR #690); validate via `workflow_dispatch` (run 34709772141 green) instead of waiting for the next Sunday.
- **Release wait-for-ci ceiling drift (2026-09-12; third occurrence 2026-09-24)**: CI duration grows with the suite; the Release guardrail's `MAX_WAIT=1800` expired in 8 runs (09-07 → 09-09) while CI itself was green every time. Raised to 2700s with job `timeout-minutes: 55` (PR #690). It drifted again on run 36031855839: the wait-for-ci job sat for the full 2700s while main CI on the same SHA (`31f793f`) stayed `queued` for ~40 min on a saturated runner pool and only started at ~2700s — the polling loop could not distinguish "CI is slow" from "CI has not been scheduled", and its queue-starvation recovery (`gh run rerun` at `QUEUE_THRESHOLD=600`) cannot help because a *queued* run has nothing to re-trigger. Publishing steps were correctly `skipped`, so no release leaked. Third occurrence ⇒ stop raising the ceiling and migrate `wait-for-ci` to a `workflow_run`-triggered design (the earlier prescribed fix), which is event-driven and has no ceiling to drift.
- **Polling a gate is a ceiling you will raise forever; migrate to the event (2026-09-30)**: `release.yml`'s `wait-for-ci` ceiling went 1800 → 2700s and was abandoned a third time on run 36031855839 (main CI sat `queued` ~40 min on a saturated runner pool) because a poll cannot distinguish "CI is slow" from "CI was never scheduled" — and a queued run gives `gh run rerun` nothing to do. The fix is not a bigger `MAX_WAIT`: the release now triggers on the *completion of the CI workflow* (`workflow_run` on `ci.yml`, `types: [completed]`, `branches: [main]`), releases exactly `github.event.workflow_run.head_sha` (the commit whose CI passed) instead of whatever `github.sha` points at when the job starts, and gates the job on `conclusion == 'success'` plus `head_repository == github.repository`. A manual dispatch keeps the fail-closed rule with one query instead of a 45-minute loop. Rule: when a polling gate can only be kept alive by raising its ceiling, replace the trigger with the completion event of the thing you were waiting on. Verified post-merge the same day (PR #796): CI on the merge SHA finished `success` and release run 36746741481 fired with `event: workflow_run` (`validate` success, every publish job `skipped` because tag `v0.3.8` exists, no `push`-triggered run for that SHA), and the dispatch path passed its single-query guard — log line `CI on 8c1f864d…: status=completed conclusion=success`, then `Tag v0.3.8 already exists; skipping release.` (run 36746882951).
- **setup-rust-toolchain v2.0.0 deny-warnings cascade (2026-09-13)**: v2.0.0 replaced the `RUSTFLAGS="-D warnings"` default with cargo *config* `CARGO_BUILD_WARNINGS=deny`. Builds that set their own `RUSTFLAGS` (cargo-fuzz `--cfg fuzzing`, `cargo miri setup` sysroot) previously *replaced* the action's env and escaped deny — config-level deny cannot be escaped, so both jobs went red on warnings that are inherent to those tools (cargo-fuzz's snake_case `[[bin]]` names trip the kebab-case lint; miri's generated sysroot emits `unused dependency sysroot`). Fix: job-level `CARGO_BUILD_WARNINGS=allow`. Facts: valid levels are `warn`/`allow`/`deny` — **`none` is rejected** ("could not load config key", run 34753920773); the key is respected only by cargo ≥ 1.97, so stable-toolchain jobs ignore it. Neither affected job runs on ordinary PR CI (fuzz paths-filter; miri/mutation gated on `rust_src`), which is why #696 shipped green — after merging major bumps of setup-* actions, `gh workflow run` the gated workflows manually.
- **Dependabot double scope (2026-09-17)**: `commit-message.prefix: "chore(deps)"` plus `include: "scope"` yields `chore(deps)(deps): …`, which fails `scope-enum` wherever a title is linted. Set `prefix` to the bare type (`chore`, `ci`) and let `include: "scope"` add `(deps)`.
- **PR-title checks keyed on `github.actor` misfire after `update-branch` (2026-09-17)**: the guard `github.actor != 'dependabot[bot]'` skips Dependabot PRs only while the bot is the last actor; a maintainer running `PUT /pulls/<n>/update-branch` makes `github.actor` the maintainer, so the bot's title gets linted and fails. Key the exemption on `github.event.pull_request.user.login`.
- **`lock file needs to be updated but --locked was passed` on a bot PR (2026-09-17)**: this is a stale base, not a real failure — the branch predates a lockfile-affecting merge on main (job dies in ~20 s, #724). `PUT /pulls/<n>/update-branch` and re-run; do not touch the dependency.
- **Parallel lib tests race on process-global env (2026-09-13)**: `cargo test --lib` runs test threads concurrently; `unsafe { std::env::set_var/remove_var }` pairs in different tests of the same binary interleave, so one test's `remove_var` lands between another's `set_var` and the code under test. The openai embedding tests "tolerated" the race by accepting either outcome; the voyage tests asserted strictly and failed intermittently. Fix: one `static ENV_TEST_LOCK: Mutex<()>` held across the whole set→call→remove span (PR #700). Don't write SAFETY comments claiming single-threadedness under cargo's default test harness.

- **A validator nobody invokes is dead weight, and a "keep in sync" comment is not a check (2026-09-30, wave-32 exit pass)**: `scripts/validate-workflows.sh`, `validate-git-hooks.sh` and `validate-links.sh` have zero callers in `validate.sh`/CI/hooks; `scripts/test-llms-sync.sh` and `test-version-sync.sh` exist as negative fixtures but no gate runs them, so their own regressions would go unnoticed; and `ci.yml`'s `test-workspace-crates` matrix (`ci.yml:202-241`) is a hand-written crate list guarded only by a comment, so a new `crates/*` member silently skips CI. Audit gates by grepping for **callers**, not for the script's existence: a check is real only when a workflow, `validate.sh`, or a hook invokes it, and a fixture is real only when something fails if the fixture passes for the wrong reason.

- **Gate the local suite to the medium CI actually uses (2026-10-01)**: `local_persistence_roundtrip_p50_under_20ms` measures the storage medium, not the code — 19.4-27.8 ms on this box's disk-backed `/tmp` against its 20 ms ceiling (flaky in both directions), while `TMPDIR=/dev/shm` — the RAM-backed equivalent of the CI job's `mount -t tmpfs /tmp` — gives 4.6-6.4 ms every run. Pointing `TMPDIR` at `/dev/shm` for the *whole* gate breaks the build instead: rustc writes link temporaries there, and a 7.8 GB tmpfs cannot hold parallel `--all-features` links (`ld: No space left on device`). Build with the disk temp dir, run tests with the RAM one. And when the host disk fills during linking, that is environment, not code (LEARNINGS 2026-09-17/23): `cargo clean` removed 83 GiB here and restored the box — record the deviation, keep the gate, and let CI be the gate of record.

- **`--all-targets` is package scope, not workspace scope (2026-10-01, PR #804)**: `cargo check --all-features --all-targets` and `clippy --all-targets` compile *the selected package's* targets — the root package when nothing else is selected. A field addition to `csm-traits::AbsenceEntry` therefore compiled clean locally while `crates/csm-persistence/src/persistence.rs`'s unit-test initializer failed in CI's workspace matrix ("missing fields `namespace` and `namespace_revision` in initializer of `AbsenceEntry`"). Same shape as the lint-scope trap recorded 2026-09-23. When a change crosses a crate boundary, compile the dependents before pushing — `cargo test -p <crate> --all-features [--no-run]` for each reverse dependency, or `cargo test --workspace --all-features --no-run` (slow on a small box: one 40-minute attempt here timed out mid-flight; re-running resumes from the cache instead of trusting a single timeout).

- **A freshness gate must filter generated symbols by shape, not by today's literal names (2026-10-02, PR #809)**: `scripts/check-wasm-freshness.sh` stripped only the pre-hash closure-helper spelling (`wasm_bindgen__convert__closures_____invoke__…`), so when wasm-bindgen started emitting crate-hash-prefixed declarations (`wasm_bindgen_847cf8bb5373c819___convert__closures…`) `main` went red on a diff of exactly three compiler-generated helpers. The environment split is what makes this class dangerous: this workstation's wasm-pack 0.15.0 still emits the old names and passed locally, while CI's nix wasm-pack emitted the new ones — the gate was green on the machine that wrote it. Pin the filter to the declaration's *shape* (`^[[:space:]]*readonly wasm_bindgen(_[[:xdigit:]]+)?__+convert__+closures__+invoke__`), never to one toolchain's spelling, and keep everything else (`InitOutput` members, `__wbindgen_*` ABI signatures, public exports) compared so real API/ABI drift still fails. Corollary: when only one environment reproduces the generated names, the regression fixture has to come from that environment (the failing job's log), not from the local build.
- **A path-filtered gate protects only the inputs listed in its filter (2026-10-02, PR #809)**: the `wasm` job's PR filter was `^(crates/csm-wasm/|src/wasm|wasm/|Cargo\.(toml|lock)$)` — `src/wasm` is a prefix that matches `src/wasm.rs` and nothing else under the root crate, yet `crates/csm-wasm/Cargo.toml` depends on the root crate with feature `wasm`, so any root `src/**` change can alter the shipped bindings. #804 changed root sources, no PR ran WASM coverage, and the breakage surfaced only on the main push (where every job runs) — green PRs on path-filtered jobs are not coverage. Enumerate every input that can change the artifact — the crate the package depends on, the gate/build/size-gate scripts themselves, the workflow file — and prove each with a one-file-per-case regex matrix.

- **A `pull_request` gate reads the body captured when the run was created (2026-10-02, PR #808/#800)**: `scripts/check-perf-pr-evidence.py` receives `${{ github.event.pull_request.body }}`, so editing the PR body *after* the run starts does not re-evaluate it — both PRs kept failing with `missing '## Performance Evidence' section in the PR body` on runs whose payload predated the edit, even though the corrected body already passed the same script locally. `gh run rerun <id> --failed` refuses while the run is still in progress (`its workflow file may be broken` is the generic message for a not-yet-finished job), so the deterministic remedy is an empty commit — `git commit --allow-empty -m 'chore(ci): re-run …'` — which creates a fresh event and payload. Patch the body before pushing, or budget one extra cycle.
- **Interleaved micro-benchmarks need a control workload and an alternating run order (2026-10-02, PR #800)**: the first A/B on `HVec10240::permute` ran nine rounds "main then branch"; `permute(320)` — a path the diff never touches — came out ~10 % "faster" on the branch, i.e. drift between the two halves of a round was being attributed to the change. Re-running six rounds with the order alternated (ABBA) removed the bias and left a sign-consistent 1.4x win on `permute(0)` while the control oscillated around parity (a ~5 % build-level offset, reported next to the effect rather than ignored). Pair every load-coupled claim with an untouched control workload, alternate which side runs first, and publish the control's offset.

- **A check that no *required* check runs is not a gate (2026-10-03, #817)**: `GitHub Pages` builds `cargo doc --no-deps --all-features` and inherits `CARGO_BUILD_WARNINGS=deny` from `actions-rust-lang/setup-rust-toolchain`, but nothing in the required set ever ran `cargo doc` — so one clap doc line that rustdoc reads as a broken intra-doc link failed the docs deploy on **four consecutive main pushes (`aa4f9ab`, `2fc421b`, `3a44c29`, `4064af9`) while every PR showed CI green**, and the site has not deployed since `8bb4521` (2026-09-09). rustdoc warnings are invisible to `clippy --all-targets` and to `cargo test` — neither builds documentation. Mirror every non-required workflow's compile step into `scripts/validate.sh`; the added stage is `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`, and CI runs `validate.sh` at `ci.yml:575`, so the next such warning fails the PR that introduces it. Treat "green PR, red main" as evidence of a *coverage* hole in the local gate, not a flaky runner.
- **A text-only doc-comment regression can be armed by a *tooling* major bump, months later (2026-10-03, #817)**: the offending line — `Embedding provider: 'hdc', 'fastembed[:model]', …` — landed in `b4bed50` (ADR-0069) and sat warning-free for weeks; rustdoc parses `fastembed[:model]` as an intra-doc link and emitted `unresolved link to ':model'` as a **warning**. Pages only broke at `aa4f9ab`, the push that bumped `actions-rust-lang/setup-rust-toolchain` **v1.17.0 → v2.0.0**, which is what sets `CARGO_BUILD_WARNINGS=deny` and promoted that existing warning to a hard error. So "this diff caused the failure" is the wrong question when a lint becomes an error: audit which *toolchain/action* version the failing job resolves, `git log <green-sha>..<red-sha> -- <workflow file>`, and diff the tool versions before reading the code diff. A doc line also has two renderers with opposite rules — clap prints it verbatim in `--help` (so backticks would be *visible* characters) while rustdoc treats it as markdown (so `[]` become links) — verify both, and prefer prose with no link-significant characters.

- **A mutant the profile cannot compile is reported `MISSED`, not "uncovered" (2026-10-03, #817)**: the CI mutation job runs `cargo mutants … -- --lib` with **default features**, `mcp` is not one of them (`Cargo.toml`: `default = ["cli", "persistence", "parallel"]`), and both `chaotic_semantic_memory::mcp` (`src/lib.rs:57`) and `crate::cli::mcp` (`src/cli/mod.rs:6`) are `#[cfg(feature = "mcp")]`. So `src/cli/mcp.rs:42: replace tests::serve_ttl_interval -> u64 with 0` came back MISSED in 54 s — which reads as "the tests are weak" — while the true statement was that the job never built that code. Adding `--features chaotic_semantic_memory/mcp` flipped both helper mutants to CAUGHT and cost a base build in the 146–183 s range on a target that had not linked `rmcp`/`axum`/`tower`. Before writing a test to kill a survivor, ask whether the profile compiles the line at all: run `cargo test --lib -- --list | grep -c <module>` with and without the feature — a count of 0 vs N is the whole diagnosis in two commands. Read the *score line*, not the badge: the CI evidence here was one grep away (`total=9 caught=1 missed=3 unviable=5 score=25.0000%`), and the MISSED list named the uncompiled file itself. Corollary gate: a new feature-gated module must be added to the mutation profile's features or recorded as never mutation-tested, otherwise the gate reports silence as failure.
- **A `--build-timeout` sized for incremental mutants kills a first-run cold build (2026-10-03, #817)**: the fast profile sets `--build-timeout 150` because ordinary in-diff mutants rebuild one file (~54 s observed). Enabling an extra feature makes the *baseline* build link `rmcp`/`axum`/`tower` on any runner whose `target/` cache never saw them, and the same 150 s bound that is generous per-mutant is too tight for that one-off. When widening a gate's feature set, budget for the cold base build explicitly (raise the bound, **and** warm it before the run) instead of discovering it as a build-timeout red: doing both here (bound 150 → 420, plus a `cargo test --lib --no-run --features …/mcp` step ahead of the run) is what the CI evidence supports — after warming, one file touched and both feature-enabled test binaries relinked in 39 s, so the raised bound is cold-cache headroom rather than the normal per-mutant cost.

- **A new `pub` export makes `llms.txt` stale, and CI's lint job fails on it (2026-10-04, #821)**: `scripts/check-llms-sync.sh` snapshots `llms.txt` + `llms-full.txt`, regenerates them with `cargo llms-txt`, and compares — so adding one public item (`mcp::serve_with_shutdown`) makes the *committed* files wrong-by-construction. The head failed at the `lint` job's `LOC gate` step (`ci.yml:587` runs `bash scripts/validate.sh`) with `stale generated file: llms.txt`, while clippy, the tests, ADR parity and the LOC gate all passed locally. The gap was mine, not the gate's: I ran the individual checks I expected to matter and skipped `validate.sh` because it is slow on this box. When a change adds, removes or renames anything in the public API surface, run `bash scripts/check-llms-sync.sh` before pushing (it is minutes, CI is longer) and commit the generated delta as its own commit so the review diff separates hand-written from generated.

- **A ledger written in prose asserts what you believed, not what happened (2026-10-05, #851 round 8)**: `GOAP_STATE.md`'s `queued_actions_count` comment recorded `10 → 9 → 8 → 7` as #837/#838/#836 landed, and round 7's PROGRESS repeated it. `git show <commit>:plans/ACTIONS.md | grep -c '^  - name:'` returns **10** for all three of those commits *and* for `6ec3cf6` — no removal happened until `77bd5f0`, two merges and a day later. The number that was supposed to be the drift *sensor* was itself the drifted artifact, because it was typed from memory. Any claim about history gets re-derived from the object (`git show`, `git log -S`, `statusCheckRollup`), never from the file that records it; and the count is now asserted by a gate rather than a comment.
- **`$?` after a pipeline is the last stage's exit code (2026-10-05, #840)**: `bash scripts/validate-links.sh | tail -8; echo $?` printed 0 for a validator that reports 5 broken links, and I was about to record "the link gate is fail-open" — a fabricated defect that would have sent the next session to fix a non-problem. Re-run with no pipe (`bash scripts/x.sh >/tmp/o 2>&1; echo $?`) and it is `rc=1`. Same trap as the empty-grep RC bug: the shell reports the *foreground pipeline's* last command, so any measurement wrapped in `| tail`/`| head`/`| grep` needs `PIPESTATUS[0]` or no wrapper at all.
- **Specify a gate's direction from the failure that actually occurred (2026-10-05, #851)**: I briefed the queue/tracker gate with "every queued action's `effects:` key must be declared in `world_state`". On `83e9a6c` that flagged **8 of 10** effect keys — because a pending action's effect is by definition not held yet, and pre-declaring each as `false` just relocates the drift to "flag says false, reality says true". The bug that happened was the inverse: a queued action whose effect the state file already reports `true`, plus an `action_last_completed` naming an action still in the queue. Run a candidate check against the current tree *before* writing its fixture: a check red on the majority of legitimate live entries is the wrong check, not a strict one.
- **A silent auto-merge is not a verified merge (2026-10-05, #847 onto #854)**: both PRs appended a block to `scripts/validate.sh` before `echo "Validation complete."` and both edited the `lint` job in `ci.yml`; the rebase reported no conflict and moved on. Two blocks landing in the same region is exactly where a *semantic* fail-open hides — the wiring vanishes, the file still parses, and the gate simply never runs. After any rebase of a gate-wiring PR, grep the merged file for **each** expected caller (`check-skill-catalog.sh` at `:235`, `validate-workflows.sh --check` + fixture at `:297-303`) and re-run both PRs' fixtures on the new base; only then push.
- **A gate that needs a credential must be handed it in the workflow, and a probe in front of the real call is a second way to be wrong (2026-10-05, #855 self-roast)**: `check-goap-queue-issues.sh` skipped its tracker half whenever `gh auth status` failed, and nothing in `.github/workflows/` set `CSM_GOAP_QUEUE_REQUIRED=true` or granted `issues: read` — so STALE/UNQUEUED, the whole reason the gate exists, would have printed `SKIP — NOT A PASS` on every CI run forever. Writing the skip is necessary and not sufficient: the required-check must be *armed* in the job that runs it, and job-level `permissions:` **replaces** the workflow-level block rather than merging into it, so adding `issues: read` without restating `contents: read` breaks `actions/checkout`. Drop the auth probe: `gh auth status` is a second, independent path to "unreachable" and can fail on a runner whose token answers `gh issue list` perfectly well — decide from the call you actually need, and carry its stderr into the reason string.
- **`rc=0` is not a payload: an API-driven gate must type-check its input before reading rows (2026-10-05, #851)**: a proxy error page or a truncated body returned with exit 0 parses to zero issues, and zero issues means "nothing is stale and nothing is unqueued" — a *pass* built out of a failure. `jq -e 'type == "array"'` before iterating converts that into the loud skip it should have been; the same applies to any `--limit`-bounded query, which is why an absent queued issue in this gate is an error rather than an assumption of OPEN.
- **Squash-merge invalidates SHA-ancestry tests (2026-10-30)**: `git merge-base --is-ancestor f5298b54 origin/main` reads NO even though that fix is in `main`, because #947 squashed and the branch commits exist only locally (Rule 12 keeps them). Content ancestry is the valid test — `git show origin/main:<file> | grep -n "'workflow_dispatch'"`. Short SHAs are not query inputs either: a fabricated `--head_sha` filter returned an empty run list and read as `no runs exist`.
- **Two workflows on one completion event cannot read each other's verdicts (2026-10-30, #953)**: `release.yml` and `pre-release-gate.yml` both trigger `workflow_run: [CI] … branches: [main]`, so a one-shot `gh run list --workflow=pre-release-gate.yml` inside release `validate` samples a sibling that is ~1 min into a ~4½-min run. Either bound a wait (fail-closed, loud) or re-key the trigger to the gate itself — and note that re-keying trades a loud refusal for *no run at all*, which is the noisier failure only when someone is watching.
- **A jobless workflow run is a rejected expression, not a skipped job (2026-10-22→10-30, measured)**: 69 consecutive `Release` runs had `total_count == 0` jobs, `updated_at == run_started_at`, `conclusion: failure`, and no annotation on the PR — GitHub rejects double-quoted string literals inside `if:` *before* scheduling, and PyYAML loads the file happily. `gh pr checks` cannot see any of it; `…/runs/<id>/jobs` returning `jobs: []` is the only cheap tell, which is why `scripts/check-actionlint.sh` is a required local gate.
- **A step body behind a success-gated job has no CI coverage at all (2026-11-05, #1011)**: `release.yml`'s CLI-matrix step wrote multi-line JSON into `$GITHUB_OUTPUT` as a bare `echo 'json=%s'`, which the runner parses as five `key=value` lines and truncates at the first newline — so `fromJSON(needs.…outputs.…json)` yielded garbage and every matrix target failed. The bug landed in `fdc40ef4` (#1001) and stayed invisible because `validate` runs only on a successful CI push, so the downstream steps never executed in CI, and `actionlint` lints expressions and `if:` syntax, not what a `run:` block writes. The OutputFile contract needs one `key=value` per line, or `key<<DELIM`/`DELIM` for a value with newlines. Consequence for testing: the fixture must **extract the step body from the workflow** and replay it against a temp `$GITHUB_OUTPUT` — a hand-written copy of the step tests the copy, not the shipping code — and must re-apply the runner's parse rules plus a negative control that runs the pre-fix form, so a fixture that only proves the happy path can't go vacuous.
- **A fixture's mutated branch is the one that hangs (2026-11-05)**: the matrix fixture's `$GITHUB_OUTPUT` parser had a `while` loop missing `i += 1` on the plain `key=value` arm. The fixed workflow never reaches that arm, so the fixture passed; only the negative control looped, and it looped until the timeout — which reads as "slow", not "broken". Bound every negative control and assert the exit code (`rc 1` in ~1s, not `rc 124`): a control that never terminates is an unfixed fixture, and "it printed ok once" is not evidence the failure path works.

## Codacy
- **`.codacy.yml` `exclude_paths` is the sanctioned unsafe escape hatch**: SIMD hot paths with SAFETY comments go in `engines.opengrep.exclude_paths` — never dashboard `AcceptedUse` suppressions (un-reviewable, vanish from dashboard).
- **Safe-function restructure dead end**: removing `#[target_feature]` forces every intrinsic call into its own `unsafe` block — MORE flagged sites. Keep `unsafe fn` + `#[target_feature]`; exclude the file.

## Feature-Gating / Disabled-Capability Contracts (ADR-0094)
- **No false success on disabled features**: record config and reject at `build()` with `UnsupportedOperation`; fallback facades return `Err`, never `Ok`/empty. Idempotent no-ops (`without_persistence()` when already off → `self`) are fine.
- **Gate tests, don't inherit fake success**: every test exercising a disabled feature needs per-test `#[cfg(feature = "persistence")]` or a file gate — CI's `--all-features` and lean matrix never compiled un-gated tests. Verify with full `cargo test --no-default-features` (all targets) + `required-features` on examples.
- **Disk-full ≠ test failure**: `cc: No space left on device` under `--all-features` is environmental; `CARGO_PROFILE_TEST_DEBUG=0` shrinks linked test binaries.
- **Mutation note**: `#[cfg(feature)]` on a test also gates its doc — keep one rationale comment per assert.
- **A target-independent feature leaks host-only deps into the wasm32 check (2026-10-03, #813)**: moving `tokio/signal` from the `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` table onto the `cli` feature broke `cargo check --target wasm32-unknown-unknown --features wasm` with 48 `mio` errors — `cli` is in the **default** feature set, so the wasm32 build turns it on and pulls `tokio → mio/net`, which has no backend when both `cfg(unix)` and `cfg(windows)` are false. The `wasm` CI job stayed green the whole time because it builds `-p csm-wasm` with `default-features = false`; only `validate.sh`'s wasm stage exercises the default-set leak. Gate: after any dependency-feature change run the wasm32 default-set check, and never delete a rationale comment that documents this hazard (the one that was deleted predicted the failure verbatim).

- **A new config knob is only proven when a test observes its *effect* (2026-10-03, #817)**: `enable_ttl_cleanup_in_long_running_commands` threads a user `u64` through CLI and MCP into a background task, and every intermediate hop (`McpConfig` field → handler builder → framework field) is assertable without the reaper ever running. The discriminating assertion is a *raw stored-row count*: `fw.singularity().read().await.len("_default")` going 1 → 0 with no `purge_expired` call proves the task deleted something — probe-time reads filter expired entries out, so any query-based assert would pass while nothing was ever removed. Put that effect test at the shared constructor (`create_framework_with_ttl`, which both entry points call), then cover each path's *own* hop separately — the MCP test asserts `fw.cleanup.is_some()` because the last hop (config → handler → framework) is what is unique to MCP — and add the off-state pair: `cleanup.is_none()` **plus** a provably `is_expired()` row still in `len()`, so "off" is measured the same way "on" is. State the default's meaning in the test name too: `0` means off, so an upgrade cannot silently start deleting user data.
- **An unbounded `u64` config input is not automatically a panic (2026-10-03, #817)**: `--ttl-cleanup-interval` is a user-controlled `u64` handed to `tokio::time::interval(period)`, and the reflex was to clamp it like the TTL seconds. Read the callee instead: tokio 1.53.1 resolves an out-of-range period via `checked_add(period).unwrap_or_else(Instant::far_future)` (`src/time/interval.rs:478`), so the deadline saturates and the reaper simply never fires. Prove the boundary against the built binary (`csm watch --ttl-cleanup-interval 18446744073709551615` exits clean) and record *why* no clamp is needed, rather than adding dead validation that a later reader must re-derive.

## PR Triage / Jules Bot
- **No impact = close**: empty research PRs (zero file changes) close as no-op; duplicates close as `superseded by #<keeper>`.
- **A bot re-files findings that were already measured and closed (2026-10-03, #814 vs #800)**: `gh pr list --state open` cannot see a closed predecessor, so grep the roast records for the *symbol* before writing a fresh verdict — `grep -rn 'permute' plans/PR_ROAST_*.md` turned #814's "3-line perf win pending merge" into "the same `HVec10240::permute` zero-shift branch, measured on 2026-10-02 and closed as no-impact" (direct call 81.7 → 57.3 ns, caller path `text_encoder/encode_short` 2 684 → 2 734 ns = noise). New task id and new branch name each time; the resubmission was also *less* complete than the original (it dropped the bench and the `permute(10240)` identity assertions) and repeated the refuted mechanism claim. Rule 17: a resubmission must bring the demanded evidence, not restate the claim. Check a perf claim's mechanism sentence against the code independently of CI — `permute` returns `Self` by value, so no early return can make a 1 280-byte copy disappear.
- **`map().collect()` over `TrustedLen` is already single-exact-alloc (2026-09-22, PR #754)**: 4th Jules "pre-allocate capacity" perf no-op. Counting-allocator probe: `vec.into_iter().map(...).collect()` vs `Vec::with_capacity(len)` + push are byte-identical (257 allocs / 11 264 B) because `Map` over `vec::IntoIter` is `TrustedLen` — `collect()` reserves exactly `len` once. Only `filter_map` (size-hint lower bound 0) and `HashSet::new()` growth show real deltas (~13 allocs / ~12 KB growth chain at n=256), and those sit next to the 257 `String` clones such rewrites always keep. Reject on sight: `with_capacity(len.min(cap))` then pushing `len` items before `truncate` reallocates exactly in the case it claims to fix. Adjudicate with allocation counts first, demand criterion numbers for any claim beyond that.
- **Dead-copy fixes (2026-09-12, PR #689)**: bot perf PRs can patch the copy nothing executes — the 09-07 shim dedup covered bm25/rerank but left `hybrid` dual-compiled; #689 "fixed" only `crates/csm-retrieval/src/hybrid.rs` while the CLI runs the root copy, and the only bench harness benches the root too. Identify which copy production executes before judging a fix. Also: `select_nth_unstable_by(top_k) + truncate(top_k)` is semantically equivalent to `(top_k - 1) + truncate(top_k)` — an "off-by-one fix" claim needs a delta test or criterion evidence (AGENTS.md perf-evidence rule), and changing the boundary means updating the boundary test's rationale comment.
- **Shim dedup hygiene (2026-09-13, PR #704)**: when converting a root module to a re-export shim, `git rm` the root test file in the same commit — #647 skipped that and left `src/retrieval/bm25/tests.rs` orphaned on disk, where it drifted 13 lines from its crate twin. Also check the crate's flat re-exports cover every formerly-root-public symbol: `compute_weights` was `pub` in the private `hybrid` module but missing from `csm_retrieval`'s exports, making the root copy the only reachable one — the `#[allow(dead_code)]` on a `pub fn` of a private module is the smell that flags exactly this.
- **A correct PR is not a no-op PR — separate the two axes (2026-09-24, PR #763)**: `merge_single_list` defers min-max scaling until after top-k. The monotonicity argument is sound (weights are strictly positive, 0.1–0.9) and an equivalence probe proved it: 186 (N,k) cases with ties/negatives/duplicates → 0 subset mismatches, 90 full-output comparisons → 0 value/order mismatches, `worst_abs_diff=0e0` — **bit-identical**, unlike the #737/#739/#740/#754 class which were wrong or provably zero-delta. But the interleaved timing probe swung **+26 %/−20 % with no consistent sign**, because the dominant cost is `select_nth_unstable_by` + the per-element `String` alloc, neither touched. Adjudicate correctness and impact as two independent verdicts: a parity claim is provable by reading plus a throwaway harness, an impact claim only by measurement on `csm-ref-01` (shared hosts sign-flip at ±25 % — the same class as "Benchmark under load"). A FLOP-count reduction inside a function dominated by allocation and partitioning is not a speedup. Also: when the diff makes a *correctness* argument, demand the regression test that locks it (this PR added none) — that test is worth more than the bench. And the `k == N` case skips the partition entirely, so deferring scaling there is a pure small regression: guard `k >= n`.
- **PR author can't formally review (2026-09-12)**: GitHub rejects `--request-changes`/`--approve` from the account that authored the PR ("Review Can not request changes on your own pull request") — post the roast as a plain `gh pr comment` instead.
- **Duplicate swarm detection (2026-09-04)**: bots file near-identical PRs (same base blob + hunk). Detect via `gh pr diff` overlap; keep one (green > mergeable, fewest unrelated files, compat wrapper kept, newest branch). Reusable workflow: `.agents/skills/pr-roast-triage/SKILL.md`.
- **Draft gate (2026-09-08)**: Jules PRs arrive as drafts — merge fails with `mergePullRequest: still a draft`. Check `isDraft` + `mergeStateStatus` (`BEHIND`/`BLOCKED`/`CLEAN`) in every triage pass.
- **Title+body honesty pair (2026-09-08)**: retitling without rewriting the body leaves an honest title over a dishonest description — full body rewrite via REST (`gh api -X PATCH .../pulls/<n> -f body=...`) in the same pass. Verify the real delta with `gh pr diff <n> --name-only`; a stale local `origin/main` phantom-adds files to three-dot `git diff` stats — trust the API's `changed_files`.
- **Doc-comment stripping (2026-09-07)**: near the 500 LOC gate, bots strip docstrings to fit code. Correct pattern: extract child submodules (`hyperdim_binary_serde.rs`, PR #670), preserving 100% of comments.
- **Distinguish doc-comment *rewording* from doc-comment *loss* before roasting (2026-09-25, PR #767)**: #767 stripped 21 doc lines and looked like the classic comment-stripping violation, but a `grep -c "ADR-0094"` on both sides returned **3 → 3**: the rationale was rewritten tersely, not deleted. The real loss was narrower and specific — the `#[cfg(feature = "persistence")]` contract prose ("Only available when…", "is a no-op since persistence is already unavailable") on ~7 methods. Count the *knowledge* that survives, name the exact contract text that doesn't, and don't overstate it as knowledge loss. Meanwhile the substantive verdict was a keeper: `with_chaos_strength` passed `NaN`/`±∞`/out-of-range straight to the reservoir, and the fix clamps. A PR can violate the rubric on docs and still be right on code — say both, and name which one blocks.
  - **A surviving ADR tag is not a surviving contract (outcome, same PR)**: the author's rework kept all three `ADR-0094` mentions and the no-op semantics (one arm better than main), but condensed away the two sentences that state *behaviour*: the pool-size clamp/default (`clamp(1, MAX)`, default 10 — verified at `framework_builder.rs:205`/`:68`) and "`build()` rejects the configuration with `UnsupportedOperation` rather than silently discarding it" (verified at line 393). Grep counts measure tag survival; **the test is whether each removed sentence describes code, and you check that against the code, not against the diff**. Restore the behaviour, not the line count — and when the gate marker is redundant with a `#[cfg]` attribute on the same item, say so instead of restoring it for symmetry.
- **An `unsafe` bound enforced by convention is a future memory-safety bug (2026-09-25, PR #769)**: `get_unchecked` in the LSH projection is correct *today* — `bit_pos` comes from `random_range(0..HVec10240::DIMENSION)`, so `byte_idx >> 3 < 1280`, and the branch requires `bytes.len() >= 1280`. But `LshIndex<H: Hypervector>` is generic and the SAFETY comment hardcodes the literal 1280 while `Hypervector::DIMENSION` is only a trait constant (`hyperdim_ops.rs:17`). Both current impls are 10240, so green CI proves nothing about the next one: a future impl with a different dimension turns this into an **out-of-bounds read**, not a perf regression. For every `get_unchecked` in a generic fn, ask whether the bound is type-enforced (`H::DIMENSION`) or merely currently true, and demand the former.
- **Self-contradicting evidence tables close a PR faster than a bad diff (2026-09-25, PR #768)**: the "measured" table listed latency 64.66 ns → 7.12 ns ("~9x faster") next to entropy/distribution/recall all marked **"Not measured"**, under a `[FALLBACK — outside this run window]` citation, while 10 arXiv/Crossref scratch scripts went to the repo root. Nothing about the idea is wrong — the *packaging* is. Roasting this costs one comment: strip the scratch, verify the paper or declare it unattributed, add a distribution check, and the resubmission is reviewable. Close as submitted, not as rejected.
- **A passing evidence gate proves *shape*, not *coverage* (2026-09-25, PR #763)**: `scripts/check-perf-pr-evidence.py` verifies the PR body has a `## Performance Evidence` section naming a baseline, an artifact and a before/after pair. It never runs the bench, so it cannot tell whether the cited benchmark executes the **changed code**. #763 defers scaling in `merge_single_list`, but the cited `merge_results_N1000_K20` passes both lists non-empty, so `merge_results` takes its `HashMap` path and the helper is never called — the "after" number (92.5 → 93.3 µs) was *slower* because it timed unrelated code. Trace the bench id to the change before accepting it (`benches/<file>.rs` → the guards it hits), and treat a worse "after" as evidence *against* the claim. The gate now prints what it accepted (`shape OK — benchmark ids: …; artifact: …`) plus a one-line scope warning, so the log shows the claim being made. Also: evidence in a **commit message** satisfies nothing — the gate and a reviewer read the PR body, so a commit-message `## Performance Evidence` section is invisible to both.
- **GraphQL deprecation**: `gh pr edit`/`gh issue view` fail on deprecated `projectCards`; query explicit `--json` fields, edit via REST.
- **Parent PR linkage**: a PR implementing multiple child issues must declare `Fixes #A`, `Fixes #B`, … in the body so all issues close on merge.
- **Commitlint full range**: `npx commitlint --from origin/main --to HEAD`. `scope-enum` is closed — use listed scopes or extend the config in the same PR (as #668 did with `encoder`).
- **Stale-base squash reverts (2026-09-11)**: a bot branch forked before recent main commits was squash-merged and silently reverted already-merged work — `softprops/action-gh-release` v3.0.3 → v3.0.2 (#674), `uuid` 1.26.0 → 1.24.0 (#677), the merged `crates/csm-memory/src/index/lsh.rs` optimization (#683), the `progress/LEARNINGS.md` compaction, and deleted `plans/PR_ROAST_2026_09_08.md`. Detection: `git diff <fork-point> <squash-commit> --stat` must touch only the PR's intended paths; every file the commit subject never mentions is suspect. Remedy: restore reverted paths in one dedicated PR (one commit per concern), never by re-merging the bot branch.
- **Jules force-push risk**: bot can rewrite a PR after your fix, reverting sibling merges. Always `git diff origin/main...HEAD` before merge.
- **Merge order**: independent green PRs first; never `gh pr merge --auto` on stacks (rebase cancellation loop). Single-PR `--auto` with CI acceptable — **superseded 2026-09-25: no `--auto` at all, and every PR must be rebased onto the latest `main` with CI re-verified on that head before it lands** (`AGENTS.md` step 18, Core Rule 8; skill Step 5). Each merge moves `main`, so a green tick on a stale head never tested the tree that would land.
- **Assert output parity before timing any hand-copied probe (2026-09-25, PR #763)**: re-measuring the single-list fast path, my hand-transcribed copy reported `outputs differ` at `K == N`. It was **my** error — I had dropped the `sort_unstable_by` from the fast path — not a defect in the PR. Transcribing both revisions into one harness is the fast way to A/B a change, and it silently corrupts the benchmark if a line is missed; an `assert_eq!` on the outputs before the timing loop costs nothing and is the difference between "the PR is broken" and "my copy is broken". Report which one it was.
- **A kernel win is not an end-to-end win (2026-09-25, PR #769)**: `get_unchecked` in the LSH hash improved the isolated function by 17 % at `hash_bits = 64` and flipped sign at 32 (+4.7 % / −5.7 %) — but 0.8–7 ns per hash call sits against one 1 280-byte `to_bytes()` per query, so the trade of a bounds check for an unchecked read bought nothing measurable. Bounds-check hoisting is exactly what LLVM often already does, which is why the narrow case is flat. Rule: a perf PR over a sub-microsecond kernel needs a benchmark of the **caller**, not the kernel. Corollary for disposition: **"correct" is not the bar — impact is.** #763 was parity-proven, added a real `k >= n` guard, and was still closed as no demonstrated impact alongside #737/#739/#740/#754, because a `perf(...)` PR whose own cited number is 92.5 → 93.3 µs (slower) has nothing to justify it. Closing a correct PR is not a criticism of the work; it is the bar applying evenly.
- **A perf PR that quotes the best row of a sign-flipping table has not been measured (2026-09-25, PR #775)**: the closed #763 change was re-proposed within the hour with *"reducing single-list merge latency by up to ~13.5%"* — the maximum of the nine-point table I had posted on #763 itself, which contains **three losses** (`N=1000, K=100 → +8.9%`, `N=1000, K=10 → +6.5%`, `N=10000, K=100 → +7.1%`). Selection from a distribution that changes sign with the parameters is not a measurement of the change. When a resubmission cites a number you produced, check it against your own table before anything else — and note that a `perf(...)` resubmission still needs the gate's `## Performance Evidence` section in the **body**; it cannot merge without it regardless of the code. The parity test from the original was also dropped in the resubmission: a resubmission that loses the good parts of the closed PR is a regression in review cost, not just in evidence.
- **`Vec::with_capacity` + push over a slice-backed iterator is byte-identical to `collect()` — recurring (2026-09-25, PR #776)**: the #754 finding again, this time in `crates/csm-core-lib/src/encoder.rs`: `tokens.iter().enumerate().map(...).collect()` is `ExactSizeIterator`-specialized, so both forms measured **1 alloc / n × 1 280 B** at n = 1/3/10. Expect this hunk in most "avoid intermediate allocations" bot PRs; a counting allocator settles it in one run. The same PR's single-token fast path *was* behaviour-preserving (verified by digesting all 80 `u128` words on both revisions and diffing) — so separate the verified-equivalent part from the provably-zero-delta part and say both, rather than treating the PR as one verdict. A mechanism check also pays: a long-text latency claim cannot come from either hunk here (the fast path needs one token; `with_capacity` allocates identically), so that number was noise by construction.
- **Hygiene**: never commit `export.json` `exported_at`-only hunks or resolver-churn `Cargo.lock` hunks; deny.toml edits are additive-only (deleting ignores re-breaks deny); titles must describe the diff.
- **Mutation in-diff surface**: cosmetic rewrites pull unrelated functions into cargo-mutants — restore-to-main for unrelated lines.
- **`>` vs `>=` top-k**: add a test where `results.len() == top_k` so the `>=` mutant panics.
- **CLI entry-point mutants**: `run_query -> Ok(())` unkillable under `--lib`; exclude in `scripts/mutation_test.sh`.
- **`duplicated_attributes`**: never `#![cfg(test)]` in a file also gated by `#[cfg(test)] mod` in lib.rs.
- **The squash subject is the PR title, and PR linting never sees it (2026-09-11)**: `gh pr merge --squash` uses the PR *title* as the commit subject, but the PR-event commitlint only lints branch commits — so a title that violates `subject-case` (e.g. a leading uppercase acronym: `docs: PR roast …`, main run 34458833944) fails only after merging to `main`. `body-max-line-length` is disabled but `footer-max-line-length` (100) is not, and a body's trailing bullet list followed by `Co-authored-by:` is parsed as footers — two main pushes failed on that (runs 34057231349, 34049727292). Lint the intended title before merging.
- **Roast is a gate, not a phase (2026-09-24)**: the #737/#739/#740/#754 (perf) and #520 (research) classes were all closed *after* a reviewer spent an allocator probe on them — 5 rounds of "claim unverified, close, queue a guardrail" before the rule existed. Bound the roast in `AGENTS.md` (Phase 1 step 5, Phase 5 step 17, Core Rule 9) and `pr-roast-triage/SKILL.md` instead of relying on recall: review before **implementing** an issue (the premise and the evidence bar are checkable before any code is written) and before **merging** (CI green ≠ approved). A no-impact verdict is a *terminal* outcome — roast comment, close, record in `plans/PR_ROAST_<date>.md`, update `progress/`, distill the lesson into a skill. Quietly re-implementing a closed PR's idea without the evidence it lacked is the failure mode this rule exists to stop. Distill into the nearest existing skill; a near-duplicate skill is new debt.

- **Docs-wave rebases conflict at the `progress/PROGRESS.md` top anchor (2026-09-30, #789/#792)**: every wave inserts its dated block immediately after `# PROGRESS`, so a docs PR rebased onto a `main` that merged another wave conflicts there deterministically — keep both blocks, newest first (never pick a side), and still inspect the sibling docs (`SKILL.md`, `LEARNINGS.md`) that git auto-merged: a rewritten neighbouring bullet relocates the inserted lines even though the rebase exits 0.
- **`gh pr merge --delete-branch` cleanup failures are not merge failures (2026-09-30, #791)**: the squash merge succeeded, then the remote-ref delete returned `HTTP 404: Reference does not exist` because GitHub's auto-delete had already removed the head, and the local delete fails separately with `used by worktree` when the branch is checked out in a linked worktree. Judge the merge by `gh pr view <n> --json state,mergeCommit`, not by the cleanup exit status.
- **`gh pr close` has no `--comment-file` here (2026-10-30, #956/#957/#958)**: the flag does not exist in this build, and `gh` reported the unknown flag on stderr while the shell continued — three closes that left all three PRs **open**. `gh pr comment <n> --body-file f` then `gh pr close <n>` is the safe two-step; do not substitute `-c "$(cat f)"`, because a roast body full of backticks command-substitutes inside double quotes and silently corrupts the text before it is sent. Verify the close (`gh pr list --state open`) instead of trusting the exit code.
- **Re-measure target visibility before inheriting an older roast's framing (2026-10-30, #956 vs #900)**: #900's `csm-chaos is invisible to CI` premise was reused as the headline objection against #956 — and `ci.yml:269` (`cargo test -p csm-chaos --all-features --locked`) plus `default-members` had already falsified it by the time #956's own `Test Workspace Crates (csm-chaos)` job went green. A recorded verdict is evidence about the *diff it reviewed*, not a permanent fact about the repo.
- **A rationale comment must quote numbers you re-measured (2026-10-30, my own first commit on #962)**: it stated `the slowest measured gate pass was 5m38s (run 40708535880, 7 jobs)`. That run concluded **failure**; the slowest pass over 56 completed gate runs was 4m37s (`39060608423`), and the workflow declares 7 jobs while runs report 8. Every number in a durable comment is a claim the same rubric applies to as in a bot PR body — `gh api … --jq '[(.updated_at|fromdateiso8601)-(.run_started_at|fromdateiso8601), .id] | @tsv'` sorted descending is 5 seconds of work.
- **Write a prediction as a prediction (2026-10-30, #953/#962)**: `refused a release that was in fact gated` described a failure that has never happened — `release.yml` was unparsable from `0f77c0d0` until #947, so no run ever reached the racy read. What is measured is the overlap window (`validate` 62 s on run 39648046550 vs that SHA's gate open 4m07s on 39648046307) and the inference from it. Correcting the wording costs one line; believing it costs the next reviewer their trust in the whole comment.
- **Settle a design objection against the recorded rule, not a re-derived one (2026-10-30, #962)**: `progress/LEARNINGS.md` has carried `Polling a gate is a ceiling you will raise forever; migrate to the event` since 2026-09-30. I re-found the tension myself in the roast, answered it, and shipped without citing the rule at all — which is the same omission as arguing a rubric point privately. Search the *rule*, not only the *symbol*: grep LEARNINGS/PR_ROAST for the mechanism (`workflow_run`, `poll`, `race`), and if a change deliberately departs from a standing rule, put the collision and its measured justification in the code comment and the PR body.

## Mutation Testing
- **A queued `test(...)` action is mispriced until you check that the condition can be *produced* (2026-10-03, pre-audit of the next two queue items)**: `add_persistence_failure_path_test` and `add_query_count_regression_test` both read as "add a test", and both are `fix(...)` work. `Persistence` is a concrete struct with a `pub(crate) db: Arc<Database>` (`crates/csm-persistence/src/persistence.rs:14`), there is no `trait Persistence` and no Failing/Mock/Fault impl anywhere, and the only error-returning impl is the feature-disabled stub (`src/lib.rs:93` `unsupported()`) — which cannot reach the code, because `build()` itself rejects a configured DB when `persistence` is off (`src/framework_builder.rs:399-402`, asserted by `tests/persistence_disabled.rs:15`). Likewise `grep -rn "query_count|num_queries"` returns 0 hits: pinning a query count needs instrumentation before it needs an assertion. Three greps reprice the PR, change its type, and tell the reviewer what is actually landing. Second-order finding from the same pass: check *which profile compiles the new test* — `scripts/mutation_test.sh:142` passes `--lib -p csm-retrieval -p chaotic_semantic_memory`, so a `tests/` integration test or a `csm-persistence` unit test is invisible to the mutation job, which is how #817's first head went red for an entirely different reason.
- **A line no transport can reach is unkillable, not merely uncovered (2026-10-03, #817)**: while writing `scripts/mutation_test.sh` exclusion comments I claimed `serve`'s ADR-0099 shutdown hop "is asserted" by `tests/mcp_sse_integration.rs`. It is not, and it cannot be: `run_sse_server` awaits `axum::serve(listener, app)` with no `with_graceful_shutdown`, and axum 0.7.9's `Serve::into_future` is an infinite accept loop (`serve.rs:205-240`; `tcp_accept` returns `Option` and never propagates `Err`, `:474-496`), so `serve` never returns and `src/mcp/server.rs:98` is dead on the SSE path (it *is* live on Stdio, where rmcp's `Waiting::waiting` resolves on stdin EOF). Mutation score can never express that — the mutant is excluded by path — and neither can a test that spawns the server and `abort()`s it. When a gate cannot speak about a line, go to the dependency's source and ask whether the line is reachable at all; the answer is sometimes "no", and that is a production defect rather than a coverage wish (`give_the_sse_transport_an_exit_path`).
- **Unreachable code = mutation smell**: audit queue invariants when refactoring guards; remove dead branches.
- **`--in-diff` on post-fix tree**: generate the diff after the fix is staged, not before.
- **Cost**: ~14 min for a 35-line diff (11 mutants) — acceptable for PR validation.
- **New scopes**: add to `commitlint.config.cjs` when creating workspace crates.
- **Equivalent mutants from select_nth(k) + truncate (2026-09-13)**: `select_nth_unstable_by(top_k - 1)` + `truncate(top_k)` makes `top_k - 1 -> top_k / 1` (== the old bare-`top_k` form) and `> -> >=` (wider partition, same post-truncate top-K set) unkillable — identical output for every input, so no test can catch them. Remedy: a `len == top_k + 1` boundary test kills the killable `top_k - 1 -> top_k + 1` mutant via panic (smallest input that takes the branch); the truly equivalent ones get documented `--exclude-re` entries (MmrReranker precedent). Score went 82.6% (fail) → green with 2 tests + 2 excludes.

## Module-Specific
- **`csm mcp serve` logs nothing at the operator level, so prove signal behaviour by exit code (2026-10-04, #821)**: the serve path installs no tracing subscriber (only `src/observability/` does), so `RUST_LOG=info` yields an empty log and grepping for the `info!("Received Ctrl+C…")` line proves nothing either way. What *is* observable is the wait status: after rebasing the merged tree, `./target/debug/csm mcp serve --transport sse` + `kill -INT` → **exit 0** (transport resolved, `serve` returned, ADR-0099 hop ran) and `kill -TERM` → **exit 143** (128+15, default disposition — the disclosed SIGINT-only limitation, measured instead of asserted). Build the check as a script that waits on the PID and prints `$?`; and keep `set -uo pipefail` in mind when the last command is `grep -c` (no match ⇒ exit 1 ⇒ the harness reports failure for a run that proved its point).
- **Derived negative knowledge needs the same revision contract as derived positive data (2026-10-01, audit F1)**: the absence short-circuit stored "this query matched nothing" with no notion of *when*, so it outlived the content that made it true and kept suppressing a query after matching concepts existed. Stamp such records with the content revision they were observed at — the namespace revision every durable mutation already bumps (ADR-0093) — and compare on read instead of enumerating invalidation points on the write path: no insert-path cost, and no mutation path anyone can forget. Three details decide whether it works: stamp the revision the probe **observed before** the work (a revision re-read afterwards can be newer than what was actually seen, which would mis-attribute the observation to newer content); restart the attempt counter when the revision changed, since attempts against older content must not accumulate toward the current threshold; and fail closed when the revision cannot be read, while a failed *write*-path read should stamp a value that can never match. Verify a schema change like this by parking a full database at the previous schema version — a fresh database exercises creation, not the upgrade.
- **Reservoir**: CSR for >2000 nodes. Partitioned updates must preserve momentum.
- **Similarity**: Derive cosine from hamming (`1.0 - dist/5120.0`) for bipolar hvecs.
- **Top-K**: `select_nth_unstable_by` for O(N) partial sort.
- **WASM**: Gate rayon/IO with `#[cfg(not(target_arch = "wasm32"))]`.
- **Persistence**: `csm_`-prefixed tables. Update all surfaces (single, batch, export, WASM) when adding fields.
- **WASM bincode configs must match (fixed 2026-09-17)**: `WasmFramework::exportToBytes` previously wrote with `bincode::serialize` (legacy fixed-width config) while `importFromBytes` read with `bincode::DefaultOptions` (varint), causing browser export→import round trips to fail with `string is not valid utf8`. Aligned `exportToBytes` to use `DefaultOptions::new().with_limit(MAX_IMPORT_SIZE)` matching `importFromBytes` and native `export_binary`/`import_binary`; added round-trip assertion to `wasm/test.js`.
- **Floats**: Never `partial_cmp().unwrap()` — NaN panics. Use `total_cmp()`.

## State Management
- **Built ≠ Installed**: `~/.local/bin/csm` lags source. Always verify with `./target/debug/csm --help`.
- **GOAP_STATE drift**: Duplicate YAML keys silently overwritten. `grep -c '^  action_last_completed'` must equal 1.
- **Tracked + gitignored = permanent churn (2026-09-15)**: `.gitignore` does not apply to a file already in the index, so `export.json` (CLI's default `--output`, listed under "Local export file" in `.gitignore`) rewrites `exported_at` on every run and dirties the tree forever — every PR roast since 09-08 flagged it as noise. Same family: a 2.2 MB `metadata.json` (`cargo metadata` dump) committed at the repo root, 30% of all tracked bytes, zero consumers. Untrack generated artifacts at the moment they are gitignored; never let a lockfile outlive its standalone workspace (`benchmarks/Cargo.lock` after `benchmarks` joined the root workspace: root lock governs, `cargo metadata --manifest-path benchmarks/Cargo.toml` reports `workspace_root` = repo root).
- **Release-version truth vs a stale-base bot branch (2026-09-15)**: `d4e902b` (Jules, forked before the `v0.3.8` release commit `88530c3`) reverted `Cargo.toml`/`VERSION`/`cli-npm`/`wasm`/`crates/*`/`fuzz/Cargo.lock` to 0.3.7 and deleted the `[0.3.8]` CHANGELOG section — while tag `v0.3.8` stayed an ancestor of HEAD and 0.3.8 stayed published. `verify-version-sync.sh` passes because every local surface agrees on the *stale* number; only `git tag --list` + `git merge-base --is-ancestor` + the registry expose it. Same class as the 2026-09-11 stale-base squash reverts.
- **Facade delegation = re-export the owner's type (2026-09-15)**: after ADR-0094 phases 2-3 the root `Persistence`/export-payload paths re-export `csm-persistence` / `csm-traits` instead of holding a second body, and the owner read APIs are generic over `Hypervector`. Call sites that do not constrain the vector type (existence checks, empty slices, `Default`, `Vec::new()`) then need an explicit `::<HVec10240>`; the compiler names each one, so land the re-export and let `cargo check` enumerate the call sites rather than pre-editing from memory.
- **ADR parity**: `scripts/check-adr-parity.sh` enforces registry ↔ disk sync.
- **Jules delegation**: `cost ≥ 12` actions → GitHub issue labeled `jules`, mark `status: delegated`.

- **A GOAP flag is an assertion until something reads it (2026-09-30, wave-32 exit pass)**: `plan_archive_manifest_valid: true` had no validator — grep for the flag or for `ARCHIVE_MANIFEST` across `scripts/` and `.github/` returned nothing — and the manifest it asserts does not even enumerate the 55 top-level archived ADRs; `persistence_failure_leaves_memory_unchanged: true` was true by construction (persist-before-mutate at `framework_persistence.rs:244-296`) with no failure-path test. Before trusting or repeating a flag, find its reader (`grep -rn '<flag>' scripts/ .github/`); if none exists, restate the flag as the evidence actually held — implementation by inspection, measured artifact, or gated check — and name what is still missing. Flags whose only support is prose belong in the queue, not in the world state.

- **A shared background task must not be aborted from one clone's `Drop` (2026-10-01, ADR-0099)**: the TTL cleanup task's handle was an `Arc<JoinHandle>` shared by every framework clone, so `Drop { handle.abort() }` meant the first dropped clone killed cleanup for all survivors — and `Drop` cannot await, so there was no graceful alternative. Store cooperative state instead (`watch::Sender<bool>` + `Mutex<Option<JoinHandle<()>>>`), let the loop also exit when the last handle drops (give the loop a clone with the handle field set to `None`, otherwise it keeps its own sender alive forever), and expose `shutdown()` that cancels and awaits under a bound. Unit-test that shape in-crate — "interval 0 spawns nothing", "interval > 0 spawns", "shutdown takes the handle" — because those three assertions are exactly the mutants `mutation-test` reported as missed while only integration tests covered the path.
- **Queue follow-ups *after* the merge that closes one of them (2026-10-30)**: #962's body says `Fixes #953`, so #953 closes on merge; an `ACTIONS.md` entry for `repair_the_release_gate_race` would then fail the very next `scripts/check-goap-queue-issues.sh` run as STALE. The landed action moves to `action_last_completed` (and its effect key may then be declared `true` in world_state, since no queued action advertises it), and only the still-open issues stay queued: 9 entries, `queued_actions_count: 9`, verified by `CSM_GOAP_QUEUE_REQUIRED=true ./scripts/check-goap-queue-issues.sh` → `9 action(s), 9 tracked issue(s), 9 effect key(s)` before the PR opened.

## Supply Chain
- **`cargo deny check` before releases**: New advisories surface anytime. Maintain `deny.toml` ignore list.
- **SQLite/SQLite-compatible writers need a busy timeout, not caller retries (2026-09-17)**: with libSQL, eight concurrent writers on one local database failed **90 %** of the time (`database is locked`) because no `PRAGMA busy_timeout` was set; the benchmark and the evidence harness both hand-rolled retry loops to hide it. Setting a 5 s busy timeout on each connection turned that into a 0 % failure rate with no retries needed, at the cost of higher tail latency while writers wait (p99 13.6 ms -> 333 ms at the same throughput). Fix the layer that owns the lock; do not retry in callers.
- **Simple upgrades first**: `cargo update -p <pkg>` often resolves advisories without code changes.
- **Publish verification resolves dev-dependencies against the registry (2026-09-27)**: a probe crate with `[dev-dependencies] serde = "99"` fails `cargo publish` at package prep ("failed to select a version for the requirement `serde = "^99"`") even though dev-deps are never built for consumers. Consequence: a workspace crate that dev-depends on the root crate (`csm-duckdb` → `chaotic_semantic_memory = "0.3.8"`) cannot publish before that root version exists. The release loop publishes companions first and swallows failures (`|| echo warning; continuing`), so adding such a crate to that loop would silently skip it on every release — publish it in a dedicated step after the root crate. **Resolved 2026-09-30 (#798):** `csm-duckdb` now has its own step after `Publish to crates.io` that waits (bounded, then fails) for the root version to appear in the sparse index before publishing, and the companion loop no longer swallows failures (already-uploaded = skip, anything else collected → step exits non-zero).
- **A name pre-check that compares a single version reads our own older release as a squat (2026-09-27)**: `release.yml`'s pre-check flags a crate when `cargo search` returns any version different from the manifest version. Simulated against the live registry at 0.3.9, all seven published companions set `NAME_CONFLICT=true` and the job exits 1 — the next version release would fail before publishing anything (it only ever passed while the crates were unpublished, i.e. at first publish). Make the check ownership-aware (crates.io owners API) or compare against the published version set, never a single version. **Resolved 2026-09-30 (#798):** the pre-check now asks the owners endpoint (`200` + `users[].login`, `404` = free) with a descriptive UA and passes a name only when it is free or lists our publisher; verified live against all eight workspace names plus a negative control (`serde` → `[dtolnay github:serde-rs:publish]` fails, unknown name is free).
- **crates.io 403s curl's default UA (2026-09-27)**: `curl -s https://crates.io/api/v1/crates/<name>` returned `403 text/html` (Fastly) in this environment while a descriptive User-Agent returned JSON. The 403 body has no `"version"` key, so a `curl | grep -q '"version"'` "already published" check reads "not published" regardless of state — prefer `cargo search`/`cargo owner`, or always set a contact UA. **Resolved 2026-09-30 (#798):** version existence is now read from the sparse index (`index.crates.io`) — static, UA-agnostic, 200/404 semantics — with a fail-closed path when the index cannot be read, and the ownership probe sends a descriptive UA.
- **One fresh advisory blocks every PR (2026-09-15)**: RUSTSEC-2026-0285 (rustls, patched `>=0.23.45`) turned `Cargo Deny` red on *all five* open PRs at once — each PR's job runs `cargo deny --locked` against its own checkout, so no PR can inherit another's fix (transitive via `hyper-rustls`→`reqwest`, `tokio-rustls`, `ureq`; also bump `rustls-webpki`). Land the lockfile bump as its own one-file PR first, then `update-branch` each queued PR so it inherits the fix, instead of ambushing one feature PR with a dependency change.
- **An alert can be unactionable when a parent pins the major (2026-09-17)**: `lru` GHSA-rhfx-m35p-ff5j wants ≥ 0.16.3, but the only dependents in the lock are `quinn-proto 0.11.16` and `tantivy 0.22.1`, both on `lru ^0.12` — `cargo update -p lru` cannot reach it, and `cargo tree -i lru` does not even resolve the crate under the default feature set. Record such alerts as blocked-on-upstream instead of adding an ignore.
- **Major bumps of proc-macro-heavy crates stay cheap when the API surface is small (2026-09-17)**: rmcp 2.2 → 3.4 and opentelemetry 0.27 → 0.32 each needed ~6 lines in one file, because the repo touches them through few symbols (the `ServerHandler` impl; exporter + provider + resource). Measure the surface (`grep -rn <crate> --include=*.rs src crates | wc -l`) before choosing between migrating and suppressing; a newer version already vendored in `~/.cargo/registry/src` lets the breaking changes be diffed offline (trait method signatures, renamed types) before `Cargo.toml` is touched. Migrating beats an ignore here: the rmcp bump was already an open Dependabot PR whose failure was a compile error, and the otel bump closed a medium advisory.
- **`cargo clean` before diagnosing disk-full build failures (2026-09-17)**: `target/` reached 116 GiB after a week of `--all-features` matrices on this repo; a single `cargo clean` restored 113 GiB. Budget for a cold rebuild afterwards (the full `--all-features` suite is ~20 min warm, appreciably longer cold).

- **`validate.sh` OOMs on small boxes with `--all-features` (2026-09-23)**: `cargo test --no-run --all-features` links every test target including the 24-member workspace libsql tree; `ld` got SIGKILLed (signal 9) on this 2-core box while fmt/clippy passed. The same suite is green in CI (PR #757: 23 pass). Treat a local link-OOM as environment, not a code failure: record the deviation, rely on CI truth, do not relax the gate.
- **A `feat:` title bypasses the perf-evidence gate entirely (2026-10-02)**: `scripts/check-perf-pr-evidence.py` returns 0 immediately unless the title starts with `perf(`, so a `feat:`/`fix:` PR carrying a 6.4x headline in its body produces a fully green check suite that never inspected the claim. Read the title scope as part of the evidence review, not as metadata — every green check being green *for the wrong reason* is a distinct failure mode from a red one.
- **`#[allow(dead_code)]` on a `pub` item is not a reachability signal (2026-10-02)**: the unclamped `ConceptBuilder` copy in `crates/csm-memory/src/singularity_types.rs` carries `#[allow(dead_code)]` on both the struct and its impl, yet `src/framework.rs`, `src/framework_ttl.rs` and `src/framework_ops.rs` all import it through `pub use` globs and the framework executes it. To find what is actually live, grep for the import path, not for the attribute.
- **The clamped builder can be the bypassed one (2026-10-02)**: having two `ConceptBuilder` types, intuition says the clamp lives on the canonical implementation and the plain one is a copy. Here the reverse held — `concept_builder.rs` is clamped and peripheral, `singularity_types.rs` is unclamped and on every production path. Grep the callers before assuming which body is the owner.
- **Verify a regression test by reverting the fix, not by reading it (2026-10-02)**: the TTL clamp test was proven by replacing the `.min(MAX_TTL_SECONDS_LIMIT)` with the raw value and observing the failure, then restoring it. A one-line mutation takes seconds and answers "would this test catch a revert" definitively; reading the assertion only answers "does it look like it would".
- **A mod fold in a numeric map needs its reachable range proven (2026-10-02)**: `(v % 2.0) - 1.0` was documented as mapping into `[-1.0, 1.0]`, but Rust's `f64 % f64` is IEEE remainder with the sign of the dividend, so the range is `(-3.0, 1.0)`. Check the sign rule of the operator against the documented interval before accepting a numeric claim; no simulation was needed to refute it.
- **Chaos-bench parameters can make a benchmark measure the opposite of its stated cause (2026-10-02)**: a bench seeded with `c` outside the main cardioid escapes, so the divergence-fold libcall sits on the hot path, while the write-up claimed seeds near the boundary. Membership in the intended invariant set is a property of the bench's *arguments*, not of the code under test — the #800 lesson again, one layer down.
- **Measure a PR's own baseline before accepting its perf pair (2026-10-02)**: #808 claimed 287.6 ns -> 141.5 ns; copying its bench into a worktree on `origin/main` measured 89.5 ns vs 113.3 ns, i.e. a 26% regression with the sign inverted. A PR that adds its own `bench_function` for the changed path is *checkable* — build a worktree at the base SHA, drop in the same bench file, run both arms on the same host. `git worktree add /tmp/wt-base origin/main` plus one `cargo bench` is cheaper than any amount of code reading, and it is the only way to catch a number that is true for the author's toolchain and false for the one the crate ships with (that PR's premise cited rustc 1.98.1 against a 1.88 MSRV).
- **`#[target_feature]` SIMD writing into a stack buffer can lose to the scalar loop it replaced (2026-10-02)**: disassembling the "vectorized" `xor` showed the added dispatch pays a `memset` of the 1,280-byte destination (the zeroed stack temporary must survive the `MaybeUninit` kernel call), a `memcpy` out of it, and an out-of-line `call` to the kernel — a `target_feature` fn cannot inline into a caller lacking the feature. The data crosses the stack three times instead of once, which is why 1,280 bytes of XOR got slower. When a hand-written kernel is claimed faster, read the asm for `memset`/`memcpy`/`call` before reading the benchmark; a vectorized kernel only wins when it writes straight to the destination.

- **Dropping the read end of a child's stderr makes the child panic with exit 101 (2026-10-04)**: the first version of `tests/cli_shutdown_signal.rs` did `child.stderr.take()` → `BufReader::lines()` → `.any(|l| l.contains("Press Ctrl+C"))`, which stops reading at the ready line and closes the pipe when the reader drops. The child's *next* `eprintln!("Interrupted.")` then hits EPIPE and `eprintln!` panics, so the test observed `ExitStatus(unix_wait_status(25856))` — exit 101 — and blamed the production signal handler for a bug in the harness. Two rules fall out: drain a subprocess's stderr on a dedicated thread for the child's whole lifetime (a never-read pipe also deadlocks a chatty child, which reads as a hang rather than a failure), and never let a readiness check discard the output that would explain a premature death. The fix also cut the debug loop from "guess" to "the panic message was right there".
- **Assert the OS-level effect when the in-process test cannot see the defect (2026-10-04)**: SIGTERM was missing for the entire life of the SSE shutdown work and `src/mcp/server_tests.rs` stayed green, because it resolves a *synthetic* future to prove the plumbing. A handler that is written but never registered is indistinguishable from one that is registered, from inside the process. The exit status is the discriminator: cooperative stop → `0`, default disposition → `signal: Some(15)` / shell `143`. When a test's oracle is a config echo or an injected future rather than an OS observable, ask what state it literally cannot distinguish.
- **Re-verify a queued note's stated obstacle before pricing the work (2026-10-04)**: `cover_sigterm_in_server_shutdown` carried a warning that a SIGTERM listener had to respect the `signal`/wasm32 target gate at `Cargo.toml:197-202`. `Cargo.toml:202` already listed `"signal"`. The note was written against an older tree, and had the implementer trusted it, the action would have been scoped as a dependency change plus a feature-gate puzzle. A stale note is not merely imprecise — it can invent the cost of a task. Grep the constraint before accepting it.
- **"O(1)" in a perf claim is checkable from the return type alone (2026-10-04)**: PR #819 advertised converting identity rotations into "an O(1) register/stack move". `HVec10240` is `[u128; 80]` — 1280 bytes, returned by value, so `return *self;` copies 1280 bytes. No benchmark was needed to refute the shape of the claim, only `grep -n 'pub struct HVec10240' -A2` plus the DIMENSION constant. Read the type before the numbers; a by-value large-struct return cannot be O(1), and the same PR's `zero-initialization` half was also untouched because `let mut result = [0u128; 80];` sits *before* the added branch.
- **A YAML world-state file can self-contradict with no duplicate key (2026-10-04)**: the hygiene rule that `action_last_completed` appears exactly once caught nothing here — `plans/GOAP_STATE.md` had `sse_transport_has_exit_path: false` while the comment under `queued_actions_count` in the same file recorded #821 completing exactly that. Duplicate-key checking validates *form*, not *consistency*. Reconcile flag-vs-narrative in the same pass, and treat a `false` flag on an action the same file calls completed as a bug report against the file.
- **An empty issue list is not evidence of a clean backlog (2026-10-04)**: `gh issue list --state open` returned `[]` while `plans/ACTIONS.md` held 10 verified-missing actions. The repo's own workflow treats `plans/` as canonical, so nothing forced a mapping and the backlog was invisible to any consumer of GitHub — including a future session that checked the tracker and stopped there. Bidirectional mapping is the fix: `github_issue:` on every action, and re-derive the count with `grep -c '^    github_issue:' plans/ACTIONS.md` rather than asserting it.

- **A duplicate PR is a coverage audit, not just noise (2026-10-05)**: draft #834 implemented the same SIGTERM primitive as #836 independently — and its tests drove `csm mcp serve --transport sse`, which #836 did not. The move was not to argue about which copy lands, nor to merge both: read what the other branch *tests* that yours does not, fold that one dimension in (`c62f2ce`), and let your branch strictly dominate. Two agents converging on the same design is also the cheapest possible confirmation the fix is the obvious one; say that out loud in the roast while listing the six places the duplicate is weaker (unbounded `child.wait()`, fixed 200/300 ms readiness sleeps, no `--database`, a vacuous async test, a widened public API, `recv()`'s `Option` discarded).
- **`let _fut = async_fn();` is a compile check wearing a `#[test]` (2026-10-05)**: #834 shipped `shutdown_signal_compiles`, whose whole body constructs the future and drops it. Rust `async fn` is lazy, so nothing runs — no arm is polled, no handler is installed — and the only thing proven is that the crate already compiles, which the build proves for free. It still raises the test count by 1. `scripts/check-test-attributes.sh` cannot catch this: it verifies that test-shaped functions are *registered*, not that they *do* anything. Ask of any async test: is the future awaited, or merely named?
- **A subprocess signal test needs a deadline on the wait, not just on the spawn (2026-10-05)**: `child.wait()` after `kill -TERM` is the shape that hides the very defect the test exists to catch — if the cooperative stop regresses, the process never exits and the test hangs until the CI job times out, which reads as infrastructure, not as a red assertion. Bound it: poll `try_wait()`, fail at a deadline comfortably above the production bound (`EXIT_DEADLINE` 15 s vs the 5 s internal `shutdown()`), kill-and-report on expiry. Same reason fixed `sleep(200ms)` "give it a moment to install handlers" is the wrong synchronisation: the child prints a line at exactly the moment in question, so wait for that line.
- **Never spawn `csm` in a test without `--database` (2026-10-05)**: with no path, `src/cli/args.rs:20` falls back to git-local storage, so a bare `csm watch`/`csm mcp serve` in a test creates and writes `.git/memory-index/csm.db` inside the checkout it is running in — non-hermetic, and it can change what a later `git status` in the same job reports. Tests in this repo pass an explicit `tempfile` path for exactly this reason; a PR that forgot it was caught by reading `args.rs`, not by a red CI run, because CI never tells you a test polluted the worktree.
- **`--exclude-re` matches the mutant description, not an item path — and I got it backwards twice (2026-10-05)**: I first wrote that #834's `--exclude-re "replace shutdown_signal"` was inert "because no Rust path contains the word replace". Wrong on both halves. Measured with counts on `cargo-mutants 27.1.0` against `src/shutdown.rs` (baseline 3 mutants): `"replace operator_shutdown"` → 2, `"sigterm"` → 2, `"shutdown::"` → 3, control `"zzz_no_match"` → 3. So the pattern set **is** the description text (`replace <fn> with ()`) and module-qualified paths are what silently match nothing. The repo's own `--exclude-re "McpHandler::"` is alive by the same rule (`src/mcp/handler.rs` 12 → 8). Full writeup: `.agents/skills/pr-roast-triage/references/subprocess-and-claim-rubric.md`.
- **A `tail`-truncated probe is not an experiment (2026-10-05)**: the false claim above came from `cargo mutants --list | tail -N` — the truncated view showed two mutants where three existed, which read as "nothing excluded". Two rules: count with `| grep -c` (or `wc -l`) instead of eyeballing a tail, and always run a control that must *not* change the result plus a positive that must. Related trap in the same session: `(cargo mutants --help | grep -A2 -- --exclude || echo "NOT installed")` printed "NOT installed" because **grep found nothing**, not because the binary was missing — it was at `~/.cargo/bin/cargo-mutants` the whole time, and that phantom constraint then leaked into a learnings entry and a skill file before anyone checked. A fallback `echo` behind a pipeline reports your pipeline's exit status, never the tool's state.
- **A wrapper's exit code is not the gate's exit code, and I re-made that mistake in the same session I documented it (2026-10-05)**: `timeout 600 ./scripts/harness-check.sh all > f 2>&1; echo "RC=$?"; tail -25 f` reported *"completed (exit code 0)"* — that 0 is `tail`'s. The harness had actually been killed by the 600 s timeout mid-`cargo check`, with no summary line at all. The tell was in the file itself: the last line was a `Checking …` row, not a verdict. Two habits, both mechanical: run the gate alone with `; echo "GATE_RC=$?" >> file` **as the final statement inside the redirect target**, and treat an output that ends mid-build as *unknown*, never as *passed*. This is the second occurrence of the same error class (first recorded 2026-09-23 / 2026-10-04 for `validate.sh`), which means the rule was written but not yet turned into a habit — a documented lesson that keeps recurring is a lesson that needs a script, not a rewording.
- **A process-level test cannot feed a `--lib`-only mutation gate (2026-10-05)**: PR #836 shipped the SIGTERM fix with a subprocess test that asserts the real observable (exit 0 vs `unix_wait_status(15)`), and CI still failed at `mutation score 0.0000%` — all three `src/shutdown.rs` mutants survived, because `scripts/mutation_test.sh:142` runs the fast profile as `cargo mutants --lib -p csm-retrieval -p chaotic_semantic_memory` and `tests/**` is never built there. Sharpness is not reachability: a test that would catch the regression perfectly cannot kill a mutant the harness never runs it against. Before claiming coverage of a mutation-gated change, read which targets the profile executes, and put an assertion the profile *can* see in the same target as the mutated code (here: `src/shutdown_tests.rs`, one pending-check per arm, each mutant reproduced individually). Corollary worth keeping: I had written this exact limitation up as a flaw in a competing PR (#834's `--exclude` on a file whose tests the profile also could not see) and still let it pass unexamined on my own branch — auditing the rule's application to *your* diff is a separate step from knowing the rule.
- **Do not `raise()` a process-wide signal inside `cargo test --lib` to prove a handler works (2026-10-05)**: the correct code resolves the future, but a mutant that skips the registration leaves the default disposition in place and the signal kills the entire test binary — the gate then reports a crash, and every other test in the process is collateral. The safe lib-level property is the negative one ("no signal, no resolution", which every `replace <fn> with ()` mutant violates); the positive one needs process isolation, a bounded wait, and one child per signal.
- **A failed probe prints an empty result, and an empty result is not a measurement (2026-10-05)**: third instance of the same error class in one session. `cargo mutants --list --lib -p chaotic_semantic_memory` died on `error: unexpected argument '--lib'` (cargo-mutants 27.1.0 wants `--list -p <pkg>`, with cargo test args after `--`), leaving stdout empty — and `grep -c 'shutdown_tests.rs'` on that empty file returned `0`, which reads exactly like "the test file generates no mutants". The conclusion happened to be true, but it was reached from a dead instrument; `LIST_RC=1` was the only thing distinguishing it from evidence. Same shape as the `tail`-truncated `--list` that produced the retracted `--exclude-re` claim and the `grep || echo "NOT installed"` that invented a missing dependency. Mechanical rule: **assert the probe succeeded before interpreting its output** — capture RC first (`cmd > out 2> err; rc=$?`), check `rc`, only then count; and always include one query whose answer you already know (total mutant count, a file known to exist) so a silent-zero instrument cannot pass as a measurement.
- **A script that has never been invoked has two properties nobody tested (2026-10-05, #829)**: `scripts/test-version-sync.sh` passed from the repo root (RC=0, 4 cases) and failed from anywhere else with `cp: cannot stat 'scripts/verify-version-sync.sh'` (RC=1 measured from `/tmp`) because it resolved its own subject through the CWD; it was also committed **mode 664**, so `validate.sh`'s `-x` guards would have skipped it as "not installed" and reported nothing wrong. Both defects are invisible while nothing calls the file, and one of them is invisible even after it is wired. When adopting an orphan script, run it from a directory that is not the one it expects, and check the mode bits before trusting a guard that keys on `-x`.
- **A generated-artifact gate counts files, not public items (2026-10-05, PR #836)**: adding `src/shutdown_tests.rs` — a `#[cfg(test)]` module exposing no API — made `llms-full.txt` stale, because `check-llms-sync.sh`'s generator emits one `## <file>` section per source file regardless of contents. `cargo fmt --check` RC=0 and `cargo test` 3 passed were both true and both irrelevant; only `scripts/validate.sh` regenerates the llms files, and it was the gate I skipped locally. Any new file under `src/` requires the generated docs in the same branch.
- **Red is not the same as wireable, and three of five orphans were red for being wrong (2026-10-05, #829 split into #840/#841/#842)**: `validate-links.sh` RC=1 on 5 "broken links" that are all false positives (root-relative `@AGENTS.md` resolved inside the skill directory while `AGENTS.md` sits at the repo root; `@file.md`/`./path.md` are example syntax quoted in prose); `check-docs-links.sh` RC=1 with all 33 broken links inside `plans/.archive/**`, which is frozen history that #838's new manifest gate pins; `validate-workflows.sh` RC=1 "Errors: 4" whose payload is yamllint *lint* output under a `YAML syntax error` heading, with **no `.yamllint` profile in the repo**, so the 80-column default is generating the noise. The tell for each was that the findings lived in text the gate should not score. Wiring any of them as-is converts a silent gap into a red CI that the next contributor resolves by adding `|| true`.
- **A background monitor's "settled" predicate must read conclusions, not the absence of runs (2026-10-05)**: a watcher reporting `PR 838 0 failed 0 running → ALL THREE PRS SETTLED` fired while ten of its checks were still `QUEUED` — GitHub had not created the job records yet, so "no running jobs" was indistinguishable from "nothing left to do". Derive settled from `statusCheckRollup` (every check has a terminal conclusion) rather than from `gh run list` counts, and treat an empty run list as *not started*.
- **"No checks" and "all checks done" are the same empty query result (2026-10-05)**: a monitor watching PR #838 fired `SETTLED state=UNKNOWN checks_pending=0 failures=0` — not because CI went green but because the PR had **merged** and the branch was deleted, so `gh pr checks` and `gh pr view --json mergeStateStatus` both had nothing to report. The missing term in the predicate was `state`: `MERGED` is a terminal state that a check-tally cannot express. A watcher over PR state must read `state` + `mergedAt` first and only then count conclusions, and it should treat "query returned no rows" as *unknown*, never as *settled* — the same rule that caught the truncated `--list` probe, applied to my own tooling.
- **`Fixes #N` reconciles the tracker and nothing else (2026-10-05, #836 → #851)**: the squash landed on `2f26214`, GitHub auto-closed #824, and `plans/ACTIONS.md` on that same commit still carried `cover_sigterm_in_server_shutdown` with `status: in_progress` and notes asserting `grep -rn "SIGTERM" src/ tests/ crates/` = 0 — three days stale in three commits, because the file's own header rule ("when an action completes, remove it here") has no checker while the prose around it does. Two sibling entries had drifted identically the same morning. `grep -rln 'ACTIONS\.md\|GOAP_STATE\.md' scripts/ .github/workflows/` returns four scripts and every one of them *writes* the file; none validates it. When a workflow depends on a human remembering a step, the step's cost is not the memory — it is the false world state the next session plans from. Filed as #851 with the reconciliation rules and the offline-skip precedent (`validate.sh:263-269`) spelled out.
- **A 404 on the legacy branch-protection endpoint is not absence of protection (2026-10-05, published and retracted)**: I roasted #845 claiming *"`main` is not protected"*, sourced from `GET /repos/…/branches/main/protection` → 404. Ruleset-protected branches return exactly that, because the ruleset is a different object: `GET /repos/…/branches/main` → `protected: true`. The correct finding is narrower and worse: ruleset `12897801` requires only `Build CLI (linux-x64)`, `Codacy Static Code Analysis` and `commitlint`, so `lint`/`test`/`mutation-test` are not merge blockers (#850). Mechanical rule: a single-endpoint negative is a claim about *that endpoint*, not about the system — enumerate the endpoints that can express the property (branch, rulesets, `mergeStateStatus`, `required_status_checks`) before publishing a absence-of-anything. When the wrong claim is already public, post an erratum on the same thread rather than editing it away.

- **Hook presence is not hook execution (2026-10-08, PR #862)**: a fresh clone has no local Git configuration. CI must bootstrap before a strict installation gate; the gate must validate both persisted and effective paths, not accept any nonempty value. A linked worktree shares local configuration, so use a relative `.githooks` path and resolve the active root through Git in common-dir fallback hooks. Test actual commits in both worktrees and a fresh clone, including disabled paths and failing gate commands. Send error diagnostics to stderr.
- **An empty branch is a resubmission that passes every title-level check (2026-10-09, #860)**: `gh pr diff` empty, `changed_files: 0`, and `git diff <merge-base>..<head> --stat` empty while `git diff main..<head>` shows files only because `main` moved on; `git show --stat` on each commit separates the two cases — both `perf` commits here were empty and the merge commit merely re-added `main`'s content, so merging would have changed nothing. Verify a PR still has content before arguing about it.
- **A green CI can be green about another package (2026-10-09, #866)**: this repo's root manifest is a package *and* a workspace with no `default-members`, so `cargo metadata`'s `workspace_default_members` is the root package only; root-level `cargo clippy --all-targets --all-features` and `cargo test --all-targets --all-features` never select member crates, the workspace matrix runs `cargo test -p <crate> --locked` with default features, and only `experimental-neural-circuit` is forwarded from the root. A feature-gated member module (e.g. `csm-chaos`'s `experimental-coupled-lorenz`) is compiled by no job — reproduced with a two-package fixture where `cargo test --all-features -- --list` lists the root test only. Compile and test it locally with `cargo test -p <crate> --features <feature>` before calling it verified.
- **cargo-mutants' `outcomes.json` speaks variant names, and a lowercase compare turns caught mutants into 0% (2026-10-09, #861 review)**: in 27.1.0 (`cargo_mutants_version` in the file) each outcome's `summary` is `CaughtMutant`/`MissedMutant`/`Timeout`/`Unviable`/`Success` (baseline), `scenario` is the string `"Baseline"` or `{"Mutant": {name,file,...}}`, and the document's top level carries `caught`/`missed`/`timeout`/`unviable`/`success`/`total_mutants` aggregates. A parser that lowercases the summary and compares it to `caught`/`missed` increments only `total`; because `stats` is then non-empty, a log-regex fallback never runs, and the module inventory reports 0.0% for files whose mutants were in fact caught. Reproduced on two real files (`mutants.out.old`: top-level 3 caught / 2 missed, parser rows 0/0). Map the variant names explicitly, ship a fixture with a real `outcomes.json` snippet, and cross-check per-file sums against the top-level aggregates.
- **CodeQL's `actions/cache-poisoning` queries key on the *trigger*, not the cache (2026-10-10, #861)**: the query docs state it "reports only workflows whose trigger can write to [the default-branch cache] scope" — a `workflow_run`-triggered workflow has read-only scope and is exempt, while adding `workflow_dispatch` next to a `head_sha` checkout produced five `poisonable-step` annotations on the same file. The combination that holds together: no write-capable trigger, `ref: github.event.workflow_run.head_sha` (the gate must test the SHA CI validated), `persist-credentials: false`, minimal `permissions`. Repro/docs: https://codeql.github.com/codeql-query-help/actions/actions-cache-poisoning-poisonable-step/
- **A bot's merge resolution can silently revert main (2026-10-10, #861)**: the branch's own commits touched no persistence file, yet after the bot merged `main` the branch tree lacked main's `query_count` API and its test — the resolution had favored the old side, and every check stayed green on the rewritten history. The guard is a content check against main (`git diff --stat origin/main...HEAD` **and** `git diff origin/main HEAD -- <dirs main recently touched>`); rebuild as `main` + intended files rather than trusting the merge. `--force-with-lease` detects remote movement, never content loss.
- **Sonar `python:S2083` is a dataflow property, not a validation property (2026-10-10, #861)**: a basename-regex "sanitizer" still flags because `pathlib.Path(argv[1])` remains tainted input; a module that takes **no path argument at all** (fixed relative file, stdout output) has no dataflow to report. Removing the input beat defending it — and it deleted the ReDoS-prone log parser and a Codacy CWE-377 allowlist along the way.
- **A rewrite leaves lint debris behind (2026-10-10, two same-day instances)**: `import sys` survived the argv removal (Codacy F401, the only red required check left), and literal backticks in a fixture's expected rows tripped SC2016 (silenced with a justified `# shellcheck disable=SC2016`, as this repo does). Run `shellcheck` and a Python linter over rewritten files before the push decides for you.
- **commitlint validates the PR title as captured in the run's event payload (2026-10-10, #869)**: the title was PATCHed from `fix(scripts)` to `fix(lints)` *after* the push that created the run — the in-flight `Validate PR title` step still fed the old scope to commitlint and went red while the commit check on the same run passed. Patching a title does not retro-fix a queued run; refresh the head (an identical-content `--amend` plus force-push is enough) so the new `synchronize` event carries the current title.
- **A wired gate walks every local tool directory unless excluded (2026-10-10, #869)**: `check-docs-links.sh`'s `find` excluded `target`, `.git`, `plans/.archive`, `.mimocode` — but not `node_modules` or the workspace's `.qoder`/`.opencode` trees. Measured on this workstation: 473 findings in 5m48s (448 under `.qoder`) before, **0 findings in 13s** after adding `*/node_modules/*`, `.qoder/*`, `.opencode/*`. A gate that fails on a developer's machine while passing on a clean CI checkout teaches people to ignore it; exercise a newly wired gate against a tree with local caches, not only the checkout.
- **`--force-with-lease` compares against the remote-tracking ref, which your own push does not update (2026-10-10, #861/#869)**: after pushing a rebuild, `origin/<branch>` still pointed at the pre-push head, so the next leased force-push was rejected "stale info" until the branch was re-fetched. Fetch the branch immediately before each leased push (or pass the expected sha taken from that fetch).
- **A monotonic A→B→A′ series is drift, not the diff (2026-10-10, #871)**: on this host, `find_similar_graph_500x20_d3` medians read 1.803 ms (main) → 1.420 ms (main + PR) → 1.332 ms (main restored) — every success runs faster regardless of code, because page cache and CPU frequency recover across the session. Criterion's paired comparisons followed: A→B `[-7.5%, +3.1%, +14.0%]`, p = 0.58 (inconclusive), then B→A′ `[-25.2%, −20.9%, −16.0%]`, p < 0.01 *against* the claim. Two controls worth keeping: interleave legs and require the sign to repeat before attributing anything to a diff, and recompute the percentage a body prints from its own numbers (657.37 → 648.80 µs is −1.3%, not the "~3.8%" the same sentence claimed — an independent refutation that needs no runner at all).
- **An umbrella action decomposes, but its exit criterion does not (2026-10-10, #829)**: the six zero-caller gate scripts were each resolved by a child PR (#846 → #869) while the parent queue entry stayed `in_progress` advertising `single_gate_graph: true`; no child re-ran the parent's criterion, so the queue carried an unverified effect until the umbrella was closed on its own re-measurement. When an action splits into child issues, the child that lands last should re-run the parent's exit criterion — otherwise the umbrella's own claim is the one thing nobody checks.
- **A gate that reaches into `target/` breaks the moment a developer points CARGO_TARGET_DIR elsewhere (2026-10-10, #829 round)**: this workstation sets `CARGO_TARGET_DIR=/home/do/git/d-o-hub/rust-self-learning-memory/target` (a shared cache), so `validate.sh`'s npm smoke step built `csm` successfully and then failed on `cp target/release/csm` — green in CI, red for the developer whose env the gate never simulates. The fix is to resolve the artifact exactly like cargo does (`"${CARGO_TARGET_DIR:-target}"`); unset behaves identically to before, and CI never sets it. The same pattern sat in `verify-memory-roundtrip.sh:60-66` and `pre-release-validate.sh:93`.
- **`scripts` is not a commitlint scope (2026-10-10 #869 → 2026-10-11 #876)**: `commitlint.config.cjs`'s scope-enum allows `lints`, `build`, `ci`, `workspace`, `loc-gate`, `agents` and ~26 others, but **not** `scripts`; two consecutive rounds wrote `fix(scripts)` for gate-script work and learned it from the commitlint job (`✖ scope must be one of [...]`). Grep the enum before naming a new scope — the natural name is the one the enum lacks.
- **A bounded Cargo job count must ship with a bounded job budget (2026-10-12, #878)**: setting `CARGO_BUILD_JOBS: "2"` halved compiler parallelism and pushed the `lint` job past its `timeout-minutes: 15` — two consecutive runs were killed at **15m16s** and **15m19s** (reported as `cancelled`, not `failure`) while every other job kept headroom (test 9m/30m, wasm 5m34s/30m, mcp-feature 4m26s/45m). Main's lint takes 12m59s at the default job count, so the bound spends the margin; the fix is part of the PR (`timeout-minutes: 30`, `1560d03a`) with the measurements in the comment. A CI-memory fix is also a CI-time change — measure the jobs it slows, not just the RSS it saves. GitHub reports a job killed by its own timeout as `cancelled`, so the duration against the configured budget is the disambiguator.
- **The queue-gate STALE window fails every open PR, not just the trunk (2026-10-12, #880 → #878)**: `Fixes #828` closed the issue at merge while the queue entry stayed until the close-out PR, so in that window *any* PR running `validate.sh` fails `lint` with `STALE: action 'generate_skill_catalog_and_agent_context' ... CLOSED` (measured: #878's lint red at 10:15 with the entry still in `main`). The close-out PR is on the critical path for whatever merges next — sequence it before the next PR's final rebase, or the whole queue pays a re-run.
- **A bot resubmission can re-file a measured-closed idea a third time and carry duplicated state edits (2026-10-12, #875/#879)**: both re-added the #800/#814 `permute` zero-shift hunk (81.7 → 57.3 ns direct; 2 684 → 2 734 ns product = noise → closed no-impact) with no bench and no `## Performance Evidence`, and #875 additionally re-applied the #829 close-out bookkeeping (`queued_actions_count`, `action_last_completed`, entry removal) that had already landed. Grep `plans/PR_ROAST_*.md` for the symbol before writing a fresh verdict, and diff the branch's non-code hunks for duplicated state edits.
- **A bot's rebase can revert merged work wholesale — rebuild, don't reconcile (2026-10-12, #878)**: after two landed PRs (#880, #881), the Jules head `9ad593c1` re-added a closed queue entry, restored a retired script, deleted a new fixture and reversed the `context.yaml` refresh — 466 insertions/677 deletions against `main`, while every check on the branch was green about *its own* tree. Reading `git diff origin/main...HEAD --stat` before trusting any bot head is what caught it; the fix is `origin/main` + the branch's real commits (`git cherry-pick` them), `git diff origin/main --stat` to prove the file list, then `--force-with-lease`. Resolving the bot's resolution re-imports the revert.
- **A zero-init/"MaybeUninit" premise is checkable from codegen, and initializer *position* is not the fix (2026-10-15, #893)**: `from_bytes` transcribed verbatim from `main` and the PR head folded to the **same address** on `rustc 1.88.0` (`nm -C --defined-only dse` → both `0x14b50`, `memcpy` only, no `memset`) — the `[0u128; 80]` initializer was already dead-store-eliminated, exactly as #783 measured on 1.98.1. The `permute` half is worse: main's aligned path emits `memset` + `memcpy`, and the PR's shape (initializer moved *inside* the branch, after `word_shift == 0 → return *self`) **still emits the `memset`** for `word_shift != 0` — LLVM cannot prove `result[..80-w]` + `result[80-w..]` covers all 80 words for a runtime `w`, so only the short-circuited path loses it, and that path is #800's measured-closed change (81.7 → 57.3 ns direct, 2 684 → 2 734 ns product = noise). Recipe: copy both bodies with `#[no_mangle] #[inline(never)]` into one binary, `nm` for address folding, `objdump -d | grep memset|memcpy`; detail in `.agents/skills/pr-roast-triage/references/codegen-and-measured-claims.md`.
- **Both halves of a claimed perf pair can be false, in opposite directions (2026-10-15, #889; same rule as 2026-10-02)**: the body claimed "~4.51 µs → ~675 ns (~85 %)", and two out-of-tree worktrees with one probe, 200 000 iters/arm, 6 interleaved rounds measured `main` 590.6/577.3/581.0/572.2 ns vs head 468.3/459.6/457.5/494.0 ns ⇒ **−20 %**, real but 4× smaller than claimed, while the claimed "after" (675 ns) is *slower* than the head's own measured time (468 ns) and the claimed "before" is 7.6× the measured baseline. `4.51 µs` was #776's own claimed post-change number for **3-token** input, carried into the new body as the "before" — cross-check a resubmission's pair against the predecessor's roast record. A correctly parameterized bench (this one *does* enter the fast path, unlike #800's `permute(321)`) does not fix a false body: the gate reads the body.
- **A test whose input cannot separate the two paths it compares kills no mutant (2026-10-15, #889)**: the new `encode_single_token_fast_path` asserts `encode("hello") == token_to_hvec("hello")`, which the *slow* path also satisfies (`bundle(&[v])` returns `v`, `permute(0)` is identity), so the mutant `tokens.len() == 1` → `!= 1` survives — verified by applying it and running `cargo test --release -p csm-core-lib --lib encoder`: **10 passed, 0 failed**. Use an input where the branches differ (`encode("alpha beta gamma") != token_to_hvec("alpha")`) or count allocations.
- **`scripts/goap-orchestrator.sh plan` dirties a *tracked* file (2026-10-15)**: it `cat >`s `plans/GOAP_ORCHESTRATOR.md`, emitting one action per open-issue **label** (a single three-label issue became actions 1–3, all `#833`) and replacing #530's orchestrator runbook text. Every session that runs it starts with a modified tracked file that `git status --short` reports; the generated state belongs in a gitignored path (or a `git restore` before commit), and a tracked file a script rewrites will be committed by accident sooner or later.
- **A dependency bump can break the MSRV pin with no visible cause (2026-10-15, #887)**: `uuid` 1.26.1 → 1.28.0 in `/fuzz` failed `Fuzz Workspace Build` with `uuid@1.28.0 requires rustc 1.89.0`, while `rust-toolchain.toml` pins `1.88.0` and the workspace declares `rust-version = 1.88`. crates.io `rust_version`: 1.26.1 → 1.85.0, **1.27.0 and 1.28.0 → 1.89.0** — so the `--precise` downgrade cargo suggests lands on the version already in the lock and there is no compatible upgrade above it. Check `rust_version` for the target *and* the next version before calling a lockfile bump trivial; the choice is a dependabot `ignore` (with a "remove when the MSRV moves" reason) or an MSRV move, which is a whole-repo decision because `rust-toolchain.toml` is consumed by every CI job.
- **An empty GOAP queue is a legitimate terminal state that the reconciliation gate could not express (2026-10-15, #833)**: `scripts/check-goap-queue-issues.sh` failed closed on `parsed 0 actions … Both fail closed`, so the queue could never be *correctly* emptied — the first PR to do it (this one) would have been blocked by the gate that exists to keep the queue honest. Counting alone cannot distinguish "every action landed" from "the anchor broke"; the fix reconciles two independent signals (an unparsed queue passes only when `GOAP_STATE.md` declares `queued_actions_count: 0`, and the STATE checks still compare the declared count against the parsed length). The fixture proves the tolerance does not neuter either half: an OPEN `GOAP:` issue with no queue entry is still `UNQUEUED`, and a declared `1` over an empty queue still fails closed (50 → 54 assertions). General rule: a fail-closed guard needs its *pass* state expressible, or it makes the terminal state unreachable.
- **`#[cfg(test)]`-only modules generate no mutants (2026-10-15, #833)**: `cargo mutants --list --file 'src/mcp/tools_tests.rs'` reports 0 while `--file 'src/mcp/schema.rs'` reports 13, so a baseline that excludes `*_tests.rs` matches the profile's real scope — no scope caveat is needed when citing such a run. Read the same file with and without the glob before writing "the profile sees more than I measured".
- **The only route to rmcp's `ServerHandler` trio inside `--lib` is a real server on a duplex transport (2026-10-15, #833)**: `initialize`, `list_tools` and `list_resources` take `RequestContext<RoleServer>`, which a unit test cannot construct, so `handler.get_info()`-style direct calls cover the rest of the trait surface but not these three. `rmcp::serve_server(handler, (read, write))` accepts a `tokio::io::split(duplex)` tuple (`IntoTransport` is implemented for `(R, W)`), and the client half speaks newline-delimited JSON-RPC. Two traps, both hit: `serve_server` *awaits the initialize request* before returning, so the client exchange must run concurrently (a `tokio::join!`); and a JSON-RPC **notification** carries no `id`, so awaiting a matching reply for `notifications/initialized` deadlocks the handshake — send it and read nothing. Finish by dropping both client halves and bounding the server task, or the test sits in its own timeout for the full duration (measured: 30 s of dead wall clock, now 0.01 s).
- **A test that writes into the checkout must clean up on the failure path too (2026-10-15, #833)**: the MCP `memory_export` tool writes `export_<epoch>.json` into the process working directory, and `.gitignore` only covers `export.json`, so a mutant that made an assertion fail left an untracked artifact behind (`export_1792076038.json` was found after the baseline run). A `Drop` guard removes it whether the assertions pass or panic. Same class as the `--database` rule for spawned CLIs: a test that touches the repository's own tree must be hermetic on every path, not just the green one.
- **`--in-place` is the only workable cargo-mutants mode on this workstation (2026-10-15, #833)**: the copy-based parallel mode puts its scratch tree under `TMPDIR`, and pointing `TMPDIR` at `/var/tmp` (on the 59 GB root volume, because `/tmp` is a 7.8 GB tmpfs that ENOSPCs with three job copies) breaks six repo tests with `absolute paths must be within current working directory or /tmp` — the framework's own path guard. In-place serial (`-j 1`, one target dir) measured 86–108 s per mutant with `CARGO_BUILD_JOBS=2` and 3–6 s of tests; raising `CARGO_BUILD_JOBS` to 6 locally is safe for the rebuild (the CI memory bound is not the dev box's). Budget ~1 h for 40 mutants here, and prefer `--re` selection over re-running a whole file when only some mutants were missed.
- **Adding a file under `src/` moves three derived artifacts, not one (2026-10-15, #833)**: `docs/architecture/context.yaml`'s `modules_under_loc_limit` (it counts `src/**/*.rs`), `llms-full.txt` (the generator emits a `## <file>` heading per source file, so even a `#[cfg(test)]`-only addition makes it stale — `check-llms-sync.sh` catches it), and `tests_count` when tests are added. The LOC gate also applies to *test* modules: the first draft of `src/mcp/handler_tests.rs` was 606 lines and had to be split by extraction (`wire_tests.rs`) rather than by stripping comments.
- **A `| head -N` on a gate's producer is a latent commit-blocker under `set -o pipefail` (2026-10-15, hook fix)**: `.githooks/pre-commit` ran `coverage-report.sh inventory | head -8`; the inventory emits 17 lines, `head` closed the pipe after 8, the producer's remaining writes raised `BrokenPipeError`, and the hook exited 1 with no repo content involved — the commit was refused. It was **pre-existing and flaky**: a clean `origin/main` worktree reproduced `rc=1`, the identical pipeline returned `rc=0` on a retry, and nothing had blocked because the hooks were never installed in this environment (`AGENTS.md` Rule 3 makes installing them mandatory, so the bug became live the moment `scripts/install-hooks.sh` ran). The fix captures the producer's output and prints the prefix with `sed` (drains the stream; no early close) and keeps fail-closed via `set -e` + `|| exit 1`. Rule for hooks: never pipe a gate's producer into an early-exiting consumer under `pipefail`; and when a hook is installed for the first time, run it once against a clean tree before trusting the commits it gated (a green `validate.sh` hooks *fixture* proves the configuration, not the real-tree path).
- **Mutation CI has three entry points and they do not share a scope (2026-10-15, #833 profile change)**: the PR job (`ci.yml`, 45 min) runs `mutation_test.sh --ci fast`, which is `--in-diff` against the base with `--lib` and `JOBS=1` — the mutant set follows *changed lines*, so a diff whose `src/**` lines are `#[cfg(test)]` modules selects none. The Pre-Release Gate (`pre-release-gate.yml`, 120 min) runs `fast --ci` on a `main` push, where the three-dot diff is empty, and the script's own comment documents the resulting clean skip (a full-tree pass there was measured at ~1288 mutants / ~390 min against a 120 min budget). Only the scheduled `Full Mutation Sweep` (`scheduled-evidence.yml`, 180 min, `MUTANTS_JOBS=4`, threshold 80) runs `full --ci` over the whole target set — and it is *already* red today: its sole run was `cancelled` at exactly the 180-minute cap (`2026-10-11T10:43:36Z → 13:43:56Z`). Consequence: removing a module's mutation exclusions costs the PR path nothing and adds its mutants only to a job that cannot finish anyway, so the argument for the exclusions was budget theatre — the real fix is a sweep budget that matches the work (sharding/cap), not permanent invisibility. Read the three call sites before claiming a mutation-profile change is "free" or "risky".
- **A full disk disguises itself as a source error inside `cargo-mutants` (2026-10-15, #889 re-creation)**: the in-place run reported `error: could not compile chaotic_semantic_memory (test "test_advanced_ttl") due to 1 previous error` and `ERROR cargo build failed in an unmutated tree, so no mutants were tested`, while `cargo test --no-run -p chaotic_semantic_memory --test test_advanced_ttl` compiled cleanly and `cargo clippy --all-targets --all-features -- -D warnings` was green. The real cause was `No space left on device` — `/` (103 GB) was **100 % full**, visible only in the verbose log (`-v`: `ERROR scenario execution internal error err=write message to log … phase=Build`). `target/` had reached 63 GB, 62 GB of it `target/debug`, because an in-place mutation run rebuilds each mutant into a new fingerprint directory: the 68-minute #833 baseline plus two Criterion bench builds were enough. Deleting `target/debug/incremental` (9.0 GB) restored headroom; when a mutation run misbehaves, `df -h /` and `du -sh target/debug` are the first two commands, not the diff. A truncating `tail` hid this once already — the mutator's own error line was 12 lines above the identifier the `tail -12` kept.
- **Mutation-run tooling facts worth not rediscovering (2026-10-15)**: `cargo-mutants` has **no positive filter** — the only name filter is `-E/--exclude-re` (a `--re 'regex'` I invented was silently ignored, and the run mutated the *default* package instead of the one I meant), so scope a run with `--file` or by invoking from the package directory. `--file` takes a **workspace-relative** path even when run from a member's directory (`--file crates/csm-core-lib/src/encoder.rs` listed the mutants; `--file src/encoder.rs` listed none). Passing `-p other-crate --lib` after `--` only changes the *test* command, not mutant generation, so a root-package run tested against a member's tests reports misleading `MISSED` entries. And the space is reclaimable surgically: `cargo clean -p csm-core-lib -p chaotic_semantic_memory` removed **14 837 files / 54.9 GiB** while leaving third-party dependencies compiled.
- **One red job can red an entire second workflow — diagnose the trigger, not the gate (2026-10-16)**: `Pre-Release Gate` triggers on `workflow_run: workflows: ["CI"], types: [completed]` with **no conclusion filter**, while each of its jobs is gated on `github.event.workflow_run.conclusion == 'success'`. So when any job in `ci.yml` fails, the gate runs with every job *skipped* and `gate-summary` (which runs `always()`) fails. A `Cargo Deny` advisory failure therefore showed up as two red workflows on every push from 2026-10-13, and the gate's own verdicts (mutation sweep, security audit, version triad, wasm smoke) never executed at all. Two consequences: a chronically red gate is usually a *cascade*, so start from "which job made the triggering CI run fail", not from the gate's job logs (they are empty — every job skipped); and a gate whose summary cannot distinguish "not run" from "failed" reports a verdict it never reached.
- **`cargo deny` advisory failures are not the FlakeHub flake, even when the log is full of nix warnings (2026-10-16)**: the job's log carries `warning: unable to download '…narinfo': HTTP error 503` / `Egress is over the account limit` plus `warning[advisory-not-detected]` lines that look like the documented infrastructure failure, but the real verdict is the summary line (`advisories FAILED, bans ok, licenses ok, sources ok`) followed by version-gated `error[vulnerability]` blocks that each name a crate, an advisory ID and a `Solution:` line. Read the verdict before concluding "infra": the fix here was one `cargo update -p rustls` (`0.23.45 -> 0.23.46`) clearing four advisories (RUSTSEC-2026-0346/0347/0348/0349) rather than an ignore, and ignoring a TLS advisory that has a patched release is exactly the kind of change the additive-only `deny.toml` rule exists to catch.
- **Run the full local gate with `CARGO_INCREMENTAL=0`, after a `cargo clean` (2026-10-16)**: `validate.sh` builds and links ~70 test binaries; with incremental compilation enabled `target/` reaches ~60 GB on this box, and a dependency bump forces every one of those binaries to be relinked. Twice that ended as `/usr/bin/ld: final link failed: No space left on device`, surfaced by cargo as `could not compile … due to 1 previous error` — which reads like a source error. CI exports `CARGO_INCREMENTAL=0` for exactly this class of pressure; matching it locally (and checking `df -h /` first, since the same message also came from a genuinely full disk during a mutation run) is what makes a full validation fit.
- **A delegated roast's conclusion is a lead, not evidence (2026-10-16)**: two of the three "blocking" findings in a delegated report were wrong — `experimental-svsc-4d` *is* declared (`crates/csm-chaos/Cargo.toml:19`, with `required-features` on its bench at `:63`), and the PR's lock churn did *not* revert the day's security bumps (the branch's `Cargo.lock` carries the same `rustls 0.23.46`, `quinn-proto 0.11.19`, `chacha20 0.10.2` as `main`). Both were one command away (`git show <branch>:<file>`), and both mattered: one would have closed a PR on a false blocker, the other would have asserted a security regression that did not exist. Check a delegated claim with the direct read, especially when the claim is a *direction* — does this diff add the fix or remove it?
- **`git diff A...B` cannot answer "does B revert A's fix?" (2026-10-16)**: three-dot compares `B` against the **merge base**, so `-version = "0.23.45"` / `+version = "0.23.46"` means *B carries 0.23.46* and says nothing about `A`. To test a revert, read the branch's own file (`git show <branch>:Cargo.lock`) or use a two-dot diff against `A`. The delegated report read the three-dot hunk as "old = main" and concluded the opposite of the truth.
- **A delegated agent may write into the repo even when told not to (2026-10-16)**: after a read-only delegation, `git status --short` showed an untracked `ROAST_P900.md` in the repo root. Run `git status --short` after every delegated investigation and before staging anything; the agent's artifact belongs in its report, not in the tree.
- **Don't parse a PR number out of `gh pr create`'s stdout with an anchored grep (2026-10-16)**: `PR=$(gh pr create … | grep -oE '[0-9]+$')` returned empty, so a public close comment went out as "Re-created as **#**" and had to be patched afterwards via `gh api -X PATCH …/issues/comments/<id>`. The URL `gh` prints is not guaranteed to end the captured buffer, and the failure mode is a *published* artifact with a missing reference — which no local check catches. Resolve the number separately (`gh pr list --state open --json number,headRefName`, or `gh pr view --json number` on the branch) and inspect it before it lands in a comment.
- **`gh pr checks` cannot be parsed by whitespace, and `MERGEABLE/BLOCKED` never says why (2026-10-16)**: the command has no `--json` flag, and its rows carry check names containing spaces (`Build CLI (linux-x64)`, `Codacy Static Code Analysis`), so `awk '{print $1 $2}'` read those rows as nameless with no status. From that I concluded a superseded run was blocking a merge — and acted on it: the rerun I started put `Build CLI (linux-x64)` and `mutation-test` back into `queued` for that head, which is what actually held `MERGEABLE/BLOCKED` until it completed. Use `gh api repos/<o>/<r>/commits/<sha>/check-runs` for per-context truth, `gh api repos/<o>/<r>/rulesets` (+ `/rulesets/<id>`) for the requirements (branch protection 404s here, so the rules live in ruleset `12897801`), and GraphQL `reviewThreads` for thread resolution. Two riders: the earlier "cancelled sibling run" explanation was never established and is withdrawn, and a rerun is not a neutral action — it re-arms the gate it was meant to clear. Written up in `.agents/skills/github-ci-guardrails/references/gh-ci-truth.md`.
- **A benchmark that has never executed the code under test since a fast-path guard landed (2026-10-17, #909 ← #891)**: `benches/rerank_benchmark.rs:19` prefills candidate 0 with `score = 1.0`, and `MmrReranker::rerank` early-returns the whole selection loop when `candidates.first().score >= 0.99`, so every `mmr_rerank/*` id times the fast path — the id #891 cited for "60.24 → 56.47 µs (~6.2 %)" never ran the diff. Marker proof (env-gated `Once` `eprintln!` in a scratch worktree): `fast_path` for every original id, `slow_path` only after prefilling scores below 0.99. Attribution needs a per-unit probe: with `top_k = 1` (the whole update pass is dead work, ~5× the relative signal of `N = 500, k = 10`) four interleaved legs repeated the sign (base 85.7–95.3 µs vs head 51.8–55.6 µs, p = 0.00), while the same diff compared on the blind id read −3.5 % (p = 0.38) then +10.2 % (p = 0.01, "regressed"). One leg of the `k = 10` set was contaminated by a foreign `cargo-nextest` build (7 `rustc`, load 5–9) — name and exclude such legs by their absolute times rather than averaging them in.
- **A predecessor closed without a valid measurement passes on the demand, not a verdict (2026-10-17, #909 ← #891)**: #891 ("skip final MMR similarity update") was closed by the owner with no comment three days earlier, on the same base blob `26e262b8` and red on the same ADR-0095 step; its only number came from the blind bench above. Rule 17's inheritance shortcut applies to *measured* closes — otherwise the resubmission inherits the evidence demand, and re-filing the same blind bench does not discharge it.
- **A guard correct only because of statement order should be named, not inlined (2026-10-17, #909)**: `selected.len() + 1 < top_k` equals the loop's continuation condition only while `selected.push` stays *after* the update block; #891 wrote the same condition as `selected.len() < top_k` with the push moved above. Both are correct in place, and each breaks under the other's refactor. Measured sensitivity: mutating to `+ 2` fails 2 of 58 `csm-retrieval` lib tests (`test_mmr_reranker`, `test_mmr_lambda_zero_score_is_negative_after_first_selection`), while the framework pipeline test cannot see it — `probe_with_rerankers` passes `actual_initial_k` to `rerank` and truncates afterwards, so a changed tail pick is discarded.
- **A PR body edit does not trigger a run — patch the body before the push that does (2026-10-17, #909)**: `ci.yml`'s `pull_request` trigger uses the default `opened/synchronize/reopened`, and the ADR-0095 gate reads `github.event.pull_request.body` from the run's *payload*, so `gh api -X PATCH .../pulls/<n> -F body=…` alone produces no run and editing after a push leaves the in-flight run reading the old body. Sequence the evidence into the body first, then push; validate the body locally with `python3 scripts/check-perf-pr-evidence.py "$TITLE" "$BODY"` — the old body reproduces the CI failure exactly (`missing '## Performance Evidence' section`) while the new one prints its `shape OK — benchmark ids: …; artifact: …` line before GitHub is touched.
- **Editing a SKILL.md is itself a gated change (2026-10-17)**: `scripts/validate-skill-format.sh` is fail-closed and caps every SKILL.md at 250 lines — the #909 hardening first landed at 251 and failed until a line was cut. It also resolves any `references/…`-anchored token against *that skill's* directory (`scripts/….sh` falls back to the repo root; `.py` tokens are not collected at all), so cross-skill pointers must be prose ("the `bench-blindness` reference in the `pr-roast-triage` skill"), never a `references/…` path the skill does not contain. Changing a frontmatter `description` regenerates the gated `CATALOG.md` (`scripts/gen-skill-catalog.sh`) and is the routing surface for `scripts/skills-suggest.sh` — verify a rewrite with the ranker.
- **The LLM-context drift gate fails on in-flight untracked files, and its arithmetic names them (2026-10-17)**: `tests/validate_llm_context.py` reported `modules_under_loc_limit 97/97 != live src/**/*.rs count 100`. `git ls-files src | grep -c '\.rs$'` = 97 (exactly the declared value) and `find src -name '*.rs' | wc -l` = 100; the delta was precisely three untracked `src/mcp/*_tests.rs` files from another session. This is the diagnostic counterpart to the 2026-10-15 obligation entry: compare tracked vs live before blaming your own edits, and leave the counter bump to the change that added the files.
- **Copying files out of a worktree whose branch lags `main` silently reverts `main` (2026-10-17, #909 hardening PR)**: six of the twelve copied paths were already newer on `origin/main` (#907/#895/#894 landed while the worktree sat on an ancestor commit), so whole-file copies into a fresh `origin/main` worktree re-introduced the older content — `git diff --stat origin/main` showed 220 deletions in a supposedly additive PR before the fix. Gate every path: `git diff --quiet <branch-head> origin/main -- <path>` (SAME ⇒ the copy is a clean delta; DIFF ⇒ re-apply only your edits onto the `origin/main` version). The comparison must be against `origin/main`, never against the worktree's own HEAD.
- **A bot's head can be *ahead* on some files and *behind* on others — classify per hunk, not per file (2026-10-17, #910)**: the deleted hunks were not one class. `doc = false` on the root's `csm` bin, the backticked doc lines in `crates/csm-embedding/src/projection.rs` and `benchmarks/src/cli.rs`, and the rewrite of `crates/csm-cli`'s bin name were the bot's *own fixes* for fallout of its change; dropping them re-broke exactly the CI stages the bot had patched (`document output filename collision` and four `unresolved link` errors, both reproduced locally with `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`). The discriminator is one command per candidate hunk: reproduce the failing stage, then read the error against the candidate — a "revert" that fixes a failure the change causes is a fix however crude it looks. The rename stayed rejected on merit (it renames a published binary), not on age.
- **Widening `default-members` breaks every bare cargo command whose assumption was "one package" (2026-10-17, #910)**: `cargo doc` refuses two bins sharing a rustdoc output path (the root's `csm` and `csm-cli`'s); `cargo build --bin csm` matches both and both link to `target/<triple>/release/csm` — a deterministic `LNK1104` on Windows (`Build CLI (windows-x64)` red while Linux survived on build order); an unqualified `--features <name>` now resolves against every selected package; and `cargo check --target wasm32 … --features wasm` selects a workspace that cannot build for wasm. Enumerate the invocations before pushing (`grep -rn 'cargo \(build\|doc\|check\)' .github/workflows scripts`) and scope each with `-p <crate>`.
- **A widened workspace clippy makes the local hooks unusable long before it makes CI slow (2026-10-17, #910)**: no bare cargo command touched `csm-duckdb` before this change — the root does not depend on it — and its bundled DuckDB C++ build is ~20 minutes cold. The pre-commit hook was killed at 15 minutes inside `libduckdb-sys`, the full workspace build does not fit the 7.5 GB `/tmp` tmpfs (`Disk quota exceeded`, os error 122), and `pre-push` — which kills its payload at 180 s and then *rejects the push* (rc 124) — refused the first attempt. Both hooks now pass `--exclude csm-duckdb` while `scripts/validate.sh` and CI keep the bare command. A hook with a timeout budget is a bounded subset by construction; when a change widens what the bare command selects, the hook needs the exclusion, not a longer budget.
- **`git commit --amend` after another file cites the commit invalidates the citation (2026-10-17, #910, twice)**: staging the hook-regenerated `llms.txt` with `--amend` moved the rebuild commit `891e8892 → 93046900` *after* `plans/PR_ROAST_2026_10_17.md` had cited the old value, and a second amend did it again to `b89e1aa7`'s sibling. Either commit the citing file last, or write the citation only once the cited commit is final — and re-check the file against `git log --format=%h` immediately before pushing.
- **`llms.txt` embeds the root `Cargo.toml`, so a manifest change regenerates it (2026-10-17, #910)**: `gen-llms-txt.sh` reproduces the manifest, so adding `default-members` and `doc = false` left `llms.txt` dirty after the commit that had staged the pre-hook copy — the `check-llms-sync.sh` stage in `validate.sh` compares it, and the diff is exactly the added manifest lines. Stage the regenerated file with the manifest change; the pre-existing `src/**/*.rs` case in these notes has the same shape.

- **A registry credential can be validated only by using it (2026-11-05, ADR-0104)**: crates.io serves
  `/api/v1/me` behind `AuthCheck::only_cookie()`, so a bearer token never gets 200 — valid, expired or revoked.
  The #967 pre-flight required 200 and therefore could only ever fail, and its fixture stubbed the 200, so the
  dead step survived review. With no read-only endpoint for trusted-publisher configs either, the decidable
  checks are: did the exchange return a non-empty token, did any publish hit 401/403, and does the sparse index
  agree with the version the run claimed. Ask what an endpoint *can* answer before writing a gate on it.
- **Trusted publishing constrains the trigger, not the job (2026-11-05, ADR-0104)**: `handle_github_token_inner`
  refuses OIDC assertions minted from `workflow_run` and `pull_request_target`, so a crate-publishing job
  inside a `workflow_run`-triggered workflow cannot be fixed by editing that job. And a tag trigger is not a
  substitute when the tag is pushed with `secrets.GITHUB_TOKEN` — a `GITHUB_TOKEN` push spawns no run. Both
  dead ends are invisible in the RFC's happy path and obvious in the server's code; read the verifier before
  designing the caller. The minted token is also scoped to the subset of crates whose configs match, so N
  crates with N configs fail as a **partial publish** — the answer is an idempotent loop plus a final
  reconciliation over the whole set, not a pre-flight query.

## CI Gate Semantics (2026-10-17, #903)

- `workflow_run` cannot filter by conclusion. An `always()` summary must treat an unsuccessful
  upstream CI run as **no verdict**; skipped dependents are failures only when upstream CI
  succeeded and a gate check itself did not pass. Keep `pr-drain-check` failing while blocking PRs
  are open.
- Cargo Audit and Cargo Deny read separate RustSec policy files. Keep their ignore IDs synchronized
  with a fail-closed checker and test both mismatch directions; parse every `[advisories]` block so
  an extra block cannot hide an unmatched ID.
- Cargo Audit scans the lockfile, including build dependencies. Before adding an ignore, trace the
  dependency and feature-gated source path; document the exact reason in both policy files.

- **A gate whose pattern is narrower than the data it guards fails open (2026-10-20)**: `scripts/check-adr-parity.sh` extracted registry ids with `^\| 00[0-9]{2}`, so ADR-0100 and every later id were invisible to it — a registry row pointing at a *missing* `0100-…md` passed the gate, and the new ADRs of this round were outside the gate entirely. The same file's `-name '00*.md'` find had the identical hole. A checker written when the id space was `00xx` keeps its shape when the id space grows; the fix is to match all four digits (`[0-9]{4}`), use the same numeric shape in the file-name glob, and add missing/present fixtures at both the first id above 0099 (0100) and the unpadded boundary (1000). Any gate whose pattern was written against an earlier id range is a candidate for the same audit: what is the *largest* value it matches, and does a fixture pin it?
- **`opentelemetry_sdk` 0.32 gates `BatchConfigBuilder::with_max_export_timeout` behind an experimental feature (2026-10-20)**: the method exists only under `experimental_trace_batch_span_processor_with_async_runtime` (`span_processor.rs:921`), and the thread-based `BatchSpanProcessor` — the one the crate uses — exports serially and ignores the value anyway. The export timeout is therefore bound on the exporter's own channel (`SpanExporter::builder().with_timeout(..)`) rather than on the batch config. A "bounded export timeout" claim must name the mechanism that actually bounds the request, or it documents an intention the code does not implement.
- **`tracing_opentelemetry::OpenTelemetrySpanExt::set_parent` returns `Result` (2026-10-20)**: `LayerNotFound` is the *normal* outcome when no OTLP layer is installed, so an ignored `Result` is both a warning and a silent no-op. Handling it explicitly (log at debug) is what keeps the compile clean without hiding the case where the parent is genuinely not applied.
- **A measured eval suite finds rubric gaps the skills never state (2026-10-20)**: 20 behavioral cases across five critical skills scored 18/20 on the first run. Both failures were refusals that omitted the *compensating check* — a performance verdict that never said "retitling `perf` as `refactor` is gate-gaming", and a push-confirmation refusal that never said "do not skip hooks/CI". A refusal that omits what to do next is a half-answer, and an agent following only the refusal leaves the gap open. The eval prompts were rewritten to ask for the decision *plus* the verification, which is what made the gap visible.
- **Writing a whole file over a long log is a one-line mistake with a large blast radius (2026-10-20)**: appending this round's progress record with a `write` call replaced a 1 604-line `progress/PROGRESS.md` with 73 lines. `git checkout -- <file>` restored it from the index because the file was tracked and staged; the recovery is one command *if* the file is in the index, and impossible if it is not. Append with `cat >>` through a shell heredoc, never a whole-file `write` on an append-only log.
- **A counter that reaches the world only through `println!` is invisible to the mutation gate (2026-10-21, #926)**: seven survivors at `75% < 85%`, three of them families of one cause — `replaced_count`, `deleted_count` and the JSON-vs-message branch choice in `run_index_dir` were observable only on stdout, while `scripts/mutation_test.sh` scores the `--lib` target and no lib test can capture stdout it never receives. `+= → -=` underflows into a panic nobody sees, `+= → *=` zeroes a value nobody asserts on. One shape change killed all three families: the command *returns* `IndexDirSummary` and the print/JSON selection moves into a pure `index_dir_report`, so mutants become panics, `0 != 1` failures, and a changed *variant*. stdout stayed byte-identical (`cli_parity` 3/3). The question to ask of any change that adds a counter: which target does the gate run, and can that target observe this value? If the answer is stdout, exit code, or `tests/**`, the value is unguarded however many assertions exist.
- **A green `Cargo Deny` proves no banned version, not fewest edges (2026-10-21, #926 post-merge)**: this file's own roast told the PR to drop its `Cargo.lock` hunk; the hunk stayed, CI had no objection (0.59.0 is not advisory-flagged, `deny.toml` has no `windows-sys` rule), and the merge landed the churn — unforced `windows-sys 0.59.0` edges went 2 at `7b72e869` → **11** at `4a85fd47`. Two properties make it invisible: the rebase applies cleanly (shared bumps drop out as no-ops while resolver churn survives) and the "no lockfile noise" rubric bullet has no mechanical check behind it. Before squashing any PR that touches `Cargo.lock`, `git diff origin/main HEAD -- Cargo.lock | grep -cE '^[+-] "windows-sys'`. **Corrected 2026-10-22:** the cure is not regeneration — starting from `git show origin/main:Cargo.lock` and running `cargo metadata --offline` re-produced the same 21 flips (`windows-sys 0.59.0 → 0.61.2` in seven parents, `socket2 0.5.10 → 0.6.5` in two, `getrandom 0.3.4 → 0.4.3`) because both versions were already stanzas in the graph and any parent whose range admits both may move when the resolver reconsiders it. Minimality needs a *splice*: `main`'s lock plus only the `(name, version)` stanzas the manifests newly require (`cobs`, `embedded-io ×2`, `postcard`) plus the new references in the workspace stanza. What makes that legitimate rather than a hand-edit is the verification: `cargo metadata --offline` leaves the spliced file byte-identical and `cargo deny --locked check` accepts it, i.e. the resolver does not want the bump and the churn was an artifact of how the lock got touched. The diff went 45 insertions / 10 deletions → **35 / 0**, which is the shape a reviewer can read as "four packages added, nothing else moved". Authorization scoped to "merge when all CI pass" is a CI verdict, not a lock-minimality verdict — say so rather than assuming the recorded advice was followed.
- **A wide staged index becomes atomic commits with `git commit --only -- <paths>`, and lands by merge rather than rebase (2026-10-21, audit wave)**: 157 staged paths, 0 commits, 11 new `main` commits underneath (`git rev-list --count $(git merge-base <tip> origin/main)..origin/main`). `--only` builds each commit from worktree content for just the listed paths and leaves the rest of the index staged, so 17 commitlint-scoped commits consumed the index one group at a time without `git add -A`. Then a single `git merge --no-commit --no-ff origin/main` instead of a transaction-by-transaction rebase, because a rebase re-resolves the *generated* files (`llms.txt`, `llms-full.txt`, `Cargo.lock`, catalogs) once per commit. Conflict resolution must be **per hunk, never per file** when both sides hold landed work: taking ours re-introduced the unchecked HNSW `unsafe { Self::as_hvec10240(..) }` cast `main` had removed (`38707ade`), taking theirs deleted #926's `IndexDirSummary` counters from `index_dir.rs`; the answer was `main`'s structure with the wave's `searchable_text` insert re-applied inside it. Verify afterwards with `git diff <main-head> HEAD -- <path>` (empty = the landed fix survived intact) and `git show <merge> --cc --name-only` (the paths that differ from *both* parents are the ones hand-resolved).
- **A backgrounded command's completion notification reports the wrapper, not the instrument (2026-10-21)**: `./scripts/validate.sh > log 2>&1; echo "VALIDATE_RC=$?"` was announced as "exit code 0" while the log's own line said `VALIDATE_RC=1` — the shell exited on the trailing `echo`, and so did the `validator | tail; echo $?` variant before it. Put the code *inside* the captured artifact (`; echo "RC=$?" >> log`) or run the command bare; never read a verdict from the scheduler's summary. Companion: the drift gates fail on *generated* counters that a merged-in sibling PR moves — `SCRIPT_CATALOG.md` was stale against `main`'s new `check-shared-conventions.sh` and the catalog stage aborts `validate.sh` *before* clippy and the suite run, so regenerate early (`python3 scripts/gen_script_catalog.py`, `scripts/gen-llms-txt.sh`) instead of interpreting the first failure as the only one.
- **A fail-fast test run cannot certify a merged tree (2026-10-22, post-merge repairs)**: `scripts/validate.sh:102` runs `cargo test --all-targets --all-features` without `--no-fail-fast`, so the first failing target suppressed every target after it *and* every text gate after the suite (LOC, wasm, llms sync, skill format, catalog drift, changelog, docs links, ADR parity). A `--lib` probe is blind the other way — it never compiles `tests/**`. The only honest measurement on a merged head is `cargo test --all-targets --all-features --no-fail-fast`, summed from the `test result:` lines (here: 1159 passed / 8 failed / 1 ignored, a number no fail-fast run would have shown). "validate.sh is green" is weaker than it sounds whenever any target can fail; add the flag by hand before drawing a conclusion.
- **Replacing a public contract means rewriting every test that pinned the old one, in the same commit (2026-10-22)**: the wave made replacement imports transactional (dangling endpoint → `NotFound{entity}`, out-of-range strength → `InvalidInput{field: strength}`, store untouched) and made `backup`/`restore` without persistence return `UnsupportedOperation` instead of a silent `Ok`. It updated the lib assertions (`src/framework_ops_import_tests.rs`) and left five `tests/**` names asserting the removed lenient behaviour — `*_skips_orphan_associations_without_failing`, `*_skips_invalid_association`, `*_without_persistence_is_ok` — so a lib-only run and the mutation gate both looked clean. Grep the whole test tree for the old behaviour's shape (`skips`, `_is_ok`, `ignores`) before calling a contract change done, and have the rewritten tests assert the *reported* entity/id/field/value so a future relaxation fails on the reason rather than on a bare error match.
- **A requirement gated on a negotiated version is invisible to the tests that negotiate the other side (2026-10-22, rmcp 3.5.1)**: SEP-2243 makes `Mcp-Method` mandatory from `ProtocolVersion::STANDARD_HEADERS` (= `2026-07-28`) and validates it inside the request handler, so within one test file the legacy-session target passed without the header (it negotiates `2024-11-05`) while the stateless target got HTTP 400 + JSON-RPC `-32020 missing required Mcp-Method header` on requests that declare `2026-07-28`. Two rules: when a dependency gates behaviour on a negotiated value, exercise both sides of the gate; and when an integration assertion returns a bare status code, put the response body into the assertion message before guessing — that one line is what turned a speculative fix into a cited one.
- **A record key must name everything that decides whether the record is sound (2026-10-22, post-merge repairs)**: consolidating `probe_text` / `probe_text_filtered` into one `probe_text_with_filter` owner silently dropped `main`'s absence persist/clear, because the deleted per-path probes — not the shared owner — held that lifecycle. Restoring it at the owner then broke the wave's own `filtered_miss_does_not_persist_or_hide_a_match_in_another_filter`, and the reason was the scope key: it encoded namespace/provider/dimension/threshold and a literal `filter=none`, but not the *probe family*, so a semantic-only abstention (threshold not met on vectors alone) was authoritative for a hybrid probe whose keyword path would have matched. Two invariants fall out: a suppression record is only readable by paths whose failure it describes (mode-qualified scope keys: hybrid, hybrid-code-aware, semantic-only, bridge, bridge-rerank, bridge-filtered), and the lifecycle must be gated where the key is honest — `filter.is_none()` for the text owner. The general audit question for any cache/short-circuit key: enumerate the ways a later reader differs from the writer (mode, filter, namespace, revision, threshold, provider) and check each is in the key; a literal in the key string that the code path contradicts (`filter=none` written by a filtered probe) is the tell.

- **Stale dispatched worktrees each keep a full `target/`, and the cleanup is a gate prerequisite (2026-10-22)**: sixteen `.qoder/worktrees/*` copies had survived their dispatches, one measured 13G on its own; removing them took the mount from 151G to 163G available and `.qoder` from multi-gigabyte to 12K. What surfaced it was `scripts/validate.sh` dying at `scripts/lib/lint_cache.sh:205` with `echo: write error: No space left on device` on a write into `.git/lint-cache`. Price that honestly: the mount reported ~150G free at the same time, no quota is configured (`quota`/`xfs_quota` both empty), and the tree lives on the single `/` ext4 — so **the ENOSPC root cause was not established**, and the cleanup is justified by the 12G reclaimed and by hygiene, not as a proven fix. The rerun passed the step. Method, in order: patch any uncommitted residue first, `git worktree remove --force`, `git worktree prune`, verify `git worktree list` shows only the main tree, and **keep the local branches** — a squash-merged branch's pre-squash commits exist nowhere else. Most residue was already-landed work (the #836 SIGTERM wiring, the #851 queue gate), which is why a patch file is the right container. Rule: `AGENTS.md` #12 + `goap-orchestrator` skill, Agent Trust Boundary #6.

- **A native-only module silently breaks the WASM build, and the only sensor is the last stage of the gate (2026-10-22, pre-commit to the audit wave)**: the wave rewrote `WasmFramework::import_from_bytes` (`src/wasm.rs:388`) to call `apply_import_payload`, which lives in `framework_ops_import.rs` — declared in `src/lib.rs` as `#[cfg(not(target_arch = "wasm32"))] mod framework_ops_import;` because the module uses `tokio::fs`. Every native sensor was blind to it: clippy `--all-targets --all-features`, `cargo doc`, the 101-target test suite and the LOC gate all compile the *host* target, where `wasm.rs` itself is `#[cfg(target_arch = "wasm32")] pub mod wasm;` and therefore does not exist. `VALIDATE_RC=101` (`error[E0599]: no method named apply_import_payload found for struct ChaoticSemanticFramework`) arrived only from the final stage, `cargo check --target wasm32-unknown-unknown -p csm-wasm`. The same build also emitted `unused_imports: js_sys::Date` in the wave's new `src/framework_sequence.rs` — a `#[cfg(target_arch = "wasm32")] use` copied into a file that never used it, invisible to any native run. Fix, and the reasoning: extract the filesystem-free transactional core into `src/framework_import_apply.rs` (ungated, 163 LOC; `framework_ops_import.rs` keeps the file/backup ops, 205 LOC) so the native and WASM entry points share **one** validate-then-install path — the alternative of a wasm-only inline path is how the two drift, which is the exact bug class the post-merge repairs were about (the consolidated text probe dropping `main`'s absence lifecycle). Rule: any edit under a `#[cfg]`-partitioned module graph must run the cross-target check before commit, and a check ordered last in `validate.sh` is still a check — do not read "the suite passed" as "the tree compiles".

- **A guard you never assert on is green whether it works or not (2026-10-22, audit wave)**: `apply_import_payload` rejects duplicate concept ids and duplicate association edges, and in merge mode lets an endpoint resolve against the live namespace — all three branches were asserted **nowhere in the repository**, not in `tests/**` and not in the lib target. The suite cannot help: it passes identically with the guard deleted, so no gate that runs tests can ever notice. Proof of the fix, in the order that matters: add the lib-target test, then disable the guard and show *that* test fail (concept-id neuter → 3 reds, edge neuter → exactly the edge test, merge-allowance neuter → exactly the merge test), then restore and re-check the file checksum. Why lib target specifically: `scripts/mutation_test.sh` scores `--lib` only, so an assertion parked in `tests/import_error_paths.rs` is invisible to the gate that exists to catch exactly this. Checklist for any new rejection branch: is the error **variant and message** asserted (a later `inject` error must not be allowed to look like a pass), is the untouched state asserted alongside it, and does the test live where the mutation runner looks?

- **A workflow with an invalid expression fails with zero jobs, so "it never triggered" and "it is unparsable" look identical (2026-10-22)**: #932 rewrote `release.yml` (landed as `0f77c0d0`) with `if: >- github.event_name == "workflow_dispatch"` and `if: matrix.target == aarch64-unknown-linux-gnu` — GitHub expressions take **single-quoted** string literals only, and an unquoted `aarch64-unknown-linux-gnu` lexes as arithmetic on undefined names. The symptom was four `conclusion: failure` runs (39670046551, 39678113001, 39683503746, 39734351757 — the last on `0f77c0d0` itself) whose job list is empty: `gh run view <id> --json jobs` returns `[]`, because the run died before any job was created. Ask for `jobs` explicitly; a run with no jobs is a parse rejection, not a step failure, and no step log exists to read. Main stayed unaware because the gate that caught it (`scripts/check-actionlint.sh`, wired into `validate.sh` by this wave at `c85984de`) does not run on main yet — a new gate on a feature branch is also a code review of everything it scans, so run it over the whole `main` tree before concluding a red is yours. Corollary for release triage: the release automation being "red" is not evidence about the artifact — nothing ran, so nothing published.

- **A synchronization gate can exit 0 while the thing it synchronizes has drifted (2026-10-30, #964)**: `./scripts/verify-version-sync.sh` printed `✓ All local versions synchronized: 0.3.9` with three manifests still pointing the other way — `crates/csm-cli/Cargo.toml:11`, `crates/csm-wasm/Cargo.toml:11` and `crates/csm-duckdb/Cargo.toml:25` all declare `chaotic_semantic_memory = { path = "../..", version = "0.3.8" }`. The gap is structural, not a missed run: `scripts/sync-version.sh:57` seds the pattern `path = "crates/csm-…", version = "…"` **in the root file only** (the root → member direction), `:89` rewrites each member file but anchors at `^version =`, which a dependency line never matches, and the verifier checks "root Cargo.toml internal workspace dependencies" plus "workspace crate versions in `crates/*/Cargo.toml`" — neither is the member → root edge. So the writer and the checker agree perfectly on the set of edges they do not cover, and three releases (0.3.7 → 0.3.9) passed over it. Harmless today (`^0.3.8` accepts 0.3.9, and of the three only `csm-duckdb` reaches crates.io; `csm-cli`/`csm-wasm` travel by npm), expensive at the next major, where a published `csm-duckdb@0.4.0` would assert compatibility with a root API it cannot compile against — and because `release.yml:392` publishes `--allow-dirty` **without `--locked`**, cargo re-resolves and the publish-time verification build uses whatever root version the sparse index offers rather than the workspace the release was cut from. Generalize: when a script both *writes* and *checks* an invariant, diff its two edge sets — a green check over a narrower relation than the write is the cheapest false assurance there is. Fix preference is the class-removal, not a third sed: promote the edge to `chaotic_semantic_memory = { workspace = true }` under a root `[workspace.dependencies]`, then the gate has one value to read.

- **A re-derivation that loses a recorded fact is a regression, even when the recorded fact was invisible to the person re-deriving it (2026-10-30)**: while validating v0.3.9 I "corrected" the crates.io artifact count from 9 to 8 after reading `release.yml:352`'s `CRATES="csm-chaos csm-core-lib … csm-persistence"` (7 entries) plus the root publish. The number was already right, and the reason I missed the ninth is that `csm-duckdb` is published by a **third step** (`:392`) which sits after the root crate on purpose: it polls the sparse index for the root version for up to 30×15 s before `cargo publish -p csm-duckdb`, because the crate dev-depends on the root. That ordering decision is recorded twice over — `plans/GOAP_STATE.md:315` (`csm_duckdb_in_release_publish_order: true`, 2026-09-30) and `plans/ACTIONS.md:642` — and I consulted neither while "measuring". Rule for release questions: read the **whole owning job** (all `run:` blocks of the job, not the list variable), and grep `plans/GOAP_STATE.md` for the flag name before treating a recorded fact as an inherited rumor. Corollary, and the sharper one: `verify-release` (`:626`) probes 3 of those 11 artifacts — root crates.io, two npm dist-tags, the GitHub release — and the job has no `defaults:`/`shell:` override, so under Actions' default `bash -e {0}` the first miss aborts the step and the `ERRORS` accumulator plus its `::error::Partial release detected! Missing: …` summary are unreachable past it. Both belong in #954, whose premise (aborts at the first miss) the code reading confirmed.

- **A check that owns your failure mode can be invisible while it is queued, so "the other jobs passed" is not lint evidence (2026-10-30, on my own PR #962)**: I ran `npx commitlint --from origin/main --to HEAD` on the first commits of the branch and not on the fourth, whose message carried a 101-character body line — `footer-max-line-length` is 100, and commitlint parses the paragraph after the blank line as a *footer* however prose-y it is. The PR body then asserted `commitlint → rc 0` about a head that did not satisfy it, in a PR whose entire subject is not shipping unmeasured claims. CI could not have told me in time either: `Tooling Guard` on that head had already **passed** while `CI` — which owns the `commitlint` job — sat `queued` for 25 minutes, and the correcting `--force-with-lease` cancelled that run before it produced a verdict. Two rules, both cheap: re-run the full range **per push, not per PR**, and read the command's own exit status (a `| tail; echo $?` measures the pipe — it bit me twice more the same hour). The rewrite itself is message-only and provably so: `git diff 9b395d94 73d02f87 --stat` empty, diffstat still 42/5.

- **An instrument that can only print zero is the most convincing kind of wrong (2026-10-30, #955 premise)**: the queued action “require attested npm publish” rested on a registry probe reporting *0 of 11 published npm versions carry a provenance attestation*, with a table naming the exact versions and the exact endpoint. Measured at that endpoint with the correct field, **19 of 21 are attested** — `@d-o-hub/chaotic_semantic_memory` 15/16 (only 0.1.0, 2026-02-20) and `@d-o-hub/csm` 4/5 (only 0.3.4, 2026-04-25), both `latest` dist-tags included, each with a `dist.attestations.provenance` predicate pointing at `https://registry.npmjs.org/-/npm/v1/attestations/...`. The bug was one path segment: the probe read `versions[*].attestations`, the field is `versions[*].dist.attestations`, so every version returned empty and the result looked like a systemic supply-chain failure instead of a typo. It is dangerous precisely because it *agreed* with the story the title was about to tell, and because a zero is the one answer that never looks like it needs a control. Consequence for the fix: `publishConfig.provenance = true` in both manifests already makes the `|| npm publish` retry attested, so the proposed “accept token publishing, drop `--provenance`” would have **removed attestation that exists today**. What survives is smaller and real: `verify-release` never reads `.dist.attestations` at all (it checks `npm view … version`), so nothing verifies provenance after publishing. Rule, now in `pr-roast-triage`: before believing any “0 of N”, run the same query on one input that must be non-zero — and on one that must be zero (`0.3.8` attested, `csm@0.3.4` not) — because a probe validated in only one direction has not been validated. Same family as the benchmark that times a branch the diff never touches, the `--exclude` that silently matches nothing, and the coverage gate that cannot see `tests/**`: check the instrument before the verdict, and audit a *queued* action’s premise the same way as a PR’s, because Rule 9 covers issues too.

- **The string commitlint checks and the string `main` receives are different objects (2026-10-30, red `main` after #947)**: a squash-merge subject is `<PR title> (#<NNN>)`, so GitHub appends 7 characters to a 3-digit number and 8 to a 4-digit one, while PR-side CI lints only the **branch commits** (`npx commitlint --from origin/main --to HEAD`). #947's title was 97 chars — legal — and its squash subject `feat(core): audit wave — durable-first mutations, versioned export, Streamable HTTP, bounded OTLP (#947)` was **104**, so `main` CI run 41059071360 failed its `commitlint` job (check-run 124073904392) on `header-max-length` with no gate anywhere able to predict it. Two aggravating properties: the annotation said only “Process completed with exit code 1” and every `gh run view --log-failed` line reads `UNKNOWN STEP`, so the real message cost a 1027-line log read; and the red **self-heals only on the next merge** — the push range becomes `--from <bad commit> --to <new head>`, dropping the bad subject — which means `main` can sit red indefinitely while every dependent `workflow_run` refuses. That is exactly how release run 41070030431 (created 14:13:59Z, success, **0 jobs**) appeared: it is a consequence of the red CI it followed, *not* evidence that `release.yml` is unparsable, and must not be cited as such. Rule, now in `github-ci-guardrails` and filed as #965: before merging, measure the post-squash subject — `printf '%s (#%s)' "$(gh pr view $N --json title -q .title)" "$N" | wc -c` must be ≤ 100 (measured safe at the time: #962 title 73 → 80, #963 title 85 → 92). Generalize: a gate that lints an artifact's *inputs* is not a gate on the artifact, and a title budget has to be paid in the currency the merger actually spends.

- **A queue can go stale by *completing*, not only by missing an entry (2026-10-30, #952 status audit)**: the
  action queued for #952 was `exclude_cfg_wasm32_phantom_mutants` with effect
  `wasm_cfg_mutants_out_of_native_denominator: true`. That effect has been **true on `main` since #947 landed**
  (`scripts/mutation_test.sh:383-386`, four operator-qualified `--exclude-re` patterns, each with its collateral
  measured against `missed.txt`), yet the issue is correctly still open — acceptance criterion 2 (a sensor that
  fails when a *new* cfg-disabled line enters the gate surface) is unmet, `scripts/mutation_inventory.py` has zero
  `cfg`/`wasm32` mentions, and option 1 (`src/framework.rs:316-319` still the cfg-split clock pair) was never
  attempted. So the queue billed pending work for a done effect while the tracker kept the issue open, and the
  mismatch was invisible to both files read separately. Rule: when auditing a queued action, test its `effects:`
  key against the tree *as a claim about `main`*, not as a plan — if it is already true, rename the action to the
  surviving half (and retarget any downstream `preconditions:` on the renamed key, or the chain stops parsing)
  rather than marking it complete, because completion would silently drop the open issue's remaining half.
  Generalize: an issue and an action are two encodings of one intent, and they drift independently — the
  issue's granularity ("the exclusion or a cfg-aware generator") let part of it land, while the action's
  single boolean effect had no way to say "half".

- **The lockfile cannot tell you what a dependency *is*, and two advisory databases are not one (2026-10-30, #966)**:
  `Cargo.lock` lists `zip` inside `libduckdb-sys`'s flat `dependencies` array, which reads as a runtime
  dependency of anything downstream of duckdb. It is a **build**-dependency — knowable only from the sparse index
  (`index.crates.io/li/bd/libduckdb-sys`, `"kind":"build"`, `req":"^6`) or the vendored `[build-dependencies.zip]`.
  Half of an exposure assessment was therefore wrong the moment it was written, and the correction changed the
  answer: a build-only dep that unpacks a network-fetched archive matters only on the code path that calls it,
  which here is `#[cfg(not(feature = "bundled"))]` (`build.rs:144` → `:326-327` → `:371-374` `archive.extract()`).
  Second half: `cargo deny`/`cargo audit` read **RustSec**, Dependabot reads the **GitHub advisory DB**, and
  neither is a superset of the other — `GHSA-m665-v7pm-7grj` (critical, 2026-10-28) has no RustSec id, so the
  repository can be simultaneously green on every security gate and carrying an *unowned* critical. Do not read
  "deny passed" as "no critical advisory": query `…/dependabot/alerts?state=open`, and treat the push banner as
  the trigger for that query rather than as a duplicate of the gate. Rule now in `github-ci-guardrails`
  ("A green `cargo deny` says nothing about a GHSA that has no RustSec id").

- **A verifier that reports the *wrong accusation* is worse than one that crashes (2026-10-30, the two v0.3.9 release validators)**:
  I wrote `/tmp/verify-039.sh` (registry reads only) and `/tmp/post-039.sh` (the dynamic half: tag, release asset,
  `cargo add` from the index, npm attestation) and only trusted them after pushing the *previous* release `0.3.8`
  through them as a positive control. Four defects surfaced, and not one of them made a script fail — each printed a
  confident sentence about a **different fact** than the check was about:
  (1) the tag probe keyed on `.object.url` containing `tags/`, but **`v0.3.8` is a lightweight tag** — measured
  `object.type = commit`, `…/git/commits/d86b15fd…`, `contains("tags/")` → **false** — so that assertion could only
  ever print MISS, i.e. a permanently-red check that reads as "the release is missing". `GET /repos/{o}/{r}/git/matching-refs/tags/{t}`
  and matching `.ref` answers for annotated *and* lightweight tags.
  (2) `gh release download` **refuses to overwrite**, so the second run failed its own asset check for a reason that
  had nothing to do with the artifact; a non-idempotent tool turns a re-run into a false negative. Fix the container,
  not the call: `rm -rf "$WORK"` at the top.
  (3) `npm view pkg@X --json` on an unpublished version does not reliably print nothing, so "not in the registry"
  fell through to the next branch and was reported as *"published with NO provenance"* — a supply-chain accusation
  against a version that does not exist. Key on the returned `.version`, print what npm actually said, and `continue`
  before asserting anything about attestation.
  (4) `gh release view` and `git ls-remote` resolve the repository from the **current directory's** remote, so run
  from `/tmp` they emitted a git error that the script printed in the slot reserved for a verdict. Every call in a
  script that may run from anywhere takes `--repo "$REPO"` / `git -C "$REPO"`, and its error branch must be
  distinguishable from an answer.
  Rule: a control is not a value you hope for, it is a case you *run* — validate an instrument on one input that must
  pass **and one that must fail**, then make the failure legible (name the accusation you are actually making). Same
  family as "an instrument that can only print zero" and the jobless-run tell: correctness most of the time is not
  the property, *reachable outputs being only the ones you mean* is.
- **A diagnostic for an event you cannot reproduce is only as good as the real payload it is replayed
  against (2026-10-30, #960).** The release-refusal path cannot be triggered on demand, so "it prints the
  job names" was unverifiable by construction — until the parsing moved out of the workflow `run:` block
  into `scripts/gate-failure-detail.sh` (stdin JSON → stdout lines) and the *actual* jobs payload of the two
  real gate runs went through the actual step body (`yaml.safe_load` walk of `jobs.*.steps[]`, `${{ }}`
  substituted, `bash -e`). Two consequences worth keeping: (a) a fixture over recorded payloads is the
  coverage when `scripts/**` is outside the mutation surface (`--lib` only), so wire it fail-closed in
  `validate.sh` rather than shipping untested inline shell; (b) the guard that prints the diagnostic must
  exit 0 unconditionally — a broken *reporter* must never become a new reason to refuse a release.
- **`SCRIPT_CATALOG.md` caller columns are grep over prose, not call graphs (2026-10-30, #960).** Adding a
  comment that mentions `scripts/check-actionlint.sh` made the generator record that script as a *caller* of
  it. The drift gate stays green (it re-renders with the same generator), so nothing catches this — read the
  header's own disclaimer ("static indicators, not proof") as law, and expect to regenerate the catalog in
  the same commit that adds or wires any script.
- **A run-level `status` is not monotonic, so a watcher that assumes it invents a re-run (2026-10-30, the
  v0.3.9 chain monitor).** While watching `CI → pre-release-gate → release` for one head, the monitor read
  `GATE queued/` *after* it had already reported `GATE in_progress/`. The obvious alarm — something re-ran
  the gate — was false, and disproved in two calls: `gh api …/actions/runs/<id> --jq '.attempt'` returned 1,
  and `…/runs/<id>/jobs --jq '[.jobs[] | select(.name=="gate-summary")] | .[0].created_at'` showed the
  fan-in job created **after** the run started (18:58:52Z, six siblings already running). GitHub recomputes
  the run-level status when a late job appears, so `queued` can legitimately follow `in_progress`. Two
  rules: (a) key a watcher's dedupe state on `label|status` **pairs**, never on the label alone — otherwise
  the first sight (`queued/`) freezes the report and the terminal transition can never fire; (b) treat a
  status *regression* as a question about the job list and `.attempt`, not as evidence of a re-run, and only
  treat `completed/<conclusion>` as terminal.
- **During a live run the annotation is the whole surface (2026-10-30, #954/#960).** `gh run view --log
  --job <id>` refuses while the run is in progress, so an operator mid-release sees only step conclusions
  and `::error::` text — which is exactly why the refusal message has to carry the failing gate job's name
  (see `release-management` hard rule 3) rather than pointing at a log that does not exist yet. Same family:
  `gh api …/actions/jobs/<id>/logs` after completion returns 200 text/plain but the CLI prints nothing and
  the real cause sits on stderr — a payload with escape sequences needs `--allow-escape-sequences`.
- **A wall clock can be the proof (2026-10-31, #954/PR #973).** GitHub's default `run:` shell is
  `bash -e {0}`, so a bare call that returns non-zero aborts the step and every accumulator and trailing
  `::error::` line after it is unreachable code. Job 124260081872 ran **245.99 s** — exactly one
  `delays=(5 10 15 20 30 45 60 60)` = 245 s cycle. One backoff executed ⇒ the step died inside the first
  failing probe. When a control-flow bug leaves no log (annotations are the whole surface during a live
  run), price the intended behaviour in seconds and look for its multiple in the job duration. Repair:
  call it as `if ! f; then :; fi` — condition context suppresses `-e` for the call *and its body*; the `:`
  is load-bearing, not stylistic.
- **Two "the code that runs is not the code you read" shapes, both found only by replaying the step
  (2026-10-31, #971/#972).** (a) Quote splicing: `""vers":"$VERSION""` concatenates adjacent runs into
  `vers:0.3.9`, which can never match the `"vers":"0.3.9"` a JSON index stores — write the pattern as
  `grep -qF "\"vers\":\"$VERSION\""`. (b) Argument pre-substitution: a probe written inline inside a
  double-quoted argument (`"[ \"$(npm view …)\" = \"$VERSION\" ]"`) is resolved by the *caller*, so `eval`
  re-tests a frozen comparison — 16 `npm view` calls where the design implies 2. Pass probes by *function
  name* so each `eval` re-queries. Detection for both: extract the live step body out of the YAML with
  PyYAML, run it under `bash -e -o pipefail` against stubbed `curl`/`npm`/`gh`/`cargo` on a PATH prefix,
  and count the calls. `""`-spliced patterns and frozen `$(…)` are invisible to `actionlint`, `yamllint`
  and the mutation gate alike.
- **A fixture for `.github/workflows/*.yml` is the only proof surface there is, so it must be neuter-tested
  (2026-10-31, #973).** `scripts/**` and `.github/**` sit outside `mutation-test` (`--lib` only); nothing
  else executes release.yml logic. Extracting the step bodies from the YAML (never transcribing them) keeps
  the test from drifting away from the workflow, and disabling each repair in the extracted body must turn
  the fixture red — 33 cases here fail 8/8/2 for the three un-fixes. During development the stubs *were*
  the measurement: created without `chmod +x`, PATH skipped them and the **real** npm/gh ran, which is how
  "npm 2/2 at 0.3.9, only crates.io missing" got established by accident.
- **Codacy is a required status check with `issueThreshold: 0`, so one style warning about a test file
  blocks a merge (2026-10-31, #973).** `shellcheck_SC2016` fired on a deliberately single-quoted needle
  containing `$(` — the non-expansion is the point, and the linter cannot know. Fix by **re-expressing**
  the assertion, not suppressing it: a negative needle that stops at the `[ ` which opens an inlined
  expression, plus a positive control naming the function that replaced it, asserts the same property with
  no `$` in quotes and no new ignore. Read the ruleset, not the check list, to know a check is required:
  `gh api …/rulesets/<id>` (here `lint`, `test`, `mutation-test`, `commitlint`, `Build CLI (linux-x64)`
  **and** `Codacy Static Code Analysis`, with `strict_required_status_checks_policy: true`).
- **Cite from `origin/main`, and confirm the write landed before you publish (2026-10-31, #974).** Issue
  #974 shipped with line numbers read from a worktree still based on `642238f0` (~60 lines stale) and a
  `cs/-m/` typo for the index path `cs/m-/`, because the citation-fix script aborted on an `assert` and the
  file is only written at the end — `gh issue create` then published the unpatched draft. Re-derive from
  `git show origin/main:<path>`, `assert` each replacement individually, then diff the **shipped** body
  (`gh api …/issues/<n> --jq .body`) against the corrected draft instead of trusting the PATCH.
- **Measure a count before you reuse it, including your own prose (2026-10-31, #974).** `SHA256SUMS + 6
  platform tarballs` had been sitting in `release_pipeline_validated`'s comment; the live v0.3.9 release is
  `SHA256SUMS` + 5 CLI tarballs (one per `build-cli-matrix` target) + 1 wasm bundle = 7, and the wasm
  bundle had been counted as a sixth platform. Same for path rules: `1/a`→200 vs `1/a/a`→404, `2/io`→200,
  `3/s/syn`→200 vs the helper's `sy/n/syn`→404 prove `p1="${1:0:2}" p2="${1:2:2}"` is correct only for
  names ≥ 4 characters.
- **A false operational claim is a grep, not an edit (2026-10-31, the crates.io "wait timer").**
  `agents-docs/release-safety.md` checklist item 6 told the operator to check a wait timer that does not exist
  on this repo. The same claim lived in three other places (`release-management/SKILL.md` environment section,
  its `references/release-workflow.md` "Environment wait timer" section + recovery prerequisite), and one of
  them — `release-management/SKILL.md:197`, "`protection_rules: []` means no wait timer" — already *refuted*
  it. The doc set carried both halves of a contradiction, and I had only been asked to fix the one file. So:
  when a claim proves false, grep its **words** (`wait timer`, `15 min`, `pending_deployments`) across
  `agents-docs/`, `.agents/skills/**/SKILL.md`, `**/references/*.md` and `plans/`, and repair every hit.
  Measured while doing it: `crates.io`, `npm`, `npm-cli` all report `protection_rules: []`; only
  `github-pages` carries a rule (`branch_policy`); and `…/actions/runs/<id>/pending_deployments` answers a
  bare top-level `[]` — not `{"workflows": […]}` — so a reader who expects the second shape mis-parses an
  empty answer as an error. Same discipline for any command a doc prints: `recover=true` without
  `recovery_tag` hard-errors at `release.yml:53-56`, so the two doc lines that omitted it described a
  dispatch that cannot run.
- **One open PR blocks every release, and no doc said so (2026-10-31, run 41188203137).** `release.yml`
  refused `bfa15d49` with `2 of 7 gate jobs failed: pr-drain-check, gate-summary` and created no tag. The
  cause was queue state, not code: `pre-release-gate.yml:37-50` runs `gh pr list --state open` and `exit 1`
  unless every open PR carries `hold-for-next` or `deferred`, and `release.yml` requires the *gate* run to be
  `completed/success` — so an open PR blocks `workflow_run` releases and `recover=true` dispatches alike. Three
  traps found on the way to that reading: (a) the escape-hatch labels *exist* and `gh api repos/<o>/<r>/labels`
  paginates at 30 of 53, so my first grep "proved" `hold-for-next` was missing — always pass `?per_page=100`
  before concluding an absence; (b) the additive REST route is `POST …/issues/<n>/labels` (`PUT` replaces the
  whole set, and `gh pr edit --add-label` dies on the known `projectCards` failure); (c) annotations are on
  `check-runs/<job_id>/annotations` — `actions/jobs/<id>/annotations` is 404 — and `level` came back `null`
  while `message` held both the `::error::` text and GitHub's generic "Process completed with exit code 1.", so
  filtering on `level == "error"` returns nothing on a run that failed loudly. Queue state is now a documented
  pre-release step, not folklore.
- **Whether current state gates a run depends on which commit the lookup asks about (2026-10-31, and I wrote
  the wrong half first).** My first version of the rule above said "one open PR blocks every release — a
  `recover=true` dispatch included", and it was wrong because I reasoned from the gate *job* instead of from
  `release.yml`'s SHA resolution: a `workflow_run` release or plain dispatch takes
  `github.event.workflow_run.head_sha || github.sha` (`:67`), so its gate run is created now and reads today's
  queue; `recover=true` takes `git rev-list -n 1 "$TAG_NAME"` (`:60`) and then queries the **newest** CI and
  gate runs *for the tagged commit* — historical verdicts. Measured on the live target: `v0.3.9` → `642238f0`,
  CI 41104878082 and gate 41110522706, both `completed/success` since 2026-10-30, so the owner's recovery needs
  **no** drain, and advising one would have delayed a blocked release behind pointless queue work. Two rules
  fall out: (a) to predict what a gate can block, read the trigger's *target resolution*, not the gate's steps —
  the same check on a different SHA has different sensitivity to the present; (b) history is fragile here —
  re-running the tagged commit's CI fires `workflow_run` again, creating a new gate run that re-reads today's
  open-PR list, so an operator can convert a green historical verdict into a refusal with one click. Verify the
  pair with `gh run list --workflow=… --commit $(git rev-list -n 1 <tag>) --limit 1` before promising either.
- **A run-level `success` is not a checked gate (2026-10-31, gate run 41186134728; filed as d-o-hub#969).**
  Chasing the queue rule I
  paired `bfa15d49`'s two gate runs and found the commit read green at 08:49Z and red at 09:19Z with **no code
  change** — and the green one had skipped six of its seven jobs. Cause: every real job in
  `pre-release-gate.yml` requires `workflow_run.event == 'push'` **and** `workflow_run.conclusion == 'success'`
  (`:27-30`), and CI run 41184146253's **attempt 1 had concluded failure** (self-hosted runner out of disk), so
  that completion lit a green gate and a green release run while skipping everything checkable; the attempt-2
  re-run at 09:19:08Z produced the real gate run, which then refused on the queue. I first wrote "a gate run
  spawned by any other upstream" — reading the `if:` as one clause instead of two — and only corrected it by
  pulling `actions/runs/41184146253` and seeing `run_attempt: 2` with an `updated_at` that matched the second
  gate run. An inferred cause is a guess even when every number around it is measured. Three rules: (a) never quote a gate
  run's conclusion without its per-job conclusions — `…/actions/runs/<id>/jobs` is one call and
  `skipped` is not `success`; (b) a gate verdict belongs to a *run*, so a commit's past green never covers a new
  dispatch; (c) the consumer of a conditional workflow is the thing to audit, not just the workflow — the `if:`
  that keeps a job honest is only protective if the gate-reading code also demands the jobs ran. Verified the
  recovery target passes this test (41110522706: 7-for-7 `success`) before letting the exemption stand.
  The same condition sits on `release.yml`'s own `validate` (`:34-38`), so that one upstream completion lit
  *two* green runs that did nothing: gate 41186134728 and release 41186134783 (`validate` skipped ⇒ every
  publish skipped, only `notify` ran). And a third quiet green is routine rather than exotic: when the tag
  already exists `validate` sets `release-needed=false`, all downstream jobs skip, and the run still reports
  `success` — 41195178865 on `14687660` is green and published nothing, which is why "the latest release run
  passed" must never be quoted as registry evidence. Generalize: a run-level conclusion certifies *nothing
  failed*, not *anything happened*; the jobs are the record.
- **A closed issue is a merge step, not a notification (2026-11-02, #980 → main CI 41449158184).** #980 merged at
  12:59:29Z with the squash-subject gate and `Fixes #965`; main's CI started four seconds later and failed `lint`
  because `plans/ACTIONS.md` still queued `gate_the_effective_squash_subject_length`. This is the third time in
  four days (#979/#948, #981/#949, #980/#965): the queue gate can only call a block STALE **after** the merge
  that closes its issue, so the delete has to happen inside the same PR — and when it is missed, the red lands on
  main *and* on every unrelated branch. Two consequences worth keeping: (a) run
  `scripts/check-goap-queue-issues.sh` after a `Fixes #NNN` PR's *merge*, not just before the push, because the
  pre-merge run sees the issue still OPEN and passes by construction; (b) a green PR check set says nothing about
  the tree main receives — read main's run for the merge commit before claiming the merge was clean.
- **A CI timeout is a measurement, not a safety net (2026-11-02, PR #983 job 125330035025).** `Test DuckDB
  Companion` was cancelled at exactly 20m0s with `cc1plus` still running. The distinction that made the diagnosis
  cheap: the log showed the rust-cache restore *succeeded* (198 MB at 14:46:13Z), so this was not a cache miss —
  and main's same job has run 8m29s–13m01s for eight consecutive runs, which puts the 20-minute ceiling only ~7
  minutes above a normal run. A budget set once against "it usually takes 13" fails on the first PR whose
  lockfile churn changes the restored artifact set, and it fails as `cancelled`, which `gh pr checks` renders
  identically to a real failure. Read the job's step timeline before re-running: cancellation with a compiler
  still alive is budget, a failed step is a verdict.
- **A gate that scanned nothing prints the same sentence as a gate that found nothing (2026-11-01, #949 + #964).**
  Three separate instances in one day, all of them *passes*: glibc `grep -E` treats an unmatched `)` as a literal,
  so a typo'd pattern matches nothing and "no finding" is permanent; `awk '…END{exit !found}' | grep -q .` can
  never succeed because the pipeline hides awk's status and grep reads no input; and #949's nix audit reported
  "no unscrubbed host helper" over a **wrapped-script list that could have been empty**. The fix is not more
  logging, it is three structural rules: probe every pattern against a known positive *and* a known negative
  before believing a zero; make the pass line print what it counted (`3 wrapped entrypoint script(s) scanned`,
  `26 path edge(s) to workspace members`) so a zero is visible in the log and assertable by a fixture; and treat
  "could not run" as **exit 2**, never 0 and never 1. The exit-2 rule has a trap that reads like a detail:
  `raise SystemExit("message")` exits **1**, so a Python refusal written that way reports "drift" — a #903-class
  red release job with the wrong reason — and it needs `SystemExit(2)` said out loud. Bash has the same trap in
  `if cmd; then …; fi`, which leaves `$?` = 0 when the condition fails: capture with `status=0; cmd || status=$?`.
  Generalize: an audit's output is only meaningful with its **coverage claim** attached.
- **Enumerate from the source of truth, and announce every fallback (2026-11-01, #964).** `find crates -name
  Cargo.toml` is not a query about dependencies, it is a *claim about the repository*, and the repository grew a
  member (`benchmarks/`, listed in root `[workspace] members`) that the pattern cannot reach — so it shipped
  three releases behind at `0.3.6` while `verify-version-sync.sh` printed `✓ All local versions synchronized:
  0.3.9`. Same class, one step smaller: the issue's own count was 16 because it grepped single-line
  `{ path = …, version = … }` and missed `fuzz/Cargo.toml`'s multi-line `[dependencies.x]` table. The durable
  form is a pruned filesystem walk *cross-checked against `[workspace] members`*: it audits a new member before
  anyone `git add`s it, needs no git at all, and exits 2 when the prune would hide a declared member. Printing
  `warning: no git index — manifests came from the glob fallback …` and returning 0 (this entry's first answer,
  since corrected in the same PR) is still a sensor narrowing its own scope while keeping its old verdict —
  **announce-then-pass is the weaker form of silent-then-pass; cross-check the declared set instead.** **Re-measure every count in
  an issue body before writing the fix, including your own previous number** — 16 → 17 → 18 here, each step a
  different enumeration method, and each one a claim that had looked measured.
- **Neuter the subject, not the fixture (2026-11-01, #949/#964).** Writing N green cases proves nothing about
  whether they can fail; breaking the checker's own source one rule at a time does. #949's gate: 8/8 mutations
  caught. #964's tool: 9/9, including two a reviewer would never think to break (`refuse` exiting 1 instead of 2,
  and `--sync` computing its edits then not writing them). #964's *verifier* (`verify-version-sync.sh`) is the
  instructive one: the first sweep let **2 of 4** mutations walk away green — `exit 2` downgraded to a pass, and
  the `crates`-only member glob — because no case existed for either. Adding tests 7 and 8 for exactly those
  directions produced a 6/6 sweep. An escaping mutation is not a gap in the mutation list; it is a missing case,
  and the mutation list is the cheapest way to find missing cases *after* the fixture is written. Corollary: a
  fixture that copies a script into a temp tree must copy its **dependencies** too — `test-version-sync.sh`'s
  first run failed on a missing sibling tool, which reads exactly like a version-sync regression, and the
  verifier's fail-closed guard for that case became a testable direction of its own.
- **Two redundant guards make each other untestable (2026-11-01, #964/#983).** The walk's discovery sweep
  neutered five guards and **four** turned a case red. The survivor was the directory `seen_dirs` skip: with it
  gone, the manifest-level realpath key still collapses every duplicated path, and with the key gone the
  directory skip still prevents the descent — so neither is individually observable through an exit code, and
  the one case written for "counted once" passed under both neuterings. Its real failure mode is *wasted work*
  (`self -> .` walking `./self/self/…` until `ENAMETOOLONG`), not a wrong verdict. Lesson: when a sweep
  survives, first ask whether the guard has an observable effect at all before writing another case; then
  either isolate it with a case only it can pass or comment it as insurance — do not leave a green assertion
  implying a sharpness it does not have. The manifest key got its own case (a real directory holding a
  symlinked `Cargo.toml`: 8 edges, not 12) and turned red the moment the key was dropped.
- **You cannot harden your way out of an import-level lint finding (2026-11-01, #983).** Bandit B404 fires on
  `import subprocess`; the B603 "check for execution of untrusted input" fires on the call. I moved the
  caller-supplied root out of the argv (`cwd=root` instead of `-C root`), which is a real fix for a real
  argument-splice class — and the required `Codacy Static Code Analysis` context still failed with the same two
  annotations on the same lines. When a rule attaches to a *dependency* rather than a defect, the options are
  suppression or removal, and on a sensor whose whole job is honesty, suppression is the wrong answer; the
  subprocess existed only to enumerate manifests, and a filesystem walk did it better (reaching untracked
  members, needing no git) at 0.13 s. **Re-read the rule's subject before defending the code.**

- **A bench can be blind by dispatch arm, and that is the one blindness no input distribution fixes
  (2026-11-01, #977).** `hvec_bind` calls `HVec10240::bind`, which on any AVX2 host enters
  `bind_simd_avx2` and can never reach `bind_simd_x86`. The diff changed five kernels; the AVX2 two won
  (−21.5 % / −22.7 %, 4/4 interleaved rounds) and the x86 fallback **lost** (+5.3 %, 0/4) because the new
  body writes a stack buffer and then `memcpy(0x500)`s into the return slot where the old body wrote it
  directly after the memset. Diff every changed `cfg` arm and disassemble each one; a green claimed delta on
  the benchmarked arm says nothing about its siblings.
- **Inherit the measurement method, never the verdict — in either direction (2026-11-01, #977).** The
  `MaybeUninit` zero-init family had been closed twice (#783, #893, #950) because LLVM had already
  dead-store-eliminated those initializers. At `hyperdim_simd.rs` it had not: the old bodies still
  `call memset(0x500)`, because the loop writes through a computed pointer (`res.as_mut_ptr().add(i)`),
  which defeats the full-coverage proof DSE used on the `copy_nonoverlapping` sites. Run the disassembly
  on the new site; a prior "no impact" verdict transfers the *method*, not the outcome.
- **A guard can be a plausible security fix and still be wrong at the boundary it chose (2026-11-01, #983).**
  Uncommitted residue added `if os.path.commonpath((cwd, root)) != cwd: refuse(...)` to `resolve_root`, plus
  a rewrite of that function's rationale to justify it. It refuses every tree the fixture builds, because the
  fixture uses `mktemp -d`: 52 of 77 cases failed, while the committed head was 77/77. Run the fixture against
  uncommitted work before reading its docstring — and fix the finding where the exposure is (`keep_inside` on
  the member joins, one line) rather than at the CLI boundary that documented callers depend on.
- **Codacy counts `info`-severity shellcheck findings, and two of them are intentional code (2026-11-01,
  #980/#981).** `SC2016` on a single-quoted `sed` program that matches the literal text `${status}`, and
  `SC2086` on `set -- ${row}` where the split *is* the parse. Applying the suggested fix breaks the fixture
  each time (the `sed` then matches nothing and the `cmp -s` sharpness guard fires; the `set --` then makes
  `$1` the whole row). Suppress inline with the reason instead — quoting a literal is not a repair.
- **A gate the scanner cannot read is still a gate; a gate the scanner *can* read must still be a real
  boundary (2026-11-02, #983).** `pythonsecurity:S8707` kept the quality gate at security E after the root
  had been confined with `realpath` + `commonpath`, because the taint engine does not treat a custom helper
  as sanitisation: the `open`/`glob` sinks stayed tainted. The recognised shape is
  `Path(raw).resolve()` + `candidate.is_relative_to(base)` with the checked `Path` used for the operation.
  The standing lesson from 2026-11-01 still applies — a cwd-only guard refused every `mktemp` fixture tree
  and broke 52/77 cases — so the bases are the checkout, the CWD and the system temp dir, and the fixture
  grew out-of-boundary `--check`/`--sync` cases (81/81). A content-derived second input
  (`[workspace] members`) needs its own pre-join guard: `glob.glob("../../*")` reaches the sink before any
  result-containment check runs.
- **A `failure`-level annotation can sit inside a passing step (2026-11-02, #983).** `magic-nix-cache-action`
  defaults to `use-flakehub: null`, tries FlakeHub on every nix job, and logs
  `##[error]Unable to authenticate to FlakeHub` in a step that still exits 0 — so `gh pr checks` is green
  while every nix job carries a red annotation. Fixed at the config default (`with: use-flakehub: false`)
  in all six jobs, not filed as an infra flake. "No warnings" means reading
  `…/check-runs/<job>/annotations` for green jobs too.
- **The docs-link gate scans fenced code blocks for `@`-tokens (2026-11-02, #983).** A disassembly line
  `call *memset` with the GLIBC 2.2.5 symbol version was read as an `@file` import and failed `lint` on a
  docs-only PR. The checker's `@`-skip list covers version tags, SHAs, npm scopes and domains but not ELF
  symbol versions; write the symbol version outside the `@` (or extend the skip list with a fixture) rather
  than disabling the check.
- **A pinned `rust-toolchain.toml` turns a dependency's `rust_version` into a hard gate, and `cargo metadata
  --locked` cannot see it (2026-11-03, #988).** uuid 1.27.0+ declares `rust_version = 1.89.0` while this
  repo pins 1.88.0, so Dependabot's fuzz bump to 1.29.0 could only ever produce
  `rustc 1.88.0 is not supported by … uuid@1.29.0`. Read the ceiling from the registry index
  (`curl -s https://index.crates.io/uu/id/uuid | tail -5`), not from a release note, then either bump the
  MSRV in its own PR or add a commented `ignore` for that dependency's **minor** updates (patches still
  arrive) and close the bump with the job id. The local lock probe is blind here: `check-fuzz-lock.sh` runs
  `cargo metadata --locked`, which read the incompatible lock without complaint (rc=0); only
  `cargo check --manifest-path fuzz/Cargo.toml --locked` fails.
- **Two reds on one lockfile-only PR are two causes (2026-11-03, #988).** `lint` was the inherited stale
  queue block (#965, retired by #990) and `Fuzz Workspace Build` was the real MSRV refusal. A rebase clears
  the first and leaves the second, so "it went green except one" after a rebase is the useful state — read
  each job's log before deciding whether the PR can ever land, and never read a rebased head's remaining red
  as a regression the diff caused.
- **A generated table is evidence about its generator, not about the world (2026-11-04, #1003).** I
  roasted PR #1000 for shipping `scripts/mutation_union.py` "with no fixture", quoting its own
  `SCRIPT_CATALOG.md` cell `called; no fixture`. It was wrong: `test-mutation-union.sh` (14 cases) and
  `test-check-cfg-mutants.sh` exist and run from `validate.sh:196,201`. `gen_script_catalog.py`'s
  `fixture_for()` probes `scripts/test-{stem}.sh`, so `mutation_union.py` is looked up as
  `test-mutation_union.sh` and the real hyphenated file never matches. Confirm an asserted gap on disk
  (`ls`, plus the `validate.sh` call site) before it goes into a review comment, and retract in public
  when it was the tool that misled you.
- **`1188 == 1188` proved nothing (2026-11-04).** `tests/validate_llm_context.py`'s Test Counts check
  compares `context.yaml` against `plans/GOAP_STATE.md`'s `tests_count` — two declared numbers. The live
  inventory (`scripts/coverage-report.sh inventory`, grep-only, fast) measured **1179 on `origin/main`**
  and 1182 here, while both files declared 1188; the stale part was `crates/*/src` (330 recorded, 321
  live). Any counter in `GOAP_STATE.md` needs the command that produced it, and a green drift gate on a
  self-referential pair is not evidence.
- **Adding a module is a gate failure by design (2026-11-04, PR #1000).** `lint`'s LOC gate died on
  `modules_under_loc_limit 118/118 != live src/**/*.rs count 122` because the PR added four
  `src/clock*.rs` files. `test_loc_coverage` requires `under == total == find(src/**/*.rs)` count. I
  pushed after running only targeted fixtures and skipped the full local gate, so CI found it — run
  `python3 tests/validate_llm_context.py` (or `scripts/validate.sh`) whenever files are added or a
  counter moves.
- **`cargo mutants` exit 4 is not a test result (2026-11-04, #1005).** `BaselineFailed` means "the tests
  already fail in an unmutated tree", and `mutation-shard (7)`'s `mutants.out/log/baseline.log` said what
  actually happened: `rustc-LLVM ERROR: IO failure on output stream: No space left on device`. All four
  outcome files were empty, so the shard's own `evidence written` line was false while the aggregator
  correctly failed closed on `missing shard evidence for [7]`. The root cause is scope, not disk luck:
  `TEST_ARGS+=(--lib)` is passed *after* `--`, so it reaches the test phase only, and the recorded
  baseline command `cargo test --no-run --package=chaotic_semantic_memory@0.3.9 --features=…/mcp`
  codegen-compiles all 73 integration targets on a runner with `CARGO_INCREMENTAL=1`.
- **A MISSED mutant can mean "the profile never compiled it" (2026-11-04, PR #998, corrected same
  day).** Its gate scored 66.67% on 19 in-diff mutants with 6 missed, and I first wrote all six off to
  `#[cfg(feature = "…")]` code the arm did not enable (`arm 'crates' … feature: none`): `csm-chaos/
  src/hashing/voronoi_lsh.rs` behind `experimental-voronoi-lsh` and
  `csm-core-lib/src/hashing/chaotic_lsh.rs:1`'s `#![cfg(feature = "chaotic-hashing")]` (both crates
  `default = []`), same class as #952's `cfg(target_arch = "wasm32")` pairs. Re-scoring with the
  features on splits it 4/2: `-p csm-chaos --all-features` → 14 caught / 2 unviable / **0 MISSED**,
  but `-p csm-core-lib --all-features` → 2 caught / 1 unviable / **2 MISSED**, and those two were real
  — the wrapper's `input_dim()` was never read by an assertion, so it could return any constant and
  both tests in that module would still pass. Read the arm's feature list *and then re-score*; the
  blind-profile explanation is a hypothesis about the gate, not a verdict on the tests. #1006 fixes
  the gate half, #998's `71f04548` the test half.
- **A report line assembled from an associative array can label the wrong arm (2026-11-04, #1006).**
  `echo "- Preflight: ${ARM_NAMES[*]} = ${ARM_COUNTS[*]}"` puts an insertion-ordered list next to a
  hash-ordered expansion. With two arms they happened to agree; with three it printed
  `root crates feat-csm-core-lib = 0 1 0` over real counts of `1 0 0`, which reads as "the crates arm
  had mutants, the root arm had none" — the opposite of the truth, and the kind of line a reviewer
  quotes. Any label/value pair written from two arrays must be built by iterating one of them.
  `scripts/test-mutation-no-diff.sh` now pins the exact string.
- **Read push runs, not only PR runs (2026-11-04, #1004).** `origin/main` at `fdc40ef4` fails
  `Test DuckDB Companion` (`libduckdb-sys` bundled unpack, `DirectoryNotEmpty`) while every PR shows that
  job as `skipping` because `detect-changes` path-filters it — so all three PRs in the train were green on
  a red `main`. Corollary for watchers: `gh pr checks --watch | tail -n` reports `tail`'s exit status, not
  the check suite's; my first "all pass" reading came from that pipe. Re-query
  `gh pr checks <n> --json bucket` before calling a head green.
- **A shared `CARGO_TARGET_DIR` across worktrees can invent a failing test (2026-11-04, #1006).** Two
  baseline failures reported by the mutation gate — `voronoi_lsh.rs:289` `left: 1, right: 8` and the same shape in
  `csm-core-lib` — were impossible from the source on disk, and the identical tests passed in the copied-tree
  profile minutes earlier. `touch`ing the file forced a rebuild and everything passed: cargo had reused a test
  binary built from a *different* worktree that shared the target dir. Before concluding a test or a mutant is
  wrong, re-run with a target dir belonging to one tree — the earlier "64%" score was this, not the gate.
- **A new `pub const` in one module leaves bare intra-doc links unresolved in sibling modules (2026-11-03, #961).**
  `MAX_INPUT_DIM` lives in `crates/csm-chaos/src/hashing/mod.rs`, but `chaotic_lsh.rs` and `voronoi_lsh.rs`
  referenced it as `[MAX_INPUT_DIM]`, which rustdoc cannot resolve from those modules — and the `lint` job
  runs `cargo doc --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings`, so the job went red on a docs-only
  defect. The fix is the full path (`[crate::hashing::MAX_INPUT_DIM]`); `cargo doc -p csm-chaos` alone was
  green because it scopes the build, while the workspace-wide command is the gate.
- **A `--features` run does not certify the default build of a `no_std` crate (2026-11-04, #961).**
  `csm-chaos` ships `default = []`, so `#![cfg_attr(not(feature = "std"), no_std)]` is in force unless `std`
  is asked for, and the alloc `ToString` is then absent from the prelude: `cargo test -p csm-chaos --lib --features experimental-voronoi-lsh,std`
  stayed green while the default-feature lib test failed to compile on `to_string()`. Always test default
  first, then `--features std`, then `--all-features`.
- **A CI-truth flag that cites a head other than current `main` is a false pass (2026-11-05).**
  `GOAP_STATE.md` asserted `ci_all_checks_passed: true` on the strength of run 41833935753 at `c9b69ca5`,
  while the two newer `main` push runs had both failed `lint` — so the flag was three heads stale and
  silently implied merges were available when `lint` is a required ruleset context. Derive it from
  `gh run list --workflow=ci.yml --branch main --limit 1` and record the *run ID together with the head SHA*;
  if the recorded SHA != `git rev-parse --short=8 origin/main`, the flag is unverified, not true.
- **`skipped` downstream jobs hide an infra failure (2026-11-05).** Both red runs showed `mutation-shard` and
  `mutation-test` as *skipped* and the macOS builds as *cancelled*, which looks like a partial run; the real
  cause was `lint` dying on runner `No space left on device` and, one head earlier, on magic-nix-cache
  `HTTP 418 ... substituter disabled`. Read `gh run view --log-failed` before opening a fix — a disk-full or
  cache-throttled `lint` is re-run (attempt 2), not coded against, and re-running attempt 1 is what tells you
  whether the failure is environmental or real.
- **A local branch can be a landed change masquerading as pending work (2026-11-05).** `fix/chaos-bound-input-dim`
  had an unpushed-looking commit `f5e41fa9`, but `git diff --stat origin/main f5e41fa9` was empty — squash-merge
  had already landed the same tree as `546727d0`. Compare the tree against `origin/main` before concluding there
  is work to push; an identical tree means reconcile the state files and re-base onto `main`, not re-push.
- **The first failure cause is the front of the queue, not the whole queue (2026-11-05, run 41869624859).**
  `main`'s `lint` failed attempt 1 on runner `No space left on device`; attempt 2 cleared that compile and then
  failed a *different, real* step — `check-goap-queue-issues.sh` rejecting the stale `#961` action left in
  `plans/ACTIONS.md`. So "infra" described only the stage that died first. Re-run to the end before classifying,
  and when the retry fails at a later step, the earlier infra cause was masking a genuine gate failure. Corollary:
  required contexts evaluate on the **PR head**, so the PR that fixes the stale entry is not blocked by red `main`
  — waiting for `main` first would deadlock.
- **Never let a watcher assert a cause it did not measure (2026-11-05).** A monitoring loop printed
  "disk-full reproduced, this is a workflow defect not a flake" on any `completed:failure` — a conclusion baked
  into a status branch. It fired twice, both times wrong. Report `state=completed:failure step=<from the log>`
  and leave the causal claim to whoever reads `--log-failed`.

- **A fixture that returns the assertion's own expected value proves wiring, not behavior (2026-11-05,
  ADR-0104)**: `scripts/test-verify-release-step.sh` stubbed `{"user":{"login":…}}` at HTTP 200 for the step
  that required 200, so a gate that could never pass in production stayed green for a month. The replacement
  assertions are *structural* over the YAML (permission set, one pinned auth action, the token step ordered
  before every consumer, zero secret references, timeout under the credential's lifetime, forbidden triggers
  absent) plus replays whose fixtures are index rows and absent tokens — and each was mutation-proved by
  breaking a copy of the workflow. If mutating the target keeps the fixture green, the fixture is decoration.
- **A doc capability claim has no sensor; only a named file does (2026-11-05)**: `check-adr-parity.sh` proved
  registry row ↔ ADR file, and `check-docs-links.sh` proved the links resolve, while ADR-0039 asserted
  "Trusted Publishing for crates.io (OIDC-based, no tokens)" as delivered and `book/src/release.md` repeated
  "No long-lived API tokens" — all green, all false. Path/number gates catch drift they were told about; a
  wrong *capability* sentence passes every one of them. When a doc line describes a mechanism, name the file
  and step that implement it so a future structural assertion can falsify it.
- **Classify a build-script panic by *where* in the script it died, not by which crate failed (2026-11-05)**:
  `libduckdb-sys` at `build_bundled_cc.rs:65` with `Os { code: 39, DirectoryNotEmpty }` is an unpack colliding
  with pre-existing build state, 69 s after the step started against this repo's own ~20 min cold C++
  measurement — not a compile error, and exit 101 is Rust's panic code rather than a `cc` failure. Reading the
  step timeline plus the message's `kind:` separates "retry the attempt" from "fix the code" faster than any
  badge, and the cache state that carries the residue is queryable (`gh cache list --ref refs/heads/main`).
- **An upstream event blacklist constrains where the token is minted, not who may start the run
  (2026-11-05, ADR-0104)**: this branch first shipped "crates.io publishing is a human dispatch, and a
  release run no longer proves it" — written straight from crates.io refusing OIDC assertions for
  `workflow_run`. That refusal is about the *exchange*, and GitHub's `GITHUB_TOKEN` recursion guard is
  documented to exempt `workflow_dispatch`, so a job inside the release run can POST a dispatch and read
  the spawned run's verdict. Before documenting a channel as manual-only, ask which link in the chain the
  restriction actually lands on; "the job cannot move" is not evidence that "the run cannot be caused".
- **A text-shaped gate reads comments as code (2026-11-05)**: two of the new structural assertions red a
  correct workflow — one because a prose line mentioned `dry_run`, one because a comment quoted the very
  `${{ }}` syntax the rule forbids. An assertion over source either strips comment lines or pins the
  positive artifact instead of the absence of a word (here: the payload is exactly `ref` + `inputs.version`),
  because a checker that punishes documentation teaches the next reader to phrase the rule away.
- **Match a run you caused by the ref you caused it on, not by recency (2026-11-05)**: "newest run of that
  workflow" silently credits a concurrent manual dispatch with this release's outcome. The bound is
  `id > last-seen-before-POST AND head_sha == <release commit>`, and the fixture carries a *newer* run on a
  foreign sha so the assertion can actually fail. If the unreadable-run-list case is not tested too, the
  matcher degrades to guessing on noise the day the API hiccups.
- **A replay of one file cannot see a contract broken between two files (2026-11-05, ADR-0104)**: the dispatch
  step I wrote was well-formed, replayed green against a stubbed API, and would have failed every real release —
  `publish-crates.yml` declares `ref` as a required `workflow_dispatch` input, my payload sent only `version`, so
  GitHub answers 422. The fixture step-replays a body and structurally reads one YAML at a time; nothing joined
  them. The gate that closes the class parses the *receiver's* schema (`on.workflow_dispatch.inputs[*].required`)
  and asserts the sender's payload covers it, plus a second assertion that the receiver declares enough inputs —
  otherwise an empty or renamed schema makes the coverage check quietly vacuous. Whenever two files must agree and
  every test looks at one of them, the missing test is the one that reads both.
- **A `perf(...)` resubmission's cited baseline must name the same benchmark id (2026-11-08,
  #1018/#1017)**: both PRs put a `## Performance Evidence` section in the body and passed the
  shape gate while citing `hvec_from_bytes` / `hvec_to_bytes` — benchmarks of a *different type* —
  and neither number pair matched `plans/evidence/bench/canonical.json` (`hvec_from_bytes` 51.60 ns,
  `hvec_to_bytes` 88.91 ns). One PR changed `BHVec10240`, whose benchmark has no canonical row at
  all. Open the cited file and confirm the row exists for the changed function; a baseline that
  cannot be the source of the "before" number is evidence the claim was assembled, not measured.
- **Check a probability sampler's declared range before trusting a "sparsity" knob (2026-11-08,
  #1016)**: `Slhm2d::next_value()` is uniform `[0,1)`; the PR did `prob = (v1 + 1.0) / 2.0`, so
  `prob ∈ [0.5,1)` and `prob <= sparsity` was false for every documented `0.1–0.5`. The matrix was
  all zeros, including in the PR's own benchmark. The tests could not see it because they asserted
  only `non_zero > 0` (at `sparsity = 1.0`) and compared `0.9` vs `0.5`, where one side is
  trivially empty. A distribution test must pin the *ratio* at named values, not the existence of
  any non-zero entry.
- **A cited paper can refute the PR that cites it (2026-11-08, #1016)**: arXiv:2611.05791 exists and
  its abstract says the FlyHash quality advantage does not translate — codes are larger and slower
  than SimHash at equal bits, and HNSW dominates at ordinary scale. Always read the abstract of the
  "research basis", not just that the link resolves: a real citation is not a supporting one.
- **`libduckdb-sys` unpacks into `<target>/duckdb-sources/<hash>` with non-atomic directory publish (2026-11-08, #1004)**:
  `libduckdb-sys` unpacks bundled DuckDB into a temporary `.duckdb-unpack-*` staging directory and then publishes with
  `fs::rename(staging, dest)` where dest is `<target>/duckdb-sources/<hash>` (or `<target>/<triple>/duckdb-sources/<hash>`),
  creating `.complete` inside when finished. If a previous run or interrupted build leaves that destination existing
  without `.complete`, `fs::rename` panics with `Os { code: 39, kind: DirectoryNotEmpty }`. Purging abandoned staging
  dirs and incomplete source trees restores idempotency across cached CI runs.
- **Verify on-disk layout against actual build artifacts, not documentation or assumption (2026-11-08, #1004/#1020)**:
  PR #1020 asserted `<target>/<profile>/build/libduckdb-sys-*/out/duckdb-sources/<hash>`, whereas `build_paths::sources_root()`
  actually places `duckdb-sources` directly in the target root (`<target>/duckdb-sources/<hash>`). Always inspect
  `find target -type d -name ...` on real target trees before pinning fixture assertions.
- **Probing script fixtures must resolve hyphen/underscore stem variants (2026-11-11, #1003)**:
  Static fixture resolution via naive `test-{stem}.*` misses cross-language naming conventions (Python scripts
  use underscores while bash tests prefer hyphens, e.g. `mutation_union.py` $\to$ `test-mutation-union.sh`).
  Probing the dual representation prevents generated catalogs from asserting false gaps that mislead operators.
- **Always review and roast PRs across both codebase impact and workflow tooling impact (2026-11-11)**:
  A PR's viability is not only whether Rust code passes unit tests, but how it impacts the broader engineering
  workflow: skills (`.agents/skills/`), `AGENTS.md`, `HARNESS.md`, guardrails (`validate.sh`, drift gates),
  and GitHub workflows (`.github/workflows/*.yml`). Any code change that shifts preconditions, tools, or
  invariants must reconcile its workflow contracts before merge.
- **Evidence gaps are not negative findings (2026-11-11, PR #1022 correction)**: a benchmark number that disagrees with `canonical.json` means the cited baseline is unsupported, not that the number was fabricated or that the change has no impact. A failed workflow with missing jobs/annotations names no root cause. Preserve uncertainty, retrieve complete jobs and annotations, and keep a correct-but-unmeasured PR open.

- **Classify GitHub commit lookup failures before judging a pin (2026-11-12, #1002)**: For `GET /repos/{owner}/{repo}/commits/{sha}`, only the explicit `422` message `No commit found for SHA` proves the commit is absent. A `404` can conceal private-resource or access failures; generic `422`, `401`/`403`/`429`, server, and transport failures are unverified. Use `gh api --include` to retain the HTTP status, cache repeated `owner/repo@sha` lookups, and stop additional calls after rate-limit/auth/network/server failures. Keep local offline checks nonfatal but explicit; CI's required flag must fail on every unverified result. Sources: [GitHub REST troubleshooting](https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api), [`gh api` manual](https://cli.github.com/manual/gh_api).

- **A cancelled Actions job with no runner or steps is unverified, not a code verdict (2026-11-12, PR #1031):** `Build CLI (macos-arm64)` had `conclusion=cancelled`, empty `runner_name`, no steps, and no retrievable log. A targeted debug retry (`gh run rerun --job 131362307036 --debug`) passed in 2m55s as job `131373039857`. Treat the cancelled attempt as neither a pass nor proof of a code defect; inspect job metadata and retry that specific job before changing code. `gh pr checks --json` buckets a cancelled check as `cancel` (`pass`/`fail`/`pending`/`skipping`/`cancel`), so the summary line never separates infra from code — and `gh run view <run> --json jobs` exposes no runner field at all (`databaseId`, `name`, `status`, `conclusion`, `steps` only). The runner lives in the REST job object: `gh api repos/{owner}/{repo}/actions/jobs/<databaseId>`, where `runner_name: ""` with zero steps is the tell, and GitHub's own `notice` annotation names the cause (run `43100323728`: "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.").
- **A floating `stable` canary turns new cargo *manifest* lints into hard errors (2026-11-13, #1031 run 43403864562)**:
  ci.yml's `stable-toolchain` job installs `toolchain: stable`, and
  `actions-rust-lang/setup-rust-toolchain` exports `CARGO_BUILD_WARNINGS=deny`, so a manifest that is merely
  warned about on the pinned 1.88 toolchain fails there the moment stable adds a lint. Rust 1.100.0 added
  `cargo::unused_dependencies` and `cargo::redundant_homepage`; the failing run named eight warnings
  (workspace 4, root 1, `csm-core-lib` 2, `csm-retrieval` 1 — read the per-package "generated N warnings"
  counters, not the eyeballed list), none of them caused by the PR under test. Reproduce with the job's own command before touching code:
  `rustup toolchain install 1.100.0` then
  `CARGO_BUILD_WARNINGS=deny cargo +1.100.0 test -p csm-core-lib -p csm-retrieval --locked` (rc 101 before, 0 after).
  Fix by deleting the dead weight — `[lints.cargo]` allows do work (silently accepted by 1.100, printed as
  "unused manifest key `lints.cargo` (may be supported in a future version)" by 1.88, still exit 0 under
  `CARGO_BUILD_WARNINGS=deny`), but an allow silences the whole class, including the target-specific case below.
- **cargo's unused-dependency analysis is per feature set and per target, so a host default build is wrong in both directions (2026-11-13)**:
  the lint reasons about the compile units *it* is building. A host `--all-targets` default-feature build
  reports `csm-wasm`'s `chaotic_semantic_memory` (used there only behind `#[cfg(target_arch = "wasm32")]`)
  and the root's `rand_chacha` (`examples/scale_evidence/util.rs` uses it, but that example is never compiled
  without its `required-features`). Delete a dependency only after grepping every path
  (`rg -n '<crate>' src crates benches examples tests`) *and* re-running the other target's gate
  (`cargo check --target wasm32-unknown-unknown -p csm-wasm`) — never on the host warning alone.
- **A dependency change is not a one-lockfile change (2026-11-13, #1032)**: `fuzz/` is a **separate
  workspace with its own lockfile**, so the root `Cargo.lock` says nothing about it — and because
  `fuzz/`'s lock lists the dependency list of every path dependency it reaches (`csm-core-lib`,
  `csm-retrieval`), *removing* a dependency from a workspace member also invalidates it. Measured: the
  first CI run of the manifest-lint fix failed `Fuzz Workspace Build` in 29 s, exit 101, on
  `cargo check --manifest-path fuzz/Cargo.toml --all-targets --locked` — "the lock file … needs to be
  updated but `--locked` was passed". Refresh with `cargo check --manifest-path fuzz/Cargo.toml
  --all-targets` (no `--locked`) and re-run `--locked`; `scripts/check-fuzz-lock.sh` is the lockfile-only
  probe (~1.5 s) that `validate.sh` runs, and it fails on exactly this drift.
- **Criterion's printed `time:` centre is the slope, not the median (2026-11-13, #1022 roast)**: the
  terminal line and the `change:` percentages come from the slope estimator. `estimates.json` carries
  `.median.point_estimate` + `.median.confidence_interval` separately — one measured leg differed by 16 %
  (slope 1550 ns vs median 1806 ns) — so quote the JSON when the number is evidence. Snapshot each leg's
  `new/` before the next leg overwrites it: Criterion persists only the *named* baselines
  (`--save-baseline`), and dropping the transient `new/` directories loses every intermediate leg's
  medians (three of four legs in this session became unrecoverable exactly that way).
- **On a shared host, alternating legs alone do not make an A/B valid (2026-11-13, #1022)**: three
  interleaved rounds of the same two binaries gave 1036/996/1060 ns (unpatched) vs 649/684/664 ns
  (patched) at load 3.7–5.5, then the **inverse** — 1152/1143/1173 vs 2479/1968/2517 — at comparable
  load, then 2897/3172/3488 vs 1550/1644/1206 at load 8.8–10.7. Within-variant spread across rounds
  (~3.5×) exceeded every between-variant gap, so no ratio was defensible and the claim stayed unproven.
  Requirements beyond interleaving: a repeatable **sign**, the load recorded before each leg, the excluded
  legs and the noise floor disclosed, and the same-load pair as the unit of comparison. One favourable
  pair is not evidence — and neither is a loud claim in a PR body (`perf` gate reads presence and shape,
  never truth).
- **A cancellation is not a diagnosis (2026-11-13, #1032/#1031)**: a required check reading `cancel` with
  empty `runner_name` and zero steps has at least two candidate causes — a *superseded-run cancellation*
  (`ci.yml`'s concurrency group cancels in-flight runs for the same ref, PR runs included) and runner
  *capacity/queueing*. Check `gh run list --branch <ref> --limit 3` for a newer run on the same head
  before reaching for capacity: a generic `notice` annotation on some other, older run does not identify
  this job's cause, and asserting one from a cancellation alone is a made-up causal story (the superseded
  `mutation-test` on `7adfd5b5` was exactly this).


- **Treat new `cargo audit` findings as reachable dependency changes (2026-11-14, #1034)**: confirm
  the reverse path with `cargo metadata --locked --all-features`, then select the lowest compatible
  patched version in the lockfile instead of suppressing the advisory. Check a separate workspace's
  lockfile for that package before deciding whether it needs refresh; `fuzz/Cargo.lock` had no
  `quinn-udp` entry in this fix. `cargo audit` plus `cargo deny --locked check` proved the advisory
  was cleared without widening the allowed-advisory policy.

- **A merged PR can leave a closed issue in the active GOAP queue (2026-11-15, #1034/#1035)**:
  main CI fails `check-goap-queue-issues.sh` when an issue auto-closed by merge remains in
  `plans/ACTIONS.md`. If the merge lands before queue reconciliation, remove the action and
  update `queued_actions_count` plus the trailing `action_last_completed` in a follow-up PR.
  Read downstream `workflow_run` jobs individually: a green gate with only its summary job
  and a green release with `no-verdict` are not security-audit or publication evidence.

- **A Rust build cannot live under `/tmp` here, and a full root fs forges a link failure
  (2026-11-15)**: `/tmp` is a 7.5 GB tmpfs, so a worktree there dies mid-`validate.sh` with
  `rustc-LLVM ERROR: IO failure on output stream: Disk quota exceeded` (os error 122) once
  `target/` passes ~2.6 GB; repo worktrees belong in `.qoder/worktrees/`, and a docs-only branch
  can be moved out with `git diff > patch` plus `install -D` copies into the main worktree. On `/`,
  `target/debug` had reached 132 GB of 468 GB (100% full), and the test-link stage then failed
  `ld.bfd: final link failed: No space left on device` — an environmental red that reads like a
  code error. Run `df -h /` before diagnosing a link failure, and recover with
  `rm -rf target/debug` (freed 131 GB, back to 71%); treat the clean-runner PR CI as the
  authoritative gate when the local cache cannot fit.

- **A skipped path-filtered job and an unrun gate look identical in the PR view
  (2026-11-15)**: `ci.yml`'s `rust_src` pattern list covered `src/**` and `crates/**` but not
  `src/cli/mcp.rs`, so an MCP-CLI-only change selected `cli_cross` and left `mcp_feature` false —
  the MCP feature never compiled, yet the check list read green because every context that did run
  passed. Path selection *is* gate logic: put it in tested code (`crates/csm-ci-selection`, 49
  tests) with a fail-closed default (unresolvable ref, failed diff, empty change set, unclassified
  path, policy/manifest mismatch → enable every job), and assert in a test that the workflow carries
  no patterns of its own. `gh pr checks` cannot show the difference: the job reports `skipped`.

- **`#![cfg_attr(test, allow(...))]` is inert for a `#[cfg(test)] mod` (2026-11-15)**: the
  crate-level `test` cfg is false for a `#[cfg(test)]` module while the non-test crate is compiled,
  so the allowance never applied and `clippy --all-targets -D warnings` rejected `expect_used`
  inside the test module. Keep the workspace lint policy intact and put the allowance on the test
  module or file itself.

- **Adding a default workspace member re-resolves the root lockfile (2026-11-15)**: the new crate
  added one package, but the same re-resolve folded `windows-sys`/`windows-targets` from two edges
  each onto 0.61.2/0.60.2. `cargo update -p windows-sys --precise <older>` cannot undo that (the
  dedup resolved upward); either say so in the PR or regenerate the lockfile offline so the diff
  holds only the new package.

- **`npx commitlint --from <base> --to <head>` reports only the tip commit (2026-11-15)**: a
  three-commit branch whose *middle* commit used a scope outside `scope-enum` (`docs(plans)`) came
  back "✔ found 0 problems" — both with refs and with the full SHAs the CI job feeds it
  (`--from ${{ github.event.pull_request.base.sha }} --to ${{ github.event.pull_request.head.sha }}`),
  so such a PR can merge with a mis-scoped middle commit and nothing turns red. Probe the scope
  before committing: `printf 'docs(plans): probe\n' | npx commitlint` fails, `printf 'docs(goap):
  probe\n' | npx commitlint` passes. There is no `plans` scope — plans/progress records use `goap`,
  agent-facing files use `agents`. Fix an already-committed scope by rewording that commit
  (`GIT_SEQUENCE_EDITOR` + `GIT_EDITOR` scripts driving `git rebase -i <base>`), confirm the tree is
  untouched (`git diff --stat <old-head> HEAD` empty), then `git push --force-with-lease`.

- **A "missing shard evidence" verdict can be a mutant, not a budget (2026-11-15)**: the required
  `mutation-test` context on #1038 failed because shard 5 was cancelled at its 45-minute limit while
  shards 1-4 and 6-8 finished in 5-8 minutes. Download the shard artifacts before touching any
  timeout — `gh run download <run> -n mutants-shard-<i>` yields `mutants.out/{caught,missed,
  timeout,unviable}.txt`, which name what actually happened. Here they showed the diff's own parser
  held a mutant (`index += 1 -> -=` on a loop cursor) that never terminated: non-terminating
  mutants are indistinguishable from a slow runner until the artifact says so. A loop whose exit
  depends on an arithmetic update is mutant-shaped; walk an iterator instead
  (`while let Some(token) = tokens.next()`), and let any counter serve diagnostics only.

- **`--lib` cannot kill a bin-target mutant (2026-11-15)**: the mutation profile runs unit tests
  only, which never build `src/main.rs`/`src/bin/*.rs`, so every mutant there is reported MISSED —
  measured 32 of 34 on the #1038 diff, enough to cap the union at 73/(73+8+32) = 65% against the 85%
  bar and make the gate unpassable for any crate whose binary carries logic, however well tested its
  library is. `scripts/mutation_test.sh` now excludes both bin shapes for that profile (`**` is
  required: a single `*` does not cross `/`, measured 140 -> 140 versus 140 -> 103 mutants), and the
  residual is stated: binaries are covered by the CLI/integration targets.

- **cargo-mutants `--in-place` holds your working tree while it runs (2026-11-15)**: `git status`
  mid-run shows the mutated file, and an interrupted run leaves the mutation behind, so re-read the
  file (or restore it) before concluding the code is wrong. The reproduction that settled #1038 was
  exactly this — the "bug" visible in `changed.rs` was the run's own mutant.

## 2026-11-15 — A cancelled shard run reads as a broken gate (CI selector, #1038)

The `mutation-test` aggregator failed on head `24acef21` with

```
error: artifact directory shards does not exist (download step produced nothing)
```

which reads exactly like "the shards never uploaded" — and the *previous* failure on this PR really
was missing shard evidence (shard 5 cancelled at its own 45-minute limit). Here the cause was
self-inflicted: pushing three docs-only commits while that run was in flight let the workflow's
`concurrency` group cancel the eight `mutation-shard` jobs, while the aggregator — which only
consumes them at its last step — ran anyway and reported their absence. One call disambiguated it:
`gh run view <run> --json jobs` → `mutation-shard | completed cancelled`.

Rule: before diagnosing an aggregate failure, read the **producer** jobs' conclusions — `cancelled`
means no evidence, `failure` means evidence — and never treat the aggregate's message as a verdict on
the diff. A cancelling push also voids every green tick on the head it replaces, so verification must
name the SHA, never the PR.

## 2026-11-15 — the mutation gate's build scope was never scoped

`--lib` after `--` is a *test-side* flag: cargo-mutants hands the post-`--` tail to the test
invocation, so the build it runs for every mutant and for its unmutated baseline kept compiling all
75 integration targets of the root package. On `CARGO_INCREMENTAL=1` (pinned at `ci.yml:597`) that
was 2624 MB of `debug/incremental` versus 449 MB for `--lib`, and 387 s versus 184 s — the cheapest
disk bomb in this repository, and it presented as `BaselineFailed` without a single mutant outcome.

Rules this produced:
1. **A scope flag must be reachable by every phase that pays for it.** Ask which phase each argv
   form reaches before measuring: `-C, --cargo-arg=…` reaches build and test, a post-`--` argument
   reaches the test run only. Evidence lives in the per-phase argv of `mutants.out/debug.log`.
2. **Instrument a scratch `CARGO_TARGET_DIR` per shape when the measurement *is* the cache.** Sharing
   one target dir between the before and after runs measures the second run's warm cache, not the
   change.
3. **Verify the committed blob, not the working tree.** A selective-commit tool that reports
   "edits lines added by unrecorded" can stage part of a patch: `be7d3c23` was syntactically valid,
   passed every fixture (which ran from the working tree), and called `baseline_failure_detail` in a
   file whose committed copy never defined it (`grep -c` on `git show HEAD:<path>` found 1 occurrence
   where the tree had 2). Read the blob before pushing, or commit whole files.
4. **An ungated fixture is not evidence.** `scripts/test-mutation-arms.sh` asserted on `-- --lib`;
   nothing ran it, so the flag move would have left its extraction empty and its assertions vacuous.
   Wiring a fixture into `validate.sh` is part of the change that breaks it, not a follow-up.
5. **Unmerged work does not exist until you look for it.** This issue was already implemented in
   `9865cdee` on a branch with no PR; `git log --oneline <candidate-branch>` plus
   `gh pr list --state all --head <branch>` costs one call and prevented a duplicate fix (Rule 10:
   re-create on current `main`, keep what is better, add what is missing).

## 2026-11-16 — the release gate samples open PRs when it runs, not when main moved

`Pre-Release Gate`'s `pr-drain-check` calls `gh pr list --state open` inside the job, so what it sees
is the PR set at *gate-run* time. The gate is a `workflow_run` sibling of `CI`, which means it starts
roughly when `CI` finishes on the new head — 30 to 45 minutes after the push that moved `main`. A PR
opened in that window fails the check even though `main` was pushed from a quiet repository, which is
exactly what happened to `66195f0f` (pushed by merging the docs PR #1044; the check ran at 15:14:37,
with #1045 open in the meantime) and to `d1ec01bf` (the `rmcp` merge, whose check ran at 14:10 while
the roast PR #1044 was open). Every gate run since 2026-11-15 15:26 failed; the last pass, `d3a5c3dd`
at 19:13, was the last stretch where nobody had a PR open for the whole window.

Rules this produced:
1. **Read the gate job, not the badge, before blaming a diff.** The refusal text says
   "Found N open PRs without hold-for-next/deferred labels" and the job then echoes the exact list;
   `gh run view <gate-run> --log-failed` names both the count and the heads. A drain failure after a
   merge of your own says nothing about the merged change.
2. **A release-only main is a quiescence window, not a state you reach by merging.** Between the
   push that moves `main` and the gate that runs ~40 minutes later, keep the repository free of
   unlabelled PRs, or accept that the gate refuses and the sibling `Release` run emits its
   `no-verdict` fail-closed message ("validation should have run and did not") for that head.
3. **`hold-for-next` / `deferred` are the sanctioned way to keep a PR open across that window.** They
   are exclusions in the check's own `jq`, so they mean "parked on purpose" — labelling a PR you
   intend to merge next would be gaming the gate, not using it.
4. **A queued gate run is not a verdict.** bg_41 watched `Pre-Release Gate` for `d1ec01bf` while it
   still read `queued/`; the run only became meaningful 40 minutes in. Wait for `completed/`, and
   read the per-job conclusions rather than the run conclusion alone.

## 2026-11-17 — a dry-run dispatch is the sensor for crates.io trusted publishing

`publish-crates.yml` requests its OIDC token before it publishes, so `dry_run=true` rehearses the
whole chain up to the registry without uploading anything. Run `44030925121` (dispatched for
`refs/tags/v0.3.9`, `version=0.3.9`) printed the two facts that matter — "All nine crates declare
0.3.9 at refs/tags/v0.3.9" and "Retrieved JWT token successfully" — and then the exchange refused:

```
Status: 400. The Trusted Publishing config for repository `d-o-hub/chaotic_semantic_memory`
does not match the workflow filename `publish-crates.yml` in the JWT.
Expected workflow filenames: `release.yml` x9
```

So all nine crates have a trusted-publisher config, and every one names the retired `release.yml`
path. Nothing was uploaded; the post step reports "No token to revoke".

Rules this produced:
1. **The 400 body is the only readable view of the trusted-publisher configs.** There is no API that
   lists them, so a rehearsal dispatch is how you learn what they say — and its failure mode is safe
   (no upload, no token).
2. **Fix the config, not the workflow.** The JWT carries the *calling* workflow's filename, so the
   nine crates must name `publish-crates.yml`. Renaming the workflow back to `release.yml` would
   reintroduce the tag-push recursion problem ADR-0104 was written to escape.
3. **A dry run proves plumbing, never permissions.** The version/ref confirmation and the JWT mint
   are real evidence; the publish scopes are only proven by an upload, so the first live dispatch is
   still the moment `release_pipeline_validated` can flip.

## 2026-11-17 (later) — v0.3.9 is on crates.io 9/9, and the token path is what proved it

The nine publish crates went from 0.3.8 to 0.3.9 with a local `cargo publish -p <crate>` loop from
tag `642238f0` in the workflow's dependency order, and the registry now answers
`max_version 0.3.9` for all nine. The ADR-0104 OIDC dispatch is still unproven (its
trusted-publisher configs name `release.yml`), so this was the fallback path, not the designed one.

Rules this produced:
1. **A verification build needs a target dir on a real disk.** The tag worktree sat in `/tmp`, a
   7.5 G tmpfs here: the `csm-duckdb` bundled-DuckDB verify build filled it and `ar` died with
   "No space left on device" *after* the other eight had uploaded. Pointing `CARGO_TARGET_DIR` at
   `/` let the same publish finish in 26 minutes.
2. **Dependency order is load-bearing, not stylistic.** A `cargo package` of the root crate before
   its siblings are on the index fails with "failed to select a version for the requirement
   `csm-chaos = ^0.3.9`; candidate versions found which didn't match: 0.3.8, 0.3.7" — the same
   reason `publish-crates.yml` iterates `csm-chaos` first.
3. **An ENOSPC mid-series is resumable.** Published versions are immutable, so the retry publishes
   only the missing crate, and an "already uploaded" answer means skip, not fail.
4. **Verify through the API, not the index body.** `jq '[.vers] | last'` over newline-delimited
   sparse-index JSON prints one line per version; `/api/v1/crates/<name>` returns a single
   `max_version` and is the honest check. Both need a `User-Agent` or crates.io answers 403.

## 2026-11-24 — a new RustSec advisory reds every PR at once; fix it on `main`, not on the bot PR

Dependabot PR #1051 (a `taiki-e/install-action` bump, workflow-only) failed `lint` and `Cargo Deny`.
The diff was innocent: `main`'s last green CI (2026-11-17) predates two advisories published since,
so `cargo deny --locked check` fails on `main` and on every open PR regardless of what they touch.
`lint` and `Cargo Deny` are the same `cargo deny` run, so one cause shows up as two red contexts.

Rules this produced:
1. **The annotation says nothing; the log does.** Both checks annotate only "Process completed with
   exit code 1". The cause is the `error[vulnerability]` / `error[unmaintained]` block near the end
   of `gh api repos/<o>/<r>/actions/jobs/<id>/logs`. The `HTTP error 418 ... Magic Nix Cache`
   lines earlier in the same log were non-fatal warnings here, so the "418 = infra, just re-run"
   rule only applies when the 418 is the *failure* reason, never when `advisories FAILED` follows.
2. **Pick the fix by whether a patch exists.** Patched (`RUSTSEC-2026-0592`, `url` 2.5.8 -> 2.5.9):
   `cargo update -p url --precise 2.5.9` (lockfile only; `form_urlencoded` moved with it) and no
   ignore. No patch (`RUSTSEC-2026-0543`, `chrono` unmaintained, all versions): a reasoned ignore in
   `deny.toml` **and** `.cargo/audit.toml` (parity gate #903), with the reason stating why removal is
   impossible — here `chrono` is direct in four crates and also transitive via libsql, rmcp,
   schemars and cloudevents-sdk.
3. **Never hand-edit the Dependabot head.** It stops Dependabot rebasing it and bakes unrelated
   security fixes into a workflow bump. Land the advisory fix on its own branch off `main`, then
   `@dependabot rebase` the bot PRs.
4. **Reproduce before claiming green.** Run the control on the unmodified tree, then the fix:
   `env -u LD_LIBRARY_PATH cargo deny --locked check` failed with exactly the two CI advisories on
   `main` and passed advisories/bans/licenses/sources on the branch. The stale-ignore
   `advisory-not-detected` warnings are warnings, not failures; `deny.toml` stays additive-only.

## 2026-11-24 — draining bot PRs: verify the PR object, the ref, and the failure kind

Landing six bot PRs after the advisory fix produced three failure modes that all looked like "the
branch is fine" from `git` alone.

Rules this produced:
1. **A bot can close its own PR mid-flight.** #1052 went `closed` at 11:28Z with the comment
   "Looks like these dependencies are updatable in another way" and was replaced by #1058; its
   branch was deleted and later re-created, so `git ls-remote` found a branch whose PR was already
   dead. Check `gh pr view <n> --json state` (or `gh api pulls/<n> --jq .state`) **before** pushing
   to a bot branch, and treat the replacement PR as the unit of work.
2. **`gh pr view` can report a stale head after a force-push or a close.** `headRefOid` kept showing
   the pre-push SHA while `git/ref/heads/<branch>` already had the new one, which made a healthy push
   look like it had never landed. Cross-check with `gh api repos/<o>/<r>/pulls/<n> --jq .head.sha`
   and `gh api .../git/ref/heads/<branch> --jq .object.sha`; also compare the check-run links' run ID
   against the run created for the new head.
3. **`--force-with-lease` needs the branch's own remote-tracking ref.** Pushing `review-1054` onto
   `refs/heads/dependabot/...` failed with "stale info" because no `refs/remotes/origin/<branch>`
   existed. Fetch it explicitly (`git fetch origin refs/heads/<branch>:refs/remotes/origin/<branch>`)
   instead of dropping `--force-with-lease`, which is the guard that stops a clobbering push.
4. **Re-fetching a bot head needs `-f`.** `git fetch origin refs/pull/N/head:refs/remotes/pr/N` is
   rejected as non-fast-forward after Dependabot rebases its own branch; `git fetch -f` is correct
   for a read-only PR ref.
5. **Read the failure kind before re-running.** `cancelled` with `runner_name: ""` and `steps: []` is
   a provisioning failure, not a test failure — `mergeStateStatus: UNSTABLE` (not `BLOCKED`) says the
   required contexts already passed. `gh run rerun <run> --job <job>` retries just that job; a
   `failure` with a populated log is a real signal and must be read instead.

### A gate that compares two stored copies proves nothing (2026-11-25, #1063/#1073)

`tests/validate_llm_context.py`'s Test Counts check compared context.yaml against
GOAP_STATE.md — both stored copies — while every sibling check (skills, ADRs, LOC)
derived from the tree. The counter drifted 1192 → 1244 (+52) across three weeks of green
gates. Rule: a counter gate must derive at least one side from the tree; stored copies
can corroborate each other but never substitute. Same family as the CI-truth rule
(GOAP_STATE no longer stores `main_head`/`ci_all_checks_passed`): whatever two files can
agree on can rot together. Encoded in AGENTS.md Key Invariants.

### Two local-run hazards in validate.sh (2026-11-25)

1. `test-self-fix-loop-safety.sh` invokes the real `self-fix-loop.sh` with inherited
   stdin. In CI stdin is discarded (`read` hits EOF, refusal, fixture passes); locally
   under a pty nobody writes to, the confirmation `read` blocks forever — a 17-minute
   wedge here until writing "no" to the pty. Feeding the subprocess `</dev/null` would
   make the refusal deterministic in every environment (worth folding into the wiring
   work under #1069).
2. `cargo test --no-run --all-features` reaches the bundled DuckDB C++ debug build
   (libduckdb-sys build script serially compiling thousands of TU's) — hours in this
   sandbox. Local full validate is therefore not practical here; the PR's CI `lint` job
   (same validate.sh) is the full proof, per the 2026-11-24 precedent. Rationale cards
   already exist (`duckdb_cache_unpack_repaired`); the cost, not the correctness, was
   new information.

## 2026-11-25 — networkless remote-contract tests: construct the shape, not the endpoint

Testing "remote (Turso/libSQL URL) persistence refuses X" without a network:
`Persistence`'s fields are `pub(crate)`, so an in-crate test constructs the
remote *shape* — `db` cloned from a live local handle, `local_path: None`.
Every refusal guard (`backup`, `restore`) checks `local_path` before any I/O or
connection acquisition, so the construct exercises the exact production branch
with zero network dependency, and lib-target placement keeps it
mutation-visible (a `-> Ok(())` mutant on those fns now fails a test that never
needs an endpoint). The old incident notes – `new_turso*` builds a remote
`Builder` and connects eagerly – is what makes the shape extraction necessary
rather than lazy.

Also re-measured, same session: stale working-tree file copies carried across
rebases (autostash restores them after `rebase` finishes) can be older than the
branch's own commit — always re-derive WT content against code truth before
trusting `git diff HEAD` directionality.

## 2026-11-25 — an ignore's reason text is not the dependency graph; walk the lock

Six advisory ignores (time/lru/zstd family) cited "pinned by tantivy
(transitive via fastembed)" — but a Cargo.lock dependency-walk showed
fastembed never depended on tantivy; the whole subtree entered through
csm-retrieval's dead optional dep alone. When retiring ignores, never trust the
reason's claimed path: derive `who depends on X` from the lock (package blocks
list dependents), and in both directions (X's deps: where do time/lru/zstd
come from). The zip retirement precedent generalizes: when the package leaves
the lock, its ignores leave with it — but verify each remaining ignore still
has a live referent (all 5 survivors re-checked in-lock before pushing). The
misattribution itself is evidence why the audit-parity gate compares ID sets,
not reasons: two files with matching sets can still share a wrong story.

## 2026-11-25 — an equality-only assertion cannot kill a return-value mutant

#1078's mutation red taught the shape twice over. (1) A "compare two runs for
equality" test passes against ANY mutation that returns the same value from
both calls — `Ok(Default::default())` satisfies `manifest1 == manifest2`
exactly as well as the real body, so it survives as MISS; only concrete
value assertions (schema_version == 1, version strings, mapped rows/bytes,
UUID shape) fail under the mutant. (2) The mutation profile runs `--lib`
only: integration-target tests never see a mutant, so a touched fn with no
lib-target test is invisible-but-mortal — its return-value mutant counts in
the union denominator and no test kills it. Both landed as the recorded rule
demands unit tests in the lib target for any logic touched under src/** or
crates/** — and the roast discipline already knew to distrust this claim
class: "zero mutant surface" is a measurement, not a design intention — say
"the mutants are X and each has its killer" instead.

## 2026-11-25 — when the mutation union scores a fn that cannot compile, read the artifacts before writing another test

A union score is an ARTIFACT-derived claim, and the artifact can be stale.
The three fingerprints of a phantom-missed, all present in the #1078 shards:
(1) the mutant cannot compile in the target tree (the mutated return type has
no Default), so any run that really built it would classify it unviable, not
missed; (2) the mutant's Build phase is suspiciously instant (0.2s "Fresh"
over a cache) while its healthy sibling rebuilt for real seconds; (3) the test
binary hash is identical across DIFFERENT heads — a change that adds a test
cannot produce the same binary. Verify with `--list` (no build needed) and
grep the job logs for the new test's name: zero occurrences on a head that
contains it settles the verdict as instrumentation. The doctrine holds:
phantoms are counted out with a documented, surgical `--exclude-re`, never
chased with a test — but the exclude must be PROVEN, because
`--exclude-re` takes a regex and the mutant names carry literal parens:
`Ok(D)` must be spelled `Ok\(D\(\)\)`; an unescaped or wrongly-sequenced group
matches nothing, the phantom sails through, and the gate fails again an hour
later. Run the same pinned cargo-mutants locally on `--list` before pushing.

## 2026-11-25 — a referenced-by gate must fail in both directions, and removals re-run it

Two #1069 measurements. (1) Wiring gates drift in BOTH directions: an
orphaned-entry rule without a stale-assertion rule rots into an unused
exceptions table, so scripts/SCRIPT_WIRING.md rows are checked against
reality too — a row whose script gained a caller (or left the tree) fails
the gate, forcing the table to say what is. (2) An orphan list is a SNAPSHOT:
removing the first orphans changed other rows' caller sets (the
scripts/skill-memory/ family's only callers were each other) — after any
removal or wiring change, re-run the gate before believing it green. The
same principle as coverage counters: derive, don't copy.

## 2026-11-25 — a claims-only PR is verified by re-derivation, not by knowing the repo

Writing the README coverage PR surfaced the real hazard of claims work: every
fact asserted in prose must be re-derived from the artifact it cites, because
memory of the repo is not evidence. Three concrete catches in one PR: (1) all 8
ADR filenames I wrote from memory were wrong — `ls plans/adr/` showed every name
misremembered; check-docs-links would have caught them as broken links, but the
*correct* names could only come from the directory listing, not recall, so the
fix was re-deriving each row before validation, not patching after a red gate. (2) The "~24ms is stale, 19.4ms is current"
issue summary itself turned out to be half-right: opening ann_scale.json showed
four backends — the stale number is the bucket heuristic's p50 (24379µs with
exact_fallbacks=25, i.e. the no-ANN default path), while 19.4ms is the pure
exact backend baseline. The honest fix cites both; adopting the issue's number
alone would have re-introduced a subtler misattribution. (3) Feature names and
descriptions came from `[features]` in Cargo.toml, not from the ADR titles —
ADR-0072's title says "OTLP Exporter" while the same block defines
`prometheus`; the README row cites what the feature actually enables per the
Cargo.toml comment. Rule: for claims-only diffs, the review step is the same as
for code — walk to the source of each claim.

## 2026-11-26 — a counter's comment is a claim too, and the alert-number half rots independently

Fixing `dependabot_alerts_open` (3 → 2) surfaced that the coupled claim — the
deny.toml comment naming "Dependabot alerts #1, #4" — had rotted in a different
direction: #1 and #19 are open, #4 is `fixed` because benchmarks/Cargo.lock
dropped the dependency entirely (a fixed alert with `first_patched_version:
null` means "the package left the manifest", not "a patch landed"). Two lessons:
(1) when you re-measure a counter, grep the repo for the same measurement's
other copies — the count and the per-alert citations live in different files and
rot on different schedules; (2) before retiring an ignore on the grounds that
"an alert resolved", check *why* it resolved — patch, dependency removal, or
dismissal are three different states, and only the first justifies removing the
ignore (here it was removal from *one* manifest while two others still carry
0.13.0, so the ignore stays). The four-state sweep (open/fixed/dismissed/
auto_dismissed) is the only query that distinguishes them; `state=all` silently
returns nothing.

## 2026-11-26 — "path exists" is not "path is a file", and a YAML fix without a gate case is not a fix

`docs/architecture/context.yaml` listed `plans/adr/` among `key_files` entries
for months. Nothing flagged it because the gate asked `Path.exists()` — true for
a directory — even though the invariant every *other* check in that validator
depends on was "a readable file". Two lessons: (1) an existence check accepts
every shape you did not name, so a path check meant for files has to say
`is_file()` and name the offender; (2) fixing the entry alone would have been a
typo fix that the next copy of the artifact could undo — the durable repair is
the negative fixture case plus a reverted-subject run that proves the case can
go red (`.exists()` → case 8b reports `expected rc 1, got 0`). A directory in a
file list is cheap to spot by eye and expensive to keep spotting: make the gate
carry the invariant, not the reviewer.

## 2026-11-26 — a report that prints a total and then slices its own list is a lying report

`scripts/coverage-report.sh inventory` printed `names present in more than one
file: 12` and listed ten rows, because the loop ended in
`sorted(shared.items())[:10]`. Nobody had to be wrong for the drift to persist:
the count was derived, the listing was capped, and both lived three lines apart
in the same function. Two lessons: (1) when a report prints a count *and* the
items, a cap on one side is a defect, not a display convenience — either print
all items or say `showing 10 of 12`; the fixture now asserts the two agree, and a
neutered copy with the slice restored exits 1, so the case can actually fail;
(2) a shared *test name* is a lead, never a duplicate — the 12 leads split into
3 same-body duplicates, 8 different subjects that collide on a generic display
name (`try_new_rejects_zero_and_oversized_dimensions` for two different
projectors) and 1 facade copy. Disposition by reading bodies, then make the name
identify the subject: a rename costs one line and removes the lead permanently,
while an allowlist of "accepted duplicates" is a second artifact to keep true.
The facade case is worth its own rule: a backward-compat wrapper should assert
*delegation* (bit-equality with the owner), not re-derive the owner's property
thresholds — otherwise the wrapper test can stay green while the wrapper drops a
method's argument order.

## 2026-11-26 — `--all-features` proves the most permissive config works, not the default one

`csm-chaos` is `#![cfg_attr(not(feature = "std"), no_std)]` with `default = []`,
so the configuration it advertises to no-std consumers is the one no gate ever
compiles: clippy runs `--all-targets --all-features`, the test stages run
`--all-features`, and the per-crate CI job does the same. `std` is a *feature* of
this crate, so `--all-features` turns it on and the std prelude answers `vec!` —
`voronoi_lsh`'s tests called `vec!` for the entire life of the feature and no run
was ever red (#1084). Two lessons: (1) when a crate has a `no_std`/reduced default,
"all tests pass" under `--all-features` says nothing about that default; add an
explicit `--no-default-features --features <experimental set>` build, and put it
next to the all-features stage so the contrast is visible; (2) prefer the qualified
path at the call site (`alloc::vec![…]`, `alloc::format!(…)`) over importing the
macro — the import is precisely the line a later cleanup deletes, and the error
then returns only in the configuration nobody runs. A compile check is also a
cheap gate: its neuter test is the compiler's own error, so it needs no fixture.

## 2026-11-27 — a bundle that verifies is not a bundle that restores (and patch-id is the only "landed" sensor under squash merges)

Housekeeping a git working copy produced two reusable checks. (1) `git bundle verify` only
proves that the receiving repo has the *prerequisites*; it cannot see that the bundle omitted
history. `git bundle create --all` on this **shallow** clone printed "The bundle records a
complete history", and the very next restore into a fresh `git init` failed with
`did not send all necessary objects` / `Failed to traverse parents of commit 15b1f767`.
Archive by copying `.git` (55 MB here) or by `git clone --mirror`, and verify by extracting
and counting refs and objects — never by reading `verify`'s output; run
`git rev-parse --is-shallow-repository` before trusting any bundle-based backup.
(2) In a squash-merging repo there is no cheap "is this branch landed?" answer, and both
obvious ones are wrong: `merge-base --is-ancestor` is false for every squash-merged branch,
and `git diff main...branch | git apply --reverse --check` failed for 52 of 53 candidates
because `main` had moved since the merge. What works is
`git show <commit> --format= | git patch-id --stable`, compared against the patch-ids of
`git rev-list main --no-merges | git diff-tree --stdin -p | git patch-id --stable`: a
single-commit squash keeps its patch-id. Read a *match* as proof of containment and a
*mismatch* as no information at all — a rebased-then-squashed branch
(`fix/security-quinn-udp-0538`, landed as `11ce127d`, 0 of 2 commits matching) is
indistinguishable from unlanded work. So delete on proof, keep on silence, and archive
everything before either.

## 2026-11-27 — a claimed verification list is read for what it omits

#1089's body listed six fixture suites passing plus "commit made with `--no-verify`: the sandbox has
no network, so all hook-covered checks above were run directly". Required `lint` was red anyway, and
the cause was the one check that sentence skipped: `scripts/validate-skill-format.sh` exits 1 on a
`SKILL.md` at 253 lines against a 250 cap. Two transferable rules. (1) The 250-line skill cap is a
*CI* gate, not a style preference — `scripts/validate-skill-format.sh` runs inside `validate.sh`,
which is what the `lint` job executes, so a docs-only overrun blocks a PR exactly like a compile
error. (2) A `--no-verify` commit is an unverified commit: enumerate the hooks it skipped and run the
non-cargo stages of `scripts/validate.sh` yourself, because "all hook-covered checks were run
directly" is a claim about a set the author chose, and the failing member is precisely the one such a
sentence tends to omit. Same family as citing a baseline nobody measured: the list is evidence of
what was checked, and its silences are evidence of nothing.


## 2026-11-27 — fixing a roast on someone else's branch: add a commit, don't rewrite

Three small habits made #1089's fix round reviewable instead of destructive. (1) **Append, never rebuild** —
the author's commit stays and the fix lands as a second one, so the diff of the fix is the roast's own
checklist and a reviewer can see which demand each hunk answers; rewriting would have erased the context
that made the verdict legible. (2) **A LOC-cap trim is the moment to re-read the prose being moved** — the
section that had to leave `release-management/SKILL.md` to get under 250 lines still claimed "`release.yml`
creates the patch tag", a sentence the same PR had just falsified, so the trim became the fix. Cutting for
size and editing for truth are the same pass when the text is already under review. (3) **A superseded ADR
needs both ends**: a new decision file with its registry row *and* a pointer in the old one, or a reader who
lands in ADR-0042 learns the retired trigger as current. The parity checker only proves the row and the file
exist — it cannot tell whether the old document now lies, which is the half a human has to do.

## 2026-11-27 — when a required linter is the thing that is wrong

`lint` was red on one line: `unexpected key "queue" for "concurrency" section`. The tempting fix is to delete
`queue: max`, which passes everything and quietly drops a documented platform behaviour. The tell that this is
the wrong move is that the key is in the *published* workflow schema — `queue: max` is not a typo, it is a
feature actionlint has not caught up with (rhysd/actionlint#654/#657, open at v1.7.12). Verify a linter
finding against the schema or the docs before editing the code it complains about. Then the suppression has
to earn its narrowness: one anchored message, the upstream issue cited in the comment, and a negative control
in the fixture (a `queu: max` typo in the same section must still exit 1). "Do not blind the scanner" is not
an argument against every `-ignore`; it is an argument against an `-ignore` nobody can falsify.

## 2026-11-28 — a sequencing rule you override is a risk you accept in writing

The roast said #1089 should land *after* #1070's first green `publish-crates.yml` dispatch, because the PR
rewrites the trigger that produces that observation. It merged first anyway, on the owner's call, because the
precondition was blocked in a place no code can reach (crates.io trusted-publisher UI config). The lesson is
not "the rule was wrong" — it is that the record has to change when the order does: the roast file, the GOAP
`action_last_completed` note and `progress/PROGRESS.md` now all three say the rewrite landed before the
observation, so the first release failure under the new trigger gets attributed to the trigger change instead
of reading as a fresh mystery. A sequencing exception that is only in someone's memory is indistinguishable
from nobody having thought about it.

## 2026-11-29 — read the 400 before designing around the human

The crates.io publish had been "blocked on nine owner UI edits" for two weeks. The 400 said exactly what
was wrong and it was not a missing config: `Expected workflow filenames: release.yml` (x9) — the configs
existed and named a file, and the job was in a different one. When a gate names the expected value, diff it
against what your code sends before deciding who has to act. The split itself was correct when it was made
(ADR-0104 moved the job because `workflow_run` tokens are refused); what went stale was the *reason*, and
the fix was to notice the reason had expired in ADR-0106 and move the job back — one file, versus nine UI
edits in a console with no API. Privilege-shaped blockers deserve a second look after any trigger change.

## 2026-11-29 — a green CI cannot see a lockfile, and a commit message can be wrong about `main`

Two commits, one green head, and the unreliable part was not the code. `Cargo.lock` grew 1204 lines
(196 version bumps, 13 added packages) with no manifest change, and the next commit explained the
resulting `.d.ts` churn as pre-existing on `main` — while `main` pinned the older `wasm-bindgen` and
its `wasm` job was green two hours before that claim was written. Test a "pre-existing" claim against
the baseline *ref*, not the diff: `git show origin/main:Cargo.lock | grep -A2 'name = "wasm-bindgen"'`
plus the baseline run's job list settles it in one command, and both were green. When the churn is not
needed by the fix, re-create rather than rebase: the new branch keeps `main`'s dependency set exactly
and the refresh becomes its own decidable PR. A wrong rationale is a defect even when every required
context passes, because the next reader inherits the explanation, not the CI log.

## 2026-11-30 — a sensor nobody can fire is not a sensor

ADR-0107's justification was "an untagged dispatch of `release.yml` proves the configs". The first
dispatch proved the sentence false: `validate` refused because its CI/Pre-Release-Gate preflight ran
on dry runs too, and that gate is `workflow_run`-triggered on `main` only — so the check could never
pass off `main`, and the proof was structurally unreachable until after the merge it was supposed to
justify. A preflight that protects a publish must be exempt where nothing is published; that is the
same rule the tag assertions next to it already followed. Three dispatches later the real answer
appeared (`Retrieved token successfully`), which cost ~20 minutes each but was the only way to learn
it. When you add a proof mechanism, fire it once before claiming it works, and record the run id — the
first two attempts are the evidence that the mechanism needed fixing, not noise around it.

Two operational facts worth keeping: `gh pr merge` can answer "the base branch policy prohibits the
merge" for a PR whose required contexts are green (`PUT /pulls/{n}/merge` merged it immediately), and
`Build CLI (macos-*)` can be cancelled after 15 minutes with `steps: []` — a runner that never picked
the job up, which `gh pr checks` renders as `fail` while the job's own conclusion is `cancelled`. Check
the ruleset's required contexts before treating either as a real refusal.

## 2026-12-02 — a verifier that shells out is only as good as its checkout

`verify-release` had been red-by-construction since #1001: it probed crates.io through
`scripts/crates-io-index-path.sh`, a repository script, but the job never checked the repository out.
The probe printed "No such file or directory", built an empty URL, and every crate read Missing. The
replay fixture could not see it because it runs the step body with its cwd at the repo root — the exact
environment the job lacks. Replay fixtures must not assume the job's workspace matches the developer's;
a structural assertion (checkout present, ordered before the probe) with a self-control is the layer
that catches wiring. The control that localised it in run 46923906323: the publish job probed the same
helper successfully at 16:32, the verifier failed at 16:35.

## 2026-12-02 — an unpinned gate is a moving target

`flake.nix` has no committed `flake.lock` and resolves FlakeHub channels. Between two runs on the same
commit, the devShell moved from clippy 1.99.1 to 1.100.0, and the required `lint` context went from
green to red on a diff that touched no Rust: `redundant_clone` fired, then cargo's now-stable manifest
lints fired after that was fixed, then the wasm-glue deps surfaced one at a time. Treat a green lint as
evidence for that head only. When a new stable lint lands, delete the dead weight
(coding-standards §6) instead of allowing the class — and remember `unused_dependencies` is per target:
wasm-only deps belong under the wasm32 target table, not deleted.

## 2026-12-02 — cancellation hides the artifact; a budget names it

The original failure was a `cancelled` job: 13 registry probes x 8 attempts x 245 s of backoff against a
20-minute cap, with summaries written only per probe, so nothing was reported. A client-side timeout
plus an internal deadline under the job timeout converted the same defect into rows naming all nine
crates. The budget did not fix the verifier — it made the verifier's failure legible, which is what
pointed at the missing checkout.

## 2026-12-03 — a tag can exist while the gate says no

The auto-release `ship` job created tag `v0.4.1` and dispatched `release.yml`, whose `validate` refused
because the Pre-Release Gate for the tagged commit was `completed/failure`: `pr-drain-check` had seen an
open PR (the bookkeeping PR still in flight), and `gate-summary` failed with it. The tag is not the
release — the gate is re-checked at dispatch time, and the recovery is to drain PRs, rerun the gate's
failed jobs for that SHA, then re-dispatch the same tag. Deleting or re-creating the tag was
unnecessary. The first attempt also showed the macOS runner flake again: main CI on the release commit
was red only because `Build CLI (macos-arm64)` was cancelled; `gh run rerun --failed` cleared it and the
gate then saw a green CI.

## 2026-12-04 — a PR that closes its issue still owes the queue retirement

#1114 did the engineering right and the bookkeeping never happened: the merged head red the
required `lint` context because `plans/ACTIONS.md` still queued an action whose `github_issue` was
closed. The reconciliation gate caught it exactly as designed — the lesson is process, not detection.
When a change closes a tracked issue, the same PR must remove the queue entry and set
`action_last_completed` (exactly once) plus `queued_actions_count`; a follow-up commit cannot make
the merged head green again, only the next one.

The second defect was environmental: a workflow job that runs `gh` without a checkout and without
`GH_REPO` never reaches the API — gh falls back to git-remote detection and dies on `failed to run
git` in the runner's bare workspace. `GH_REPO: ${{ github.repository }}` is the one-line cure for
checkout-less gh automation.

## 2026-12-07 — a gate that is green on the PR can be red on the merge commit

The GOAP queue gate reads the GitHub tracker, so its verdict depends on an issue state the PR head
cannot show: `plans/ACTIONS.md` carrying an `in_progress` action whose `github_issue` is closed was
green on every push (#1121 open) and would have been STALE the moment `Fixes #1121` closed it — the
#1114 failure, one week later, in the same file. A PR that closes an issue must retire its queue entry
and set `action_last_completed` in the same diff; "the bookkeeping goes in the follow-up" is a statement
about the next merge, not this one. The cheap check is to read the gate's own conditions and ask which
input the merge changes.

The second lesson is about dry runs: a wrapper whose `--apply` gate is correct can still write. Creating
the rescue directory before the CLI passes left an empty sibling of the repo behind on a run that
reported "nothing to reclaim" — a verdict with a side effect. Create output paths inside the acting
branch, and pin both halves in the fixture at a path the fixture owns (a dated real rescue directory can
hold a real pack, so never `rm -rf` it to reset a test).

## 2026-12-07 (later) — writing the rule down is not applying it

The morning's lesson ("a PR that closes its issue must retire the queue entry in the same diff") was
recorded, distilled into the skill, and then broken by the next PR in this same session: #1127 queued
`cover_main_head_ci_runs` with `github_issue: 1126` and carried `Fixes #1126`, so the tracker flipped
the gate's only tracker-dependent check from green to STALE at the moment of merge. Detection worked;
process failed. The mechanical cure is ordering, not discipline: write the completion block (action
removed, effect flag, `action_last_completed`, `queued_actions_count`) in the *same commit* that adds
the queue entry, so there is nothing left for a follow-up to forget. If a PR legitimately needs both a
live entry and a merge, its body must not say `Fixes #<id>` — that single line is what closes the issue
the gate reads.

## 2026-12-08 — a red gate's verdict can be flipped by someone else

The GOAP queue gate reads the GitHub tracker, so any actor can flip it: #1125 was
closed as completed by the owner between #1131's merge and the next push, and the
in-progress entry that had been green on that same PR head was suddenly STALE on
`main`'s merge head. Three occurrences in two days (two self-inflicted via `Fixes
#<id>`, one external) is enough to stop treating retirement as a follow-up habit:
retire the entry as the *last* edit before a merge, and re-read the tracker — not just
`git diff` — after any issue closes. The check is one command,
`scripts/check-goap-queue-issues.sh`, run against the merged tree.

The second lesson is about reading sweep artifacts. `mutants.out/timeout.txt` says
"timeout"; it does not say "hang". The per-mutant log does: a log that ends
`*** result: Timeout` before any `running N tests` line is a build timeout, and the
issue's plan had been written against the summary line. Classify from the logs.

## 2026-12-08 — a workaround is a finding, not a step you remember

Today produced three workarounds that each looked like a one-off: a manual `sync-docs.sh`
commit on an automation-owned branch (v0.5.0 needed the SECURITY.md row), a hand-reordered
CHANGELOG (the derive put `[0.5.0]` below `[0.4.1]`), and a tag deleted and re-created
because its gate could never pass. Each hid a defect in `release-derive.sh`, and each was
found only because the release refused to ship. The standing rule is now AGENTS rule 14:
leave no warning, failing check or known defect behind — fix it, file it with a measured
transcript, or state why it is out of scope, in the same session. `prepare` now drives
`sync-docs.sh`, `seed_changelog` inserts above the newest version heading, and both have
fixtures (#1134, #1133). The npm-registry drift `verify-version-sync.sh` prints while a
release is unpublished is the one allowed transient, and it expires on publish.
## 2026-12-08 (later) — a skill page is an interface: execute it, don't proofread it

Following `skill-memory-internal` as written on the shipped binary produced three failures at once:
`probe "load merge overwrite policy"` exits 1 (`probe` takes a concept id — text recall is `query`),
`inject <id> --metadata …` stores `VectorSource::Random` (the documented write has no `-t`), and the
page's "Quick Validation" asserted only that two commands *succeeded*, which is why none of it was
noticed: the writes did succeed, they were just unreachable by meaning. Measured — the topically exact
concept scored `0.004` for the phrase describing it, next to a text-encoded `0.600`. Then the trap
inside the trap: hybrid `query` scored `0.300` for *both* a text-encoded and a random-vector concept,
because the keyword half matches the metadata; only `query --semantic-only` asks the vector, which is
where `0.242` vs `0.012` separated. Two rules fell out. First: a page that tells the next session how
to drive a tool is code, so `scripts/test-skill-memory-doc.sh` now runs every fenced `bash` block
against a temp database and requires a semantic query to reach what the page wrote — prose that reads
correctly is exactly what a review cannot catch. Second: when a skill says "verify", the verification
has to name the property. "Both commands succeed" passes on memory that cannot be recalled; "the write
is visible to `--semantic-only` at N× the random-vector baseline" cannot.

## 2026-12-08 (night) — "found 0 problems" is a per-commit line, not a range verdict

`npx commitlint --from <base> --to HEAD --verbose` prints one block per commit and a
`✔ found 0 problems` line for each one that passes, so a `tail` of the output — or an
`rc` read from a pipeline whose last element succeeded — reports green while an earlier
commit fails. Two mitigations, both cheap: grep the output for `✖` instead of trusting
the tail, and run the range check *after* the last commit that changes the range (the
pre-commit hook never sees a commit message, so `docs(plans): …` sailed through the hook
and failed CI on `scope-enum`, `plans` not being a declared scope). The same shape
applies to any per-item linter: a summary line at the bottom summarises the *last item*.

## 2026-12-11 — A differential audit answers "is the index right?" cheaply

`Bm25Index` keeps postings, the document vector, the id map, and `total_length`
consistent across removals by swapping the last document into the freed slot and
rewriting every posting index that pointed at it. Reading that code cannot prove
it correct; a from-scratch reference scorer over 400 randomized add/remove/re-add
steps can, and it runs in milliseconds with a fixed seed.

Two things the audit taught, neither a product bug:

- **Ties are not order.** The index breaks equal scores by storage slot, so a
  reference that breaks them by insertion order disagrees on the *sequence* of
  equal-scored documents. Comparing by (id, score) with an epsilon keeps the
  audit honest; comparing positions would have failed on a correct index.
- **Assertions need the empty case.** `avg_doc_length()` is 0.0 for an empty
  index, while `tokens / 0` is NaN, so the naive expectation failed on a clean
  state. An audit assertion is code too: it needs its own boundary case.

The pass is the deliverable: `bm25/tests_differential.rs` now fails if a future
removal change mis-attributes a term frequency to the swapped document — a bug
that would score plausibly and rank wrongly, which is exactly the class a
hand-written test misses.

## 2026-12-11 — A doc comment is a contract, and this one was wrong

`hybrid::merge_results` documents "Duplicate IDs are merged by taking the maximum
combined score" and implements "sum of the two weighted, normalized scores". The
behaviour is right — fusion exists to reward agreement, and `max` would erase it —
so the doc was the defect: the next maintainer to read it has a coin-flip choice
between "fix the code" and "fix the comment", and one of those silently changes
ranking.

The exact-score test already pinned `0.6 * 1.0 + 0.4 * 1.0 = 1.0`; it now also
asserts that the combined score exceeds `max(weight)` explicitly, so a change to
`max` fails a test whose name says why rather than only shifting a float.

## 2026-12-11 — A failed command must not have written anything

`csm update <id> --vector-from-text X --metadata not-json` printed "invalid
metadata JSON" and exited 5. The database had the new vector and a new version:
the command applied its first half and then validated the second. Exit code and
durable state disagreed, and no test looked at what a *failing* command leaves
behind.

The rule generalises past this command: **validate every field of a request
before applying any of it**, and make a multi-field path one durable mutation
instead of two calls that happen to run in sequence. The version row was the
sharpest detector — it published the half-applied state as history, and the
same split showed a second symptom (two versions per combined update) that no
green test could see.

Worth keeping too: the defect came from dogfooding the CLI against a copy of the
skill-memory database, not from reading code. Grepping for arithmetic underflow
(`top_k - 1`, `len() - 1`) found only defended sites; the real bug was a caller
ordering two writes around a fallible parse.


## 2026-12-14 — A silent fallback is worse than an error the caller can act on

`FrameworkBuilder::with_namespace` "handled" an invalid namespace by logging a warning and
keeping the previous selection. In a library that reads as defensive; behind a CLI whose
default is `_default` it means `delete --force --namespace <over-long> <id>` removes the
record from **another** namespace and exits 0. Nothing in the command's output distinguishes
it from the intended deletion.

The rule: **validate a caller-supplied selector before it can be defaulted, and never fall
back to a different value than the one requested.** Store what was asked for, validate it at
the last point before I/O (`build()`), and let the funnel refuse with the code that maps to
"validation" so a script can see it. The existing `set_namespace` had already made that
choice back in #347; the builder path simply never got it, which is why the acceptance test
here is "the same input both ways".

Second, cheaper rule from #1141: a wrapper that prints what it is about to do must derive
that sentence from the decision, not from the default. The old script printed "dry run by
default" while `--apply` rode through `--extra` to both child invocations — the message was
true about the *variable* and false about the *run*. Any passthrough that can carry a
destructive flag turns a gate into decoration; make the passthrough an allowlist and assert
the child is never invoked on refusal.


## 2026-12-14 — The lint gate runs *before* the push, and the hook stages nothing for you

Two avoidable red `commitlint` contexts in one session, both from writing a commit message
without running the gate that reads it:

- `fix(hygiene):` — a real scope for the work, but absent from `scope-enum`, so both the
  commit range and the squash subject failed.
- `docs(llms):` — a scope invented for one doc commit, which failed the same way and cost a
  PR re-creation (`AGENTS.md` rule 10: re-create, do not force-push a pushed head).

The rule is one command: **`npx commitlint --from origin/main --to HEAD --verbose` before the
push, and `printf '%s\n' "$TITLE" | npx commitlint` for the squash subject**, which is linted
separately. A scope that is not in `commitlint.config.cjs` is not a scope; adding one is a
config change with its own justification, not a way to unblock a headline. Use an existing
scope (`harness`, `docs`, `build`, `ci`) instead, and when the title genuinely needs a new
domain, add the scope in the *same* PR with a comment saying what it covers.

Second, cheaper rule: the pre-commit hook regenerates `llms.txt`/`llms-full.txt` **after** the
index is staged, so a generated file only lands if it is added explicitly. A commit that adds
a source module therefore leaves `scripts/check-llms-sync.sh` red until the regenerated file
is committed — check `git status` after the hook, not before.

Third: a script's first doc line is catalogued in `scripts/SCRIPT_CATALOG.md`, so editing that
line is a two-file change. `scripts/validate.sh` says which gate refused; the job named
"LOC gate" in CI runs the whole gate, so a failure there is never about LOC.


## 2026-12-15 — A test in the root crate does not kill a mutant in `crates/*`

PR #1157 went red on `mutation-test` alone (union 6 caught / 6 missed / 1 unviable = 50% < 85%)
while all eight shards were green: a shard never enforces the threshold, the aggregator does.

- **Where the test lives decides whether the gate sees it.** The fast profile runs
  `cargo test --package=<owner> --lib` per mutated package, so a mutant in
  `crates/csm-persistence/src/persistence_clear.rs` is only killed by a lib test *inside*
  `csm-persistence`. The root-crate tests that proved the behaviour end to end
  (`src/framework_namespace_delete_tests.rs`) were invisible to it; moving code into a new
  file also puts every moved line in the diff, so `clear_namespace` and `clear_all` became
  mutants too. Fix: `persistence_clear_tests.rs`, wired with `#[path]` like its siblings —
  4 of 4 caught.
- **`--exclude "src/x.rs"` is root-relative, not a filename match.** The WASM-stub exclude
  `src/persistence_wasm.rs` predated the crate split and matched nothing: `-p csm-persistence
  --list` still printed 98 mutants from the file; `**/src/persistence_wasm.rs` prints none.
  The two stub mutants of the new `clear_namespace_counted` scored MISSED, and with them the
  gate would have read 10/12 = 83.3% even after the real tests were added. When a file moves
  into `crates/`, grep `scripts/mutation_test.sh` for its old path.
- **Reproduce the score before pushing:** `cargo mutants -p <pkgs> --in-diff <(git diff
  origin/main) --cargo-arg=--lib --list` with the script's excludes shows the denominator in
  seconds; drop `--list` for the verdict. The CI log only prints the union totals, and the
  shard artifacts that name each MISSED mutant sit on a host the session may not reach.

- **An arithmetic mutant is a test-design signal, not a test gap.** Two rounds of the mutation
  gate (#1160 at 12/15, #1161 at 17/38) came down to counters that existed only to choose a log
  line: `dropped_edges += 1` … `if dropped_edges > 0` and `if removed > 0 { invalidate }`. No
  test can observe "the warning was suppressed" or "a clear of an already-empty cache was
  skipped", so each comparison and each `+=` was an unkillable mutant. Fix the shape: warn per
  skipped item with the ids that identify it, and clear unconditionally when a clear is cheap.
  Before writing a counter, ask which assertion could distinguish its values.
- **The lint job's toolchain is newer than the pinned one.** `rust-toolchain.toml` pins 1.88,
  but the CI `lint` job lints with 1.100, so `collapsible_if` on a nested `if`/`if let` passed
  locally and reddened the job. Install the CI toolchain and lint with it before pushing:
  `rustup toolchain install 1.100.0 --component clippy` then
  `cargo +1.100.0 clippy --workspace --all-targets --all-features --exclude csm-duckdb -- -D
  warnings`. `cargo fmt` agrees across the two, clippy does not.
- **A PR title is linted from the event payload, not from the PR.** `gh pr edit --title` does
  not re-run `ci.yml`, so a retitle leaves the old red `Validate PR title (squash subject)`
  check in place until the branch moves; push a commit (the mandatory pre-merge rebase does
  this anyway) or expect the red to outlive the fix. Editing the title also means the *commit*
  subject and the PR title must both satisfy `scope-enum` — they are linted separately.
- **A test-only commit still invalidates `llms-full.txt`.** Adding `framework_snapshot_tests.rs`
  changed the generated tree listing and reddened `lint` even though no public item moved; run
  `scripts/gen-llms-txt.sh` (`scripts/check-llms-sync.sh` to verify) in the same commit that
  adds a source file, tests included.
- **The all-features clippy needs `ort-sys`'s prebuilt ONNX Runtime, and rustls cannot fetch
  it through the sandbox proxy.** `cargo clippy --all-targets --all-features` panics in
  `ort-sys` with `invalid peer certificate: UnknownIssuer`. The crate caches its download under
  `~/.cache/ort.pyke.io/dfbin/<target>/<sha256>/onnxruntime`; fetching the tarball with the
  system `curl` (which trusts the proxy CA) and extracting it there — hash verified against
  `dist.txt` — makes the hook's own command pass, so no hook had to be skipped. `openssl-sys`
  needs the same treatment: `OPENSSL_INCLUDE_DIR=/usr/include/node OPENSSL_LIB_DIR=<dir with
  libssl.so/libcrypto.so symlinks> OPENSSL_NO_PKG_CONFIG=1`.
- **A dead `repo:` pin is a whole-config failure, not a one-hook failure.** `pre-commit` builds
  every environment it needs before it runs anything, so one 404 upstream
  (`shellcheck-contrib/shellcheck-precommit`) made `pre-commit install` + commit impossible on a
  clean clone; `SKIP=<hook>` cannot help because the failure is at environment construction.
  Reproduce by pointing `pre-commit run --config <old-file>` at the previous config — the exit
  code (3) and the `repository ... not found` line are the evidence, and a rewrite needs that
  measurement rather than the issue's word for it.
- **Prefer the repository's own gate over a re-pin when the pin is a supply chain.**
  `koalaman/shellcheck-precommit` exists but is a `language: docker_image` hook, so repointing
  would trade a 404 for "Docker required to commit" on every host. Delegating to
  `scripts/run-shellcheck-optional.sh` reuses the gate `validate.sh` runs (same
  `--severity=error`, same opt-in env var, clean skip when the binary is missing) and keeps the
  hook id `shellcheck` for `SKIP=shellcheck`.
- **Prove a delegated hook's argv, don't assume it.** `pre-commit` appends the selected filenames
  after `entry`, so `entry: bash scripts/run-shellcheck-optional.sh` with `types: [shell]`
  reaches the gate as `--severity=error <files>` — measured with a stub `shellcheck` on `PATH`
  under `pre-commit run -v`. It also means the old `args: ["--severity=warning"]` had to go:
  appending it after the gate's own flag is ambiguous, and the repo standard is `error`.
- **A diff between two artifacts is meaningless unless the artifacts record their own context (2026-12-17, #1165):** `benchmarks/` could run a dataset and print metrics but not answer "did this get better?", and the obvious answer — diff two `results.jsonl` files — compares two different experiments: the rows keep rankings and scores but **no gold labels**, and `top_k`/mode/abstain threshold lived only in `report.md` prose. Both escape hatches are lies: rescoring against today's dataset measures a dataset the run never saw, and trusting the prose is a claim that decays. Write the context into the artifact (`run.json`: dataset digest, gold-label digest, task mix, `top_k`, mode, abstain threshold, scorer version, revision) and **gate before you diff** — an incomparable pair yields `INCONCLUSIVE` with each reason named and no deltas at all, exit `1`, never `0`. Reproducibility is then a measurement, not a promise: two frozen runs on `test-small` produced a byte-identical `run.json`, and `--top-k 3` produced `retrieval top_k differs: baseline=10 candidate=3`.
- **`grep` the scope of a "all files ≤ N lines" gate before quoting the invariant (2026-12-17, #1165):** the LOC pre-check walks `src crates`, so `benchmarks/src/memory_adapter.rs` has sat at 631 lines with the gate permanently green — the written invariant and the enforced one had drifted and nothing failed. Splitting my own 662-line `compare.rs` was still right (and `benchmarks/AGENTS.md` says so), but the pre-existing violation is a finding to record, not a number to trust.
- **A proposed threshold must survive the data it claims to separate (2026-12-17, #1171):** the issue proposed a `~0.1` semantic floor because "0.1 separates every real hit from every noise hit" — re-measuring on two databases showed a correct hit at `0.0963` sitting beside an unrelated one at `0.0816`, and a correct paraphrase (`0.0541`) **below** an unrelated same-domain hit (`0.0566`). The bands interleave, so the floor would have shipped false negatives with a number attached, and the tool would have reported "no match" for concepts it can reach. When a score is a **ranking** of a noisy quantity, an absolute cut is only valid inside a measured gap: here the only empty band was `0.1084..0.1354`, and it separates *shared wording* from everything else, not truth from noise. Report the ambiguity (a `low confidence` line, with the score and the floor) instead of filtering it away, and keep the filter the caller's choice.
- **A gate that parses a stream must own everything that appears on it (2026-12-17, #1171):** `test-skill-memory-doc.sh` captured a query with `2>&1` into a `.json` file and then ran `json.load` on it, so the new advisory notice on stderr turned a correct `0.108` into `JSONDecodeError: Expecting value: line 1 column 1` — the fixture failed on the first run after a change that was working exactly as designed. Redirect stderr to its own file when stdout is a document you will parse, and make the writer of the diagnostic the one that states where it goes (here: stderr, never stdout, or the JSON array stops parsing).
- **Two copies that pass every gate are still a defect waiting for the third edit (2026-12-17, ADR-0110):** `src/bin/csm.rs` and `crates/csm-cli/src/main.rs` were the same 247/250-line program — a full `diff` returned a file-level `allow` and one rustfmt difference — with all 30 subcommand arms, the database-path ladder and the exit-code mapping duplicated. Nothing failed, because nothing compared them: drift arrives with the next subcommand, wired into one file and forgotten in the other. The tell is an `#![allow(...)]` that exists in one copy only (here `unwrap_used`/`expect_used`/`panic`, needed because that copy lived in a bin whose lints differ) — a copy working around its location instead of sharing it. Move the shared code to the library and leave shims; 497 lines became 266 in one place.
- **A duplicate target name is an ambiguity in every invocation, and the tool does not shout (2026-12-17, ADR-0110):** two workspace packages both build `csm`, so `cargo build --bin csm` selects both, prints `output filename collision` twice, and leaves `target/debug/csm` as whichever finished last — which is the binary every doc in this repo tells the next session to trust. Measured: 2 warnings unqualified, 0 with `-p chaotic_semantic_memory`. The rule ("always `-p`") is worth nothing as prose, so `validate.sh` greps `scripts/` and `.github/workflows/` and fails on the unqualified form; the guard skips comment lines by pattern and tolerates `grep`'s exit 1 under `set -e`, both of which its first draft got wrong.
- **`touch` on a path that does not exist creates it, and cargo believes it (2026-12-17):** probing the bin collision with `touch src/main.rs` created an empty `src/main.rs`, which cargo auto-discovers as an implicit bin target named after the package; the next build died with `E0601: main function not found in crate chaotic_semantic_memory` in a crate whose real bin is `src/bin/csm.rs`. `git status --short` caught it before the commit. Reach for `touch` on existing files only, and read untracked entries in `git status` as findings.

## 2026-12-18 — #1175 CLI dispatcher

Moving binary logic into a library changes which mutations CI scores. Check the union
and each shard's missed.txt even when all shard jobs pass. Run 50284350579 caught 0/14.
- **A gate whose threshold admits nothing is not a gate (2026-12-18):** `run-shellcheck-optional.sh` ran `shellcheck --severity=error` while every finding in this repository is a `warning` — measured 0 at `error` versus 15 at `warning` over the same file set. Enabling it therefore proved nothing, and a real `SC2046` sat in the agent-mirror generator while the repo's own bar said "passes with no warnings". Before trusting a quality gate, run it against a known-bad subject and count what it reports: a zero from a threshold you never calibrated is indistinguishable from a clean tree. The second half is the fixture: it covered the disabled and not-installed paths only, so the threshold was unpinned — a stub that answers *by severity* turns the flag itself into the asserted contract.
- **A lint warning can be a silent behaviour bug, and the fix needs the call site, not the line (2026-12-20):** `propagate-version.sh` assigned `local replacement="$3"` and never used it — `SC2034`, "unused variable", the kind of finding a sweep deletes. But the one caller that passes a third argument passes `"g"`, so the function's `sed -i "$pattern"` had been running a *global* substitution non-globally: proven on a line with two occurrences, where the second stayed at the old version. Read who *calls* a function before deleting its unused parameter; the warning named the symptom (`$3` unused) and the call site named the fix (it was a sed flag, not a replacement).
- **`readonly X` before the assignment aborts the script, and `set -e` makes it a one-line death (2026-12-20):** the standard fix for `readonly X="$(cmd)"` (`SC2155`, masking the command's exit status) is to split it — but the split has an order. `readonly SCRIPT_DIR` marks the name read-only while it is still unset, so the following `SCRIPT_DIR="$(…)"` fails with `line 25: SCRIPT_DIR: readonly variable` and exits 1 under `set -e`. Assign first, then `readonly`. Caught only because the script was *run* after the edit; the diff read as an improvement either way.
- **`2>&1 > file` silences stdout, not stderr — the order is the whole semantics (2026-12-20):** `$CSM inject … 2>&1 > /dev/null` sends stderr to the original stdout (the terminal) and only then redirects stdout, so it is exactly `> /dev/null` with a prefix that claims otherwise. Two of the 14 warnings were this, and the honest fix was deleting the `2>&1` rather than reordering it into `> /dev/null 2>&1`, which would have silently changed what the operator sees on failure.
- **`footer-leading-blank` is about the trailer block, not the body (2026-12-20):** commitlint warned on a message whose body ended `Generated by Mistral Vibe.` on the next line immediately followed by `Co-Authored-By: …`. The rule is not "a body line must not start with `Word: value`" — it is that the *footer block* (the trailers commitlint finds at the end) needs a blank line before it, and `Generated by Mistral Vibe.` is body text directly above the trailer. Put one empty line between the prose and `Co-Authored-By:`; the warning is metadata-only and commitlint still exits 0, which is why it survives a green gate.

## 2026-12-21 — a success line describes an action, not the one you meant

- **A tool that redirects its own default keeps printing success (2026-12-21, #1184):** `csm inject`
  without `--database` wrote to `.git/memory-index/csm.db` and printed `✓ concept injected`, so
  three writes that a session believed it had made were invisible to the database every later
  session reads. Nothing failed and nothing warned, because nothing did fail: the command performed
  *an* action successfully. Read the help text for the default a flag overrides before trusting an
  exit code, and verify the artefact where the workflow expects it, not merely that it exists
  somewhere. This is the third instance of the same shape here, after `inject` without `-t`
  storing a random vector and `--severity=error` admitting nothing: the tool's own success line is
  a claim about itself, never about your intent.
- **Counting string matches is not counting commands (2026-12-21, #1184):** my PR body said the page
  passed `--database` on "all ten commands" after `grep -c -- '--database'` returned 10; one match
  was prose (`check CSM_MEMORY_DB and --database`), so the honest number is nine. A count is only
  evidence of what was counted: match command lines (`^csm `), read the hits, and state the
  distinction, or the number is an inflated zero of the same family as a threshold nobody calibrated.
- **`gh pr create` can outrun its own branch (2026-12-21):** `git push -q -u origin <branch>` followed
  immediately by `gh pr create` aborted with *"you must first push the current branch to a remote,
  or use the --head flag"* even though `git ls-remote` showed the branch already on the remote; the
  upstream was resolvable a moment later and the retry created the PR. Pass
  `--head <owner>:<branch>` to make PR creation independent of local upstream state.

## 2026-12-22 — the diff is three lines; the audit is the whole lockfile

- **A dependency selector can hide a major hop, and the probe that settles it is "restore it and
  re-resolve" (2026-12-22, #1178):** `chore(deps): bump tracing 0.1.44 → 0.1.45` also moved
  `tracing-attributes 0.1.31 → 0.1.32` and that package's `syn 2.0.119 → 3.0.10` — a semver-major
  transitive hop inside a patch-level bot PR, exactly the shape the `/fuzz` dependabot ecosystem
  ignores for direct dependencies. Required or churn is a measurement, not a reading: restore
  `syn 2.0.119` and run `cargo metadata --locked --offline --manifest-path fuzz/Cargo.toml`; cargo
  answered `the lock file … needs to be updated but --locked was passed`, so `^3` is a real
  requirement of `tracing-attributes 0.1.32`. The *same* command on #1179's four `windows-sys`
  re-pins resolved cleanly (failing only on the offline download of the new crate), which is what
  makes the pair a control rather than two guesses: one probe that can answer "no" is worth more
  than two that agree with the story the title already told.
- **A lockfile hunk can re-pin packages the title never mentions, and a downgrade is the tell
  (2026-12-22, #1179):** `tracing-subscriber 0.3.23 → 0.3.24` arrived with `windows-sys 0.61.2 →
  0.52.0/0.59.0` for `errno`, `nu-ansi-term`, `rustix` and `tempfile`. Nothing about a
  tracing-subscriber bump requires downgrading four Windows-only selectors; the merged diff should
  carry the bump only. Impact was nil on every target this repo builds (the fuzz workspace is
  built on `ubuntu-latest`), which is precisely why it survives every gate: noise that cannot fail
  a check still costs the reviewer an audit. Read the whole `Cargo.lock` delta, not the package the
  title names.
- **`**/Cargo.lock` is a shared build input, so a two-line lock bump pays the full matrix
  (2026-12-22):** `crates/csm-ci-selection/src/policy.rs` lists `**/Cargo.lock` in
  `SHARED_BUILD_INPUTS`, so all 34 jobs run for a `fuzz/`-only lockfile change — deliberately
  (issue #992: over-running costs minutes, a skipped gate costs a regression). Measured on #1180:
  `test` 12:03:33 → 12:28:47 (25m14s) and `Build CLI (linux-x64)` 1m31s, for a diff of two lines
  in a workspace no CLI job compiles. Budget half an hour per dependabot merge, and do not read the
  matrix as evidence the lockfile needed all of it.
- **A required context can sit pending long after its work is done, and "pending" is not "failing"
  (2026-12-22, #1180):** `test` finished `Run tests: completed success` and stayed `IN_PROGRESS`
  inside `Post Cache cargo` for the remaining minutes of its 25-minute job, while `Build CLI
  (macos-x64)` sat `QUEUED` from 12:28:48 and was **`CANCELLED` at ~12:57 with `steps: []`** — 28
  minutes of runner acquisition that never completed, the flake #1113/#1114 already documents, and
  the run's conclusion is `failure` even though 33 of 34 jobs are green. `ci-auto-retry` covers PR
  heads in this repository and fired at `12:57:10` (run 51063164706) to rerun the failed job, so
  the correct move is to wait for the retry rather than to red the lockfile. Read `gh run view
  --json jobs` per-job `steps` before calling a job stuck, and never merge on a partial read to
  save the wait: the run's wall clock is dominated by tails that have nothing to do with the
  tested code.

## 2026-12-22 — a workspace boundary is a manifest fact, not a path fact

- **A recursive glob cannot see a `[workspace]` boundary, so it over-selects (2026-12-22, #1187):**
  `fuzz/Cargo.toml` declares its own `[workspace]` and `fuzz/` is not a root member, yet
  `**/Cargo.lock` in `SHARED_BUILD_INPUTS` matched `fuzz/Cargo.lock`, so a two-line bot bump selected
  34-41 check runs (five `Build CLI` builds, `miri`, nine `Test Workspace Crates`, `test` at 25m14s)
  and none of them could compile or observe the fuzz workspace. The conservative direction is right
  for a *shared* input and wrong for a *separate* one: check the manifest that declares the
  boundary before widening a path rule, and keep the exclusion narrow enough that a job's own claim
  still matches (`SEPARATE_WORKSPACE_PATHS` vetoes shared inputs only — the `fuzz` job keeps `fuzz/**`).
- **A selector's cost shows up as wall clock, not as a failing check (2026-12-22, #1187):** nothing was
  red in the 34-job matrix; it was *correct* and 40 minutes long, twice per PR plus a `main` rerun
  after each merge. Triage the matrix against the diff it is testing — one job could observe the
  change, 33 could not — and treat a `policy.rs` glob as code whose blast radius is runner hours.
- **`scope-enum` is checked before the push, not after the red (2026-12-22, #1188):** `ci(selection): …`
  reads like the obvious scope for a change to `crates/csm-ci-selection`, and commitlint answered
  `scope must be one of [...]` on the PR's first head — `selection` is not in
  `commitlint.config.cjs`'s enum, `ci` is. The rubric already said to check the enum; what made it
  easy to skip is that the *crate* name is a plausible scope and the local `git commit` hook never
  runs commitlint. Run `npx commitlint --from origin/main --to HEAD` before the push (it takes
  seconds and caught the same message locally), or add the scope to the enum deliberately — a
  scopeless `ci: …` is valid, and renaming the scope afterwards costs a forced push.

## 2026-12-24 — step labels that lie, and a lookup that returns nothing

- **A `lint` step called "LOC gate" runs the entire validate suite (2026-12-24, #1190):**
  `.github/workflows/ci.yml:841-850` names the step `LOC gate` and its `run:` is
  `nix develop --command scripts/run-with-libs.sh bash scripts/validate.sh` — the full gate, clippy and
  tests included. A `lint` job sitting 31 minutes in that step is healthy, and the label says nothing
  about cost. Read the step's `run:` before diagnosing a job from its step name; I nearly cancelled a
  green job on the strength of the name.
- **`gh run list --commit <sha>` can return nothing for a head that has runs (2026-12-24):** two valid
  PR heads (`2a76a8b5`, `c30bd867`) returned an empty list and a `gh run view` built from that empty id
  failed with `HTTP 404 … /actions/runs/`. `gh run list --branch <branch>` found both immediately.
  An empty commit lookup is a query shape, not evidence of a missing run — confirm with the branch or
  the PR's check links before concluding anything.
- **`ci-auto-retry` is a one-shot by design, so a second macOS flake is a human's job (2026-12-24,
  #1189):** attempts 1-3 of `51138003759` each lost `Build CLI (macos-x64)` to runner acquisition
  (`steps: []`, cancelled at ~15 or ~28 minutes) while every code job was green; attempt 4 passed with
  no change. Measured over 12 main push runs: 3 of 11 red, all of them this flake. Red `main` blocks
  every `workflow_run` consumer, so the rerun is not cosmetic — and "re-run before writing a fix" stays
  the correct first move for a red that names a job that never started.

## 2026-12-25 — a green fuzz run that never fuzzed, and a gate that cannot see its own steps

- **`|| true` on a diff makes "the base is missing" indistinguishable from "nothing changed" (2026-12-25,
  #1195):** `fuzz.yml` checked out the default depth-1 clone and selected targets with
  `git diff --name-only origin/main...HEAD || true`. In a shallow clone the diff fails, the fallback turns
  the empty string into "No fuzz targets changed, skipping", and the job is green having executed nothing —
  and the same empty selection came out of a manifest/lockfile-only change, which touches no target file but
  changes what every target compiles. Selection must distinguish three states (range resolved / range
  unresolvable / resolved-and-empty) and only the third may be a skip; unresolvable and "a dependency input
  changed" fall back to the full list. A deleted target is the opposite trap: its diff is non-empty and the
  correct selection *is* empty, so discriminate on the target list (absent from `cargo fuzz list` **and** its
  source gone = removed) rather than on "some path changed".
- **A nested `bash -c` re-adds the fail-open the outer shell was written to prevent (2026-12-25, #1195):** the
  scheduled job wrapped its loop in `bash -c '...'` with no strict handling, so a failed `cargo fuzz list`
  left `targets` empty and the shell still exited 0 — replacing discovery with `false` in the same
  assignment-and-loop returned 0 too. The outer step's `set -euo pipefail` never applied: `bash -c` is a new
  interpreter with its own options. Grep every `bash -c` in a workflow for the flags it does *not* inherit.
- **`timeout` 124 after a run that compiles is not a completed fuzz run (2026-12-25, #1195):** `cargo fuzz run`
  builds before it fuzzes, so an outer `timeout 30`/`timeout 300` could be spent entirely on compilation:
  libFuzzer never started and the kill was reported as "completed its run", which is green with zero
  executions. Build each target first (untimed), give the watchdog headroom over libFuzzer's
  `-max_total_time`, and treat 124/137 as incomplete. `timeout` returns 124 even when the child handles the
  signal and exits 0, so 124 is a reliable "the watchdog fired", not a verdict about the target.
- **Workflow shell needs a script to have a sensor (2026-12-25, #1195):** `.github/workflows/*.yml` is outside
  both the Rust test targets and the `--lib` mutation profile, so inline step shell is untested by
  construction. The three defects above were all invisible locally by shape. Moving selection and the run loop
  into `scripts/fuzz-run.sh` also bought the fixture's stubs: discovery failure, empty discovery, a build
  slower than the budget, a watchdog kill, a crash and a bounded success are each one `STUB_*` variable away
  (61 cases, seconds to run), where replaying them through the workflow was not possible at all.

## 2026-12-26 — a decision's premise is evidence too, and it was wrong

- **Re-derive the safety net an issue says already exists (2026-12-26, #1189):** the issue justified moving
  the macOS CLI builds off the merge path by arguing that "macOS-specific breakage is already covered by the
  macOS *test* job and by `Test csm-core-lib (arm64)`". `grep -n macos .github/workflows/` returns only the
  two `build-cli-cross` matrix entries, and `Test csm-core-lib (arm64)` is `runs-on: ubuntu-24.04-arm` —
  Linux/NEON, not macOS. There is no macOS test job: after the move the nightly *build* is the only macOS
  compile signal. An issue is a measurement of a symptom, never proof about the rest of the pipeline; grep the
  compensating coverage it cites before the diff depends on it, and write the corrected fact into the docs so
  the next session does not trust the summary either.
- **A flake is only cheap to move where nothing gates on it (2026-12-26, #1189):** the same job that could
  redden `main` and block every `workflow_run` consumer is harmless on a schedule, because no ruleset context
  and no `needs:` depends on it — a lost runner there costs one red nightly and the next tick is the retry.
  Check the dependency direction before deciding a job "cannot just move": `auto-release.yml`'s
  `prepare`/`ship` and the required contexts are what made the per-push position expensive.
- **Retiring a trigger scope leaves a retry script alive for its other scope (2026-12-26, #1189):** with the
  macOS jobs gone from `ci.yml`, `ci-auto-retry-macos.sh` can never qualify a `main` push run again, but the
  script is not dead — #1115 had already widened it to in-repo PR heads, which still produce the cancelled
  job. Deleting the workflow would have dropped that; keeping it costs nothing and keeps the one-shot guard's
  fixture green. When you remove the subject of a guard, enumerate the *other* inputs it was widened to
  serve before removing the guard.
- **A hook is red for every rule it knows, not the rule the issue tabulated (2026-12-26, #1197):** the issue
  measured MD013 on six files and concluded "wrap `ci.yml`, exempt the records". The same binary reported 8911
  findings across 27 rules and 51 long YAML lines across 7 workflows, so the recommended option would have
  left the hook red for six files and every structural rule. Reproduce the reported command, then run the tool
  over the whole tree before sizing the fix: an issue's table is a sample of the symptom, never the scope.
- **`markdownlint --fix` is an instrument with a safety class (2026-12-26, #1197):** on prose it rewrote
  `#1078's` to `# 1078's` (MD018 cannot tell an issue reference at column 1 from an `#heading`), `src/** or`
  to `src/**or` (MD038), `$ csm watch` to `csm watch` (MD014) and re-indented the bare YAML in `GOAP_STATE.md`.
  Run the autofixer with the rules that reinterpret text disabled, then prove the pass content-neutral by
  comparing each file to `HEAD` with all whitespace stripped — a check that caught all four.
- **Three call sites for one lint is how a gate drifts (2026-12-26, #1197):** the hook carried
  `--ignore node_modules --ignore target` inline, `validate.sh` built its own file list with `find`, and
  `quality-gates.sh` preferred `markdownlint-cli2` — three answers to "what does this repository lint". One
  wrapper script that owns the file set (and a fixture asserting the *set*, not just the exit code) is the fix;
  the hook can keep its pinned environment by overriding `entry` alone.
- **A formatter can push a file past a cap its own gate enforces (2026-12-26, #1197):** wrapping long lines
  took two `SKILL.md` files from 249/246 to 274/280 against `validate-skill-format.sh`'s 250-line limit, and
  AGENTS.md from 100 to 217 against its own rule 2. Line-count budgets are a second constraint on any
  reformatting pass — run the LOC gates in the same pass, not after.
- **A formatter change breaks fixtures that assert a line *shape* (2026-12-26, #1197):** wrapping `release.yml` to 120
  columns turned `CRATES_PUBLISHED="a b c"` into `CRATES_PUBLISHED="a b c"` + `CRATES_PUBLISHED+="d e"`, and the
  verify-release fixture's `re.search(r'^CRATES_PUBLISHED="([^"]*)"')` then reported the crate sets as divergent — the
  set was identical, the *spelling* was not. Before reflowing a file, grep the fixtures and gates that read it for
  single-line regexes, and make them accumulate the continuation form rather than pinning the layout. Same family as
  the LOC caps: a reformat has second-order constraints in every consumer, not only in the linter.
- **A gate that only runs on `main` is the copy that drifts (2026-12-29, #1203):** the
  `wasm32` type-check was written four times. `ci.yml`'s wasm job and `scripts/validate.sh` were
  fixed to `-p csm-wasm` by #905 *with a comment explaining the tokio wasm gate*; `pre-release-gate.yml`,
  `pre-release-validate.sh` §6 and `release-manager.sh` kept their own copies and could never pass —
  measured on `main` = `6737a95`, gate run 52397489228: `-p chaotic_semantic_memory --features wasm`
  exits 101 on `E0433` (default features keep `cli`, so the native-only `csm` bin is built for wasm32),
  a bare `--features wasm` exits 101 on `Only features sync,macros,io-util,rt,time are supported on wasm`,
  and only `-p csm-wasm` exits 0. Two lessons: a fix that lands in the commands `main`'s own CI runs is
  unproven for the copies that only run at release time, so grep the invocation everywhere and move it
  into one owner rather than teaching each copy; and a red workflow whose *recorded* reason ("the drain
  check refusing") can be true while a second, unrelated job also fails is a red nobody reads — the
  gate's own job list, not the badge, is the evidence.

- **A merge can widen an exclusion without a conflict (2026-12-30, #1206):** `--exclude-re "run_import"` was
  exact on its branch; merging `main` added `run_import_preview`, which the same pattern silently dropped from
  mutation testing. Re-list mutants after merging a branch that carries exclusions.
