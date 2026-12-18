use crate::compare::{Comparison, Verdict};
use crate::types::{BenchmarkMetadata, CaseResult, RunMetadata, SummaryMetrics};
use anyhow::Result;
use std::{fs, path::Path};

pub fn write_summary(path: &Path, summary: &SummaryMetrics) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(summary)?)?;
    Ok(())
}

pub fn write_results_jsonl(path: &Path, results: &[CaseResult]) -> Result<()> {
    let mut out = String::new();
    for r in results {
        out.push_str(&serde_json::to_string(r)?);
        out.push('\n');
    }
    fs::write(path, out)?;
    Ok(())
}

pub fn write_markdown(
    path: &Path,
    summary: &SummaryMetrics,
    metadata: &BenchmarkMetadata,
    summary_path: &Path,
    results_path: &Path,
    run_path: &Path,
) -> Result<()> {
    let commit_line = metadata.commit_sha.as_deref().unwrap_or("(not available)");
    let reader_mode = if metadata.reader_mode_enabled {
        "enabled"
    } else {
        "disabled"
    };

    let md = format!(
        "# Benchmark Report\n\n## Context\n\
- Dataset: `{}` (version {}, seed {}, sessions {})\n\
- Mode: {} (reader mode: {})\n\
- Retrieval top-k: {} | Abstain threshold: {:.2}\n\
- Commit: {}\n\
## Outputs\n\
- summary: `{}`\n\
- results: `{}`\n\
- context: `{}`\n\
## Metrics\n\
- Cases: {}\n\
- Recall@1: {:.4}\n\
- Recall@5: {:.4}\n\
- Recall@10: {:.4}\n\
- MRR: {:.4}\n\
- NDCG@10: {:.4}\n\
- Association Success: {:.4}\n\
- Multi-session Recall: {:.4}\n\
- Session Isolation: {:.4}\n\
- Abstain precision: {:.4}\n\
- Abstain recall: {:.4}\n\
- Ingest ms: {}\n\
- p50 latency ms: {}\n\
- p50 latency µs: {}\n\
- p95 latency ms: {}\n\
- p99 latency ms: {}\n\
- Storage bytes: {}\n\
- Peak memory bytes: {}\n\
- Prompt tokens: {}\n\
- Completion tokens: {}\n",
        metadata.dataset_dir,
        metadata.dataset_version,
        metadata.dataset_seed,
        metadata.dataset_session_count,
        metadata.mode,
        reader_mode,
        metadata.top_k,
        metadata.abstain_threshold,
        commit_line,
        summary_path.display(),
        results_path.display(),
        run_path.display(),
        summary.cases,
        summary.recall_at_1,
        summary.recall_at_5,
        summary.recall_at_10,
        summary.mrr,
        summary.ndcg_at_10,
        summary.association_success_rate,
        summary.multisession_recall,
        summary.session_isolation,
        summary.abstain_precision,
        summary.abstain_recall,
        summary.ingest_ms,
        summary.p50_latency_ms,
        summary.p50_latency_us,
        summary.p95_latency_ms,
        summary.p99_latency_ms,
        summary.storage_bytes,
        summary.peak_memory_bytes,
        summary.prompt_tokens,
        summary.completion_tokens
    );

    fs::write(path, md)?;
    Ok(())
}

/// Write the machine-readable run context (ADR-0108). No timestamp: a frozen-input re-run
/// must produce a byte-identical file.
pub fn write_run_metadata(path: &Path, metadata: &RunMetadata) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(metadata)?)?;
    Ok(())
}

/// Write the comparison as compact JSON: one line, so two artifacts diff in a terminal.
pub fn write_compare_json(path: &Path, comparison: &Comparison) -> Result<()> {
    fs::write(path, serde_json::to_vec(comparison)?)?;
    Ok(())
}

fn metric_row(name: &str, m: &crate::compare::MetricDelta) -> String {
    format!(
        "| {name} | {:.4} | {:.4} | {:+.4} | {} | {} | {} |",
        m.baseline, m.candidate, m.delta, m.improved, m.regressed, m.unchanged
    )
}

/// Write the comparison as Markdown. Descriptive only: raw values, no leaderboard framing,
/// timing kept out of the verdict (benchmarks/AGENTS.md, ADR-0108).
pub fn write_compare_markdown(path: &Path, c: &Comparison) -> Result<()> {
    fn side(title: &str, s: &crate::compare::SideFacts) -> String {
        format!(
            "- {title}: `{}` (cases {}, dataset {}, top_k {}, mode {}, scorer v{}, revision {})",
            s.dir,
            s.cases,
            s.dataset_version.as_deref().unwrap_or("?"),
            s.top_k.map_or_else(|| "?".to_string(), |v| v.to_string()),
            s.mode.as_deref().unwrap_or("?"),
            s.scorer_version
                .map_or_else(|| "?".to_string(), |v| v.to_string()),
            s.source_revision.as_deref().unwrap_or("(not recorded)")
        )
    }

    let verdict = match c.verdict {
        Verdict::Comparable => "comparable",
        Verdict::Inconclusive => "INCONCLUSIVE",
    };
    let mut md = String::new();
    md.push_str("# Benchmark Comparison\n\n## Verdict\n");
    md.push_str(&format!("- Verdict: {verdict}\n"));
    md.push_str(&side("Baseline", &c.baseline));
    md.push('\n');
    md.push_str(&side("Candidate", &c.candidate));
    md.push('\n');
    md.push_str(&format!(
        "- Paired cases: {} | excluded: {} duplicate, {} missing in candidate, {} missing in baseline, {} label mismatch\n",
        c.exclusions.paired,
        c.exclusions.duplicate_keys,
        c.exclusions.missing_in_candidate,
        c.exclusions.missing_in_baseline,
        c.exclusions.label_mismatch
    ));

    if !c.reasons.is_empty() {
        md.push_str("\n## Why this comparison is not a verdict\n");
        for reason in &c.reasons {
            md.push_str(&format!("- {reason}\n"));
        }
    }

    if let Some(q) = &c.quality {
        md.push_str("\n## Retrieval quality (non-abstain pairs only)\n");
        md.push_str(
            "| Metric | Baseline | Candidate | Delta | Improved | Regressed | Unchanged |\n",
        );
        md.push_str("|---|---|---|---|---|---|---|\n");
        md.push_str(&metric_row("Recall@1", &q.recall_at_1));
        md.push('\n');
        md.push_str(&metric_row("Recall@5", &q.recall_at_5));
        md.push('\n');
        md.push_str(&metric_row("Recall@10", &q.recall_at_10));
        md.push('\n');
        md.push_str(&metric_row("MRR", &q.reciprocal_rank));
        md.push('\n');
        md.push_str(&metric_row("NDCG@10", &q.ndcg_at_10));
        md.push('\n');
        md.push_str(&format!(
            "- Evidence: {} case(s) gained ids, {} lost ids; {} distinct id(s) gained, {} lost\n",
            q.cases_with_gained_evidence,
            q.cases_with_lost_evidence,
            q.gained_evidence_ids,
            q.lost_evidence_ids
        ));
    }

    if let Some(a) = &c.abstention {
        md.push_str("\n## Abstention (reported apart from retrieval)\n");
        md.push_str(&format!(
            "- Should abstain: {} case(s)\n- Correct in both: {}\n- Correct then answered: {}\n- Answered then abstained: {}\n- False abstain then answered: {}\n- False abstain in both: {}\n",
            a.should_abstain_cases,
            a.correct_to_correct,
            a.correct_to_answered,
            a.answered_to_abstained,
            a.false_abstain_to_answered,
            a.still_false_abstain
        ));
    }

    if !c.per_task.is_empty() {
        md.push_str("\n## Per task (recall@5)\n");
        md.push_str("| Task | Cases | Baseline | Candidate | Delta |\n|---|---|---|---|---|\n");
        for task in &c.per_task {
            md.push_str(&format!(
                "| {} | {} | {:.4} | {:.4} | {:+.4} |\n",
                task.task_type,
                task.paired_cases,
                task.recall_at_5.baseline,
                task.recall_at_5.candidate,
                task.recall_at_5.delta
            ));
        }
    }

    if !c.worst_losses.is_empty() {
        md.push_str("\n## Worst losses (recall@5)\n");
        md.push_str(
            "| Case | Baseline | Candidate | Delta | Lost | Gained |\n|---|---|---|---|---|---|\n",
        );
        for loss in &c.worst_losses {
            md.push_str(&format!(
                "| `{}` | {:.4} | {:.4} | {:+.4} | {} | {} |\n",
                loss.case,
                loss.recall_at_5_baseline,
                loss.recall_at_5_candidate,
                loss.delta,
                loss.lost_evidence.join(", "),
                loss.gained_evidence.join(", ")
            ));
        }
    }

    md.push_str("\n## Timing (machine-dependent, not part of the verdict)\n");
    md.push_str(&format!(
        "- p50 latency us: {} (delta {})\n- p95 latency ms: {} (delta {})\n- {}\n",
        c.timing
            .p50_latency_us
            .map_or_else(|| "?".to_string(), |v| v.to_string()),
        c.timing
            .p50_latency_us_delta
            .map_or_else(|| "?".to_string(), |v| v.to_string()),
        c.timing
            .p95_latency_ms
            .map_or_else(|| "?".to_string(), |v| v.to_string()),
        c.timing
            .p95_latency_ms_delta
            .map_or_else(|| "?".to_string(), |v| v.to_string()),
        c.timing.note
    ));

    md.push_str("\n## Thresholds\n");
    md.push_str(&format!("- {}\n", c.threshold.detail));
    md.push_str("\n## Inputs\n- `compare.json` (machine-readable)\n- each run's `run.json` and `results.jsonl`\n");
    fs::write(path, md)?;
    Ok(())
}
