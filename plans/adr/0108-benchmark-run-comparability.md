# ADR-0108: Benchmark Runs Are Compared Offline, Only on Shared Inputs and Scoring Semantics

## Status

Accepted (2026-12-17). Adds a required `run.json` output to every benchmark run and an offline
`compare` mode. `benchmarks/AGENTS.md` requires an ADR for any change to the report format, and
this changes what a run records.

## Context

`benchmarks/` already writes `summary.json`, `results.jsonl` and `report.md`. Comparing two runs
is done by eye or by a throwaway script, and the artifacts do not carry enough context to make
the comparison honest:

- **`results.jsonl` has no gold labels.** `CaseResult` (`benchmarks/src/types.rs`) carries the
  *computed* metrics (`recall_at_1/5/10`, `reciprocal_rank`, `ndcg_at_10`) and the retained
  ranking, but not `gold_evidence_ids` and not `should_abstain` — those live only in the dataset's
  `queries.jsonl`.
- **The run's configuration is prose.** `BenchmarkMetadata` (dataset version/seed, mode, `top_k`,
  abstain threshold, commit SHA) is rendered into `report.md` by `report.rs` and never serialised,
  so `summary.json` is a bare `SummaryMetrics`.
- **The mean hides the loss.** Recall means are computed over non-abstain gold cases
  (`metrics.rs::aggregate`), so a change that trades one case up and one down preserves the mean
  and reports nothing.

Two runs can therefore be compared only when they share inputs and scoring semantics, and the
only way to know that is to record it. A comparison that silently rescales or recomputes two
different graders' numbers is worse than no comparison: it produces a verdict nobody can
reproduce.

## Decision

1. **Every run writes `run.json`** next to the existing outputs: schema version, dataset facts
   (version, seed, session count, sessions digest), gold-label facts (digest, case count, abstain
   count, task mix), configuration (`mode`, `top_k`, `abstain_threshold`, reader on/off), scorer
   version, adapter identity, and the source revision when one can be resolved. It carries **no
   timestamp**: the file must be a pure function of inputs and configuration, so a frozen-input
   re-run produces a byte-identical file.
2. **Digests are difference detectors, not commitments.** FNV-1a 64-bit over the semantic content:
   the `sessions.jsonl` bytes for the dataset, and for gold labels the parsed tuples
   `(query_id, sorted unique gold ids, should_abstain)` in file order — so a whitespace-only edit to
   `queries.jsonl` cannot invalidate a comparison, while a changed label does.
3. **Comparability is a gate, not a warning.** `benchmarks compare` refuses to emit quality deltas
   unless dataset digest, gold digest, `top_k`, `mode` and scorer version all match. A mismatch
   yields `INCONCLUSIVE` with every reason named.
4. **No rescoring.** Recomputing both sides' metrics under one grader needs the gold labels, which
   `results.jsonl` does not have. A scorer-version mismatch is therefore `INCONCLUSIVE` — never a
   silent rescore, never a "close enough".
5. **Pairing is exact and losses are itemised.** Cases pair on `(task_type, session_id, query_id)`.
   Duplicate keys and one-sided rows are excluded **and counted with a reason**, never dropped
   silently. Retrieval-quality means cover non-abstain cases only, matching `metrics::aggregate`,
   so a correctly abstained case is never a retrieval miss; abstention transitions are reported as
   their own bucket.
6. **Timing is reported, never judged.** Latency and memory deltas are printed in a separate section
   labelled machine-dependent; they never contribute to the quality verdict. No numeric threshold is
   applied on the tool's own authority: descriptive deltas are always emitted, and a failure
   threshold exists only when the caller declares one on the command line.

## Consequences

- `report.rs` gains one writer; `runner.rs` gains one call. The existing three outputs keep their
  shapes, so `scheck`-style consumers of `summary.json`/`results.jsonl` are unaffected.
- A run recorded before this ADR has no `run.json`: comparing it returns `INCONCLUSIVE` with
  "no run.json — re-run it", which is the honest answer rather than a guess from `report.md`.
- Every future change to metric semantics must bump `scorer::VERSION`, otherwise a comparison will
  treat two different graders as equal. That is a deliberate single point of friction.
- Exit codes: `0` comparable, `1` inconclusive or caller-declared threshold violated, `2` an input
  could not be read. A refusal is never exit 0.

## Alternatives rejected

- **Read the numbers out of `report.md`.** Prose, no schema, and it records context for a human, not
  for a program. Its numbers would be re-parsed forever.
- **Recompute both graders from `results.jsonl`.** Impossible without gold labels, and importing
  them from the dataset at compare time would silently compare a run against a *current* dataset
  that its own run never saw.
- **Store the gold labels in `results.jsonl`.** Doubles the artifact size to serve a rare operation,
  and turns the results file into a copy of the dataset that can drift from it.
- **Let the comparator apply a tolerance automatically.** A tolerance is a claim about acceptable
  degradation; applying one without being asked is expectation repair, which `benchmarks/AGENTS.md`
  rules out.
