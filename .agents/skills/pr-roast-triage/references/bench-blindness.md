# Blind benches and the MMR final-step short-circuit (2026-10-17, #909 / closed #891)

## The change under roast

`MmrReranker::rerank` (`crates/csm-retrieval/src/rerank.rs`) updates the
`max_sim_to_selected` cache after every selection. On the last iteration the
updated cache is never read again, so #909 guards the update with
`selected.len() + 1 < top_k` — the loop's own continuation condition, evaluated
for the post-push length (`selected.push` sits *after* the update block). The
saving is `N - k` `cosine_similarity` calls: for `N = 500, k = 10` that is 490
of the 4945 pairwise-update sims (9.9 %) and 490 of the 5445 total sims (9.0 %).

## Why the existing bench cannot see it

- `benches/rerank_benchmark.rs:19` — `score: 1.0 - (i as f32 / n as f32)` gives
  candidate 0 a prefill score of exactly `1.0`.
- `crates/csm-retrieval/src/rerank.rs:57` — `rerank` returns early when
  `self.lambda >= 1.0 || candidates.first().is_some_and(|c| c.score >= 0.99)`,
  so the selection loop (and the changed lines) never run.
- Marker proof, in a scratch worktree (`eprintln!` behind `CSM_MMR_TRACE`,
  wrapped in `std::sync::Once` so each branch prints at most once per process):
  - filter `mmr_rerank/|mmr_rerank_pure/` (all six existing ids) → `fast_path`
    only;
  - filter `mmr_rerank_slow/` with prefilled `score = 0.9 - i/10_000` →
    `slow_path`.
- So `mmr_rerank/top10_from_500` — the id #891 cited for
  "60.24 → 56.47 µs (~6.2 % speedup)" — times the fast path. Those numbers are
  not attributable to the diff. Two control legs on that id, with the diff in
  place, read −3.5 % (p = 0.38) then +10.2 % (p = 0.01, "regressed"): noise with
  no repeatable sign, on code the diff does not touch.

## Making it measurable

Reparameterize the prefill so the loop runs (a PR adding this for real should
either change `make_candidates` or add the group):

```rust
// candidate 0 must stay below 0.99 or the fast path swallows the loop
let candidates: Vec<RerankCandidate> = make_candidates(size)
    .into_iter()
    .enumerate()
    .map(|(i, mut cand)| {
        cand.score = 0.9 - (i as f32 / 10_000.0);
        cand
    })
    .collect();
```

Size the per-unit cost with a `top_k = 1` variant: the scoring loop and the
single selection are unchanged, but the whole update pass becomes dead work, so
the delta is `N - 1` sims — roughly 5× the relative signal of `N = 500, k = 10`.

## Measured legs

Criterion, `taskset -c 2`, `--warm-up-time 1 --measurement-time 4 --sample-size 40`,
legs alternating `A --save-baseline` / `B --baseline` so each compared pair flips
order. Host: the `canonical.json` reference CPU (`Intel i5-8350U`), while a
foreign `cargo-nextest` build held ~7 `rustc` processes (load 5–9).

| bench | leg 1 | leg 2 | leg 3 | leg 4 |
|---|---|---|---|---|
| `mmr_rerank_slow_k1/top1_from_500` | −34.6 % (p 0.00) | +79.5 % base-vs-head (p 0.00) | −36.9 % (p 0.00) | +46.5 % base-vs-head (p 0.00) |
| `mmr_rerank_slow/top10_from_500` | −8.8 % (p 0.00) | +41.5 % base-vs-head (p 0.00) | −17.3 % (p 0.00) | +4.9 % (p 0.42) |

Leg 4 of the `k = 10` set is contaminated — both variants read ~1.0–1.1 ms
(≈ 2.4× the clean legs), and p = 0.42 — so it is named and excluded rather than
averaged in. `top_k = 1` medians: base 85.7 / 95.3 / 86.1 / 88.8 µs vs head
55.6 / 51.8 / 54.7 / 54.4 µs (≈ 40 % faster), implying ≈ 64 ns per in-workload
sim (`(86 − 54) µs / 499`) and therefore ≈ 31 µs of saving at `k = 10` against
410–460 µs baselines. The clean `k = 10` legs read −8.8 % / −17.3 % (criterion)
with per-leg mean ratios −9.3 % / −12.9 % / −13.9 %, the same order.

## Correctness pin (measured, not argued)

Mutating the guard to `selected.len() + 2 < top_k` — the stale-cache direction
that also skips the `i = k-1` update — makes `cargo test -p csm-retrieval --lib`
fail, 2 of 58: `rerank::tests::test_mmr_reranker` (`rerank_tests.rs:56`,
`results[1].id`) and
`rerank::tests::test_mmr_lambda_zero_score_is_negative_after_first_selection`
(`:193`). Control run with the guard restored (markers still compiled in):
58 passed / 0 failed. The framework pipeline test (`framework_rerank_tests.rs:60`)
does *not* catch it: `probe_with_rerankers` (`src/framework_rerank.rs:55`) passes
`actual_initial_k = initial_top_k.max(final_top_k)` to `rerank` and truncates to
`final_top_k` afterwards, so a changed 3rd pick is discarded — only the
crate-level unit tests observe the k-th selection. Equivalent mutants (skip
nothing, always skip) are unobservable by construction, so the mutation gate can
never *score* this optimization; only a benchmark can.

## Third cause: a flat corpus (2026-10-19, closed #917)

#917 added, before the score-accumulation loop in `Bm25Index::search`
(`crates/csm-retrieval/src/bm25.rs:280`):

```rust
if query_weights.len() > 1 {
    query_weights.sort_unstable_by_key(|(_, entries)| entries.len());
}
```

claimed to "warm CPU L1/L2 data caches". The guard fires on every bm25 benchmark in the
repo, so a reachability check passes — and the sort still reorders nothing, because each
corpus feeds it **equal keys**:

| benchmark | query | postings |
|---|---|---|
| `benches/benchmark.rs:711-719` `bm25_search/search_{100,1000,10000}_docs` | `["memory","semantic"]` | every doc is indexed with all four tokens ⇒ both lists = `doc_count` |
| `benches/bm25_benchmark.rs:19-29` `bm25_search_1000/10000/100000` | `["hello","rust","bm25"]` | doc `i` gets token `j` iff `(i+j)%2==0` ⇒ every token in exactly half the docs (500/1 000) |
| `bench_bm25_search_selective_100000` | two vocab terms | term index `(7i+13j) mod 1000`, `gcd(13,1000)=1` ⇒ exactly 2 000 postings per term |

`sort_unstable` compares with `<`, so equal keys never swap: the measured path executes a
no-op and the claim is invisible rather than slow. The general form of the trap is that
**reachability is checked at the call site while blindness lives in the data**, so for any
ordering, partitioning, short-circuit or dedup claim the check is: read the corpus
generator and compute the key distribution. `select_nth_unstable_by` claims have the same
shape — a corpus of distinct scores hides the tie path entirely.

The adversarial-fair test: build the input the claim needs (20 000 docs, postings
20 000 / 2 000 / 200, query supplied in descending length order so the sort must reverse
it) and measure that. #917 came out **+8 % slower** there — see
`references/codegen-and-measured-claims.md` for the interleaved two-binary protocol that
established it, and for why the first single pair pointed the other way.

Parity, tested and **not** a finding: `f32` accumulation order changes
(`DOC_SCORES_BUFFER: RefCell<Vec<f32>>`, `bm25.rs:41`) and `touched_indices` push order
feeds `select_nth_unstable_by` + `sort_unstable_by` (`bm25.rs:342-361`), which looks like a
guaranteed tie-break change. On a corpus built to expose it (`alpha` 2 000 / `beta` 2 000 /
`gamma` 1 000, `top_k = 5` inside 1 000 exactly-tied docs) both arms returned
`doc_0, doc_2, doc_4, doc_6, doc_8` with identical `to_bits()`, and the skewed corpus gave
`1084339543` in both. Write the objection only after measuring it, and record the
non-finding so the next reviewer does not re-raise it.

## Fourth cause: the dispatch arm (2026-11-01, #977)

The three causes above are all about the *input*: wrong arguments, a prefilled fast-path
score, or a corpus whose keys never reorder. This one is about the *host*: a diff that
changes several `cfg`/feature arms of one dispatcher, measured through a benchmark that can
only enter one of them.

#977 rewrote five kernels in `crates/csm-core-lib/src/hyperdim_simd.rs` —
`and_simd_avx2`, `bind_simd_avx2`, `bind_simd_x86`, `and_simd_neon`, `bind_simd_neon` — and
cited `hvec_bind` (`benches/benchmark.rs:87`), which is `a.bind(black_box(&other))`:

- `hyperdim.rs:268` — `is_x86_feature_detected!("avx2")` → `bind_simd_avx2`;
- `hyperdim.rs:272/280` — otherwise → `bind_simd_x86`;
- aarch64 → `bind_simd_neon`.

On any AVX2 host — every CI runner and every `canonical.json` reference CPU — the benchmark
enters `bind_simd_avx2` and **cannot** reach `bind_simd_x86`. No corpus or query shape
changes that, so the data-side checks in the sections above all pass while the diff
regresses the arm the evidence cannot see.

Disassembly of both arms (`rustc 1.88.0`, `-O -C codegen-units=1`, `#[no_mangle]
#[inline(never)]`, old and new linked into one binary) shows why the two arms move in
opposite directions:

```text
and_avx2_old / bind_avx2_old   call memset(0x500) then write all 1 280 B, then memcpy into sret
and_avx2_new / bind_avx2_new   no memset, then memcpy into sret        → −21.5 % / −22.7 %, 4/4
bind_x86_old                   call memset(0x500) then write straight into sret
bind_x86_new                   no memset, stack stores then memcpy(0x500) → +5.3 %, 0/4
```

The AVX2 arms already paid the `memcpy`; the x86 arm did not, so removing its `memset` and
adding a 1 280-byte copy back is a net loss. A variant that keeps initialization at the
destination (`MaybeUninit::<V>::uninit()` + `ptr::write` + `assume_init`) did not recover it
reliably either (−1.3 / +2.5 / −0.1 / +4.8 % against the PR form — no consistent sign).

Rule: **when a PR changes more than one arm of a dispatcher, enumerate the arms and
measure or disassemble each one.** Reading the call site proves the benchmark reaches *a*
changed line, not that it reaches the line that regressed. And when the arms differ
structurally — one keeps the return-slot store, another round-trips through a stack buffer —
the disassembly is what explains a sign split that the timings alone would read as noise.
