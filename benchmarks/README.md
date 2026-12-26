# Chaotic Semantic Memory Benchmarks

This directory contains the `do-chaotic-semantic-memory-bench` crate, a reusable benchmark suite for evaluating chaotic
semantic memory systems.

## Features

- **Deterministic seeded datasets**: Ensure reproducible results across runs.
- **Retrieval-first evaluation**: Focus on core memory performance without relying on expensive LLM calls.
- **Machine-readable outputs**: Results are saved in JSON, JSONL, and Markdown formats for easy tracking and comparison.
- **Low-cost and CI-friendly**: Designed to be run locally and in CI environments with minimal resource usage.

## Comparing two runs offline

Every run also writes `run.json` (ADR-0108): the dataset and gold-label digests, the task mix,
`top_k`, mode, scorer version and the source revision. `compare` reads that context and refuses
to diff two runs that are not comparable, instead of producing a number nobody can reproduce.

```bash
# 1. Two runs on frozen inputs (the dataset files are never modified).
cargo run --release -- --dataset-dir benchmarks/datasets/test-small --out-dir /tmp/run-baseline
cargo run --release -- --dataset-dir benchmarks/datasets/test-small --out-dir /tmp/run-candidate

# 2. Offline comparison: writes compare.json (compact) and compare.md into the candidate dir.
cargo run --release -- compare --baseline /tmp/run-baseline --candidate /tmp/run-candidate
```

Exit codes: `0` comparable, `1` inconclusive or a caller-declared bar crossed, `2` an input could
not be read. A refusal is never `0`.

What the comparison does and does not do:

- **It gates before it diffs.** A different dataset digest, gold-label digest, `top_k`, mode or
  scorer version yields `INCONCLUSIVE` with every reason named, and no quality deltas.
- **It never rescores.** Metrics are diffed as recorded; `results.jsonl` keeps rankings but not the
  gold labels, so recomputing them would mean comparing against a dataset the run never saw.
- **Retrieval quality covers non-abstain cases only**, matching `metrics::aggregate`, so a correct
  abstention is never a retrieval miss. Abstention transitions are reported in their own bucket.
- **Evidence movement is computed from the retained rankings**, so a ranking-only change with
  untouched metrics shows up as gained/lost ids beside a zero metric delta. That disagreement is
  the finding, not a bug.
- **Timing is reported, never judged.** Latency and memory are machine-dependent and excluded from
  the verdict.
- **No threshold is applied on the tool's own authority.** Deltas are descriptive; pass
  `--fail-on-recall-at-5-drop <x>` to declare a bar, and only then can a comparison fail.

## Structure

- `src/`: Benchmark source code.
- `configs/`: Configuration files for different benchmark modes.
- `datasets/`: Versioned datasets for evaluation.
- `results/`: Output directory for benchmark reports and results.

## Usage

To run the default retrieval-only benchmark:

```bash
cargo run --release -- --mode retrieval-only
```

For more options, use the `--help` flag:

```bash
cargo run -- --help
```

## Principles

See [AGENTS.md](./AGENTS.md) for detailed principles and rules governing this benchmark suite.
