//! Offline comparison of two benchmark runs (ADR-0108).
//!
//! A comparison is only as honest as its inputs, so this module does three things in order:
//! it **loads** a run directory and notices a missing `run.json`; it **gates** on the facts that
//! make two runs comparable (dataset digest, gold-label digest, `top_k`, mode, scorer version);
//! and only then does it **pair** cases and diff them. When the gate fails it returns
//! `Inconclusive` with every reason named — it never rescales, rescored, or guesses.
//!
//! Two rules come straight from `metrics::aggregate` and `benchmarks/AGENTS.md`:
//! retrieval-quality means cover **non-abstain** pairs only, so a correctly abstained case can
//! never read as a retrieval miss; and latency is reported, never judged.

use crate::compare_diff::{
    abstention_delta, pair_cases, per_task_delta, quality_delta, threshold_report, timing_delta,
    worst_losses,
};
use crate::{
    report, types::task_type_name, types::CaseResult, types::RunMetadata, types::SummaryMetrics,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Schema version of a comparison artifact; bump when a field's meaning changes.
pub const SCHEMA: u32 = 1;

/// The file a run writes for the comparator (ADR-0108). Absent in runs recorded before it.
pub const RUN_JSON: &str = "run.json";
/// Raw per-case results.
pub const RESULTS_JSONL: &str = "results.jsonl";
/// Aggregate metrics, the source of the timing numbers.
pub const SUMMARY_JSON: &str = "summary.json";

/// How many itemised losses the artifact carries.
pub const WORST_LOSSES: usize = 10;

/// One loaded run directory.
#[derive(Debug, Clone)]
pub struct Run {
    pub dir: PathBuf,
    /// `None` when the run predates ADR-0108.
    pub metadata: Option<RunMetadata>,
    pub summary: Option<SummaryMetrics>,
    pub cases: Vec<CaseResult>,
}

impl Run {
    /// Load `results.jsonl`, plus `run.json`/`summary.json` when present.
    pub fn load(dir: &Path) -> Result<Self> {
        if !dir.is_dir() {
            bail!("{} is not a directory", dir.display());
        }
        let cases = load_results(&dir.join(RESULTS_JSONL))?;
        let metadata = load_metadata(&dir.join(RUN_JSON))?;
        let summary = load_summary(&dir.join(SUMMARY_JSON))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            metadata,
            summary,
            cases,
        })
    }
}

fn load_results(path: &Path) -> Result<Vec<CaseResult>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read {} (run the benchmark first)", path.display()))?;
    let mut cases = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let case = serde_json::from_str::<CaseResult>(line).with_context(|| {
            format!(
                "{} line {} is not a CaseResult (schema drift?)",
                path.display(),
                index + 1
            )
        })?;
        cases.push(case);
    }
    Ok(cases)
}

fn load_metadata(path: &Path) -> Result<Option<RunMetadata>> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let metadata = serde_json::from_str::<RunMetadata>(&text)
        .with_context(|| format!("{} is not a RunMetadata (schema drift?)", path.display()))?;
    Ok(Some(metadata))
}

fn load_summary(path: &Path) -> Result<Option<SummaryMetrics>> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(Some(
        serde_json::from_str::<SummaryMetrics>(&text)
            .with_context(|| format!("{} is not a SummaryMetrics", path.display()))?,
    ))
}

/// Case identity: a case is the same case in two runs only if all three agree.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CaseKey {
    pub task_type: String,
    pub session_id: String,
    pub query_id: String,
}

impl CaseKey {
    pub(crate) fn of(case: &CaseResult) -> Self {
        Self {
            task_type: task_type_name(&case.task_type),
            session_id: case.session_id.clone(),
            query_id: case.query_id.clone(),
        }
    }

    /// Human-readable label used in the itemised loss list.
    pub fn label(&self) -> String {
        format!("{}::{}::{}", self.task_type, self.session_id, self.query_id)
    }
}

/// What the comparator could learn about one side.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SideFacts {
    pub dir: String,
    pub has_run_json: bool,
    pub dataset_version: Option<String>,
    pub sessions_digest: Option<String>,
    pub gold_digest: Option<String>,
    pub top_k: Option<usize>,
    pub mode: Option<String>,
    pub scorer_version: Option<u32>,
    pub source_revision: Option<String>,
    pub cases: usize,
}

impl SideFacts {
    fn of(run: &Run) -> Self {
        let meta = run.metadata.as_ref();
        Self {
            dir: run.dir.display().to_string(),
            has_run_json: meta.is_some(),
            dataset_version: meta.map(|m| m.dataset.version.clone()),
            sessions_digest: meta.map(|m| m.dataset.sessions_digest.clone()),
            gold_digest: meta.map(|m| m.gold_labels.digest.clone()),
            top_k: meta.map(|m| m.config.top_k),
            mode: meta.map(|m| m.config.mode.clone()),
            scorer_version: meta.map(|m| m.scorer_version),
            source_revision: meta.and_then(|m| m.source_revision.clone()),
            cases: run.cases.len(),
        }
    }
}

/// `Comparable` only when every gate passed; otherwise the reasons say why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Comparable,
    Inconclusive,
}

/// Rows that could not be paired, counted with a reason — never dropped silently.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Exclusions {
    pub paired: usize,
    pub duplicate_keys: usize,
    pub missing_in_candidate: usize,
    pub missing_in_baseline: usize,
    pub label_mismatch: usize,
    pub details: Vec<String>,
}

/// One metric's before/after/Δ plus how many cases moved each way.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricDelta {
    pub baseline: f32,
    pub candidate: f32,
    pub delta: f32,
    pub improved: usize,
    pub regressed: usize,
    pub unchanged: usize,
}

/// Retrieval-quality diff over the paired, non-abstain cases.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QualityDelta {
    pub paired_cases: usize,
    pub recall_at_1: MetricDelta,
    pub recall_at_5: MetricDelta,
    pub recall_at_10: MetricDelta,
    pub reciprocal_rank: MetricDelta,
    pub ndcg_at_10: MetricDelta,
    pub cases_with_gained_evidence: usize,
    pub cases_with_lost_evidence: usize,
    pub gained_evidence_ids: usize,
    pub lost_evidence_ids: usize,
}

/// Abstention transitions, reported apart from retrieval quality.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct AbstentionDelta {
    pub should_abstain_cases: usize,
    pub correct_to_correct: usize,
    pub correct_to_answered: usize,
    pub answered_to_abstained: usize,
    pub false_abstain_to_answered: usize,
    pub still_false_abstain: usize,
}

/// Per-task retrieval diff, so one regressed task cannot hide in the global mean.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TaskDelta {
    pub task_type: String,
    pub paired_cases: usize,
    pub recall_at_5: MetricDelta,
}

/// One itemised case movement.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaseDelta {
    pub case: String,
    pub recall_at_5_baseline: f32,
    pub recall_at_5_candidate: f32,
    pub delta: f32,
    pub lost_evidence: Vec<String>,
    pub gained_evidence: Vec<String>,
}

/// Latency/storage movement. Machine-dependent by construction: never part of the verdict.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimingDelta {
    pub p50_latency_us: Option<u128>,
    pub p50_latency_us_delta: Option<i128>,
    pub p95_latency_ms: Option<u128>,
    pub p95_latency_ms_delta: Option<i128>,
    pub note: String,
}

/// The caller's declared bar, and whether it was crossed. `None` means no bar was declared.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThresholdReport {
    pub declared_max_recall_at_5_drop: Option<f32>,
    pub violated: bool,
    pub detail: String,
}

/// The whole comparison artifact.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Comparison {
    pub schema: u32,
    pub verdict: Verdict,
    /// Why the verdict is `Inconclusive`; empty when comparable.
    pub reasons: Vec<String>,
    pub baseline: SideFacts,
    pub candidate: SideFacts,
    pub exclusions: Exclusions,
    /// `None` when inconclusive: no deltas are emitted from incomparable inputs.
    pub quality: Option<QualityDelta>,
    pub abstention: Option<AbstentionDelta>,
    pub per_task: Vec<TaskDelta>,
    pub worst_losses: Vec<CaseDelta>,
    pub timing: TimingDelta,
    pub threshold: ThresholdReport,
}

/// Compare two loaded runs. `declared_max_recall_at_5_drop` comes from the caller only.
pub fn compare(
    baseline: &Run,
    candidate: &Run,
    declared_max_recall_at_5_drop: Option<f32>,
) -> Comparison {
    let reasons = compatibility_reasons(baseline, candidate);
    let verdict = if reasons.is_empty() {
        Verdict::Comparable
    } else {
        Verdict::Inconclusive
    };

    let (pairs, exclusions) = pair_cases(baseline, candidate);
    let comparable = verdict == Verdict::Comparable;

    let quality = comparable.then(|| quality_delta(&pairs));
    let abstention = comparable.then(|| abstention_delta(&pairs));
    let per_task = if comparable {
        per_task_delta(&pairs)
    } else {
        Vec::new()
    };
    let worst_losses = if comparable {
        worst_losses(&pairs)
    } else {
        Vec::new()
    };

    let threshold = threshold_report(quality.as_ref(), declared_max_recall_at_5_drop, comparable);

    Comparison {
        schema: SCHEMA,
        verdict,
        reasons,
        baseline: SideFacts::of(baseline),
        candidate: SideFacts::of(candidate),
        exclusions,
        quality,
        abstention,
        per_task,
        worst_losses,
        timing: timing_delta(baseline, candidate),
        threshold,
    }
}

/// The comparability gate. Every clause that fails is named; silence means comparable.
fn compatibility_reasons(baseline: &Run, candidate: &Run) -> Vec<String> {
    let mut reasons = Vec::new();
    for (label, run) in [("baseline", baseline), ("candidate", candidate)] {
        if run.metadata.is_none() {
            reasons.push(format!(
                "{label} has no {RUN_JSON} (recorded before ADR-0108); re-run it to record its context"
            ));
        }
        if run.cases.is_empty() {
            reasons.push(format!("{label} has no cases in {RESULTS_JSONL}"));
        }
    }

    let (Some(base), Some(cand)) = (baseline.metadata.as_ref(), candidate.metadata.as_ref()) else {
        return reasons;
    };

    if base.dataset.sessions_digest != cand.dataset.sessions_digest {
        reasons.push(format!(
            "dataset sessions digest differs: baseline={} candidate={}",
            base.dataset.sessions_digest, cand.dataset.sessions_digest
        ));
    }
    if base.gold_labels.digest != cand.gold_labels.digest {
        reasons.push(format!(
            "gold-label digest differs: baseline={} candidate={}",
            base.gold_labels.digest, cand.gold_labels.digest
        ));
    }
    if base.config.top_k != cand.config.top_k {
        reasons.push(format!(
            "retrieval top_k differs: baseline={} candidate={}",
            base.config.top_k, cand.config.top_k
        ));
    }
    if base.config.mode != cand.config.mode {
        reasons.push(format!(
            "benchmark mode differs: baseline={} candidate={}",
            base.config.mode, cand.config.mode
        ));
    }
    if base.scorer_version != cand.scorer_version {
        reasons.push(format!(
            "scorer version differs: baseline=v{} candidate=v{}",
            base.scorer_version, cand.scorer_version
        ));
        reasons.push(
            "different graders cannot be rescored from results.jsonl: it retains rankings but not the gold labels (ADR-0108)"
                .to_string(),
        );
    }
    reasons
}

/// Write `compare.json` (compact) and `compare.md` into `out_dir`.
pub fn write_artifacts(out_dir: &Path, comparison: &Comparison) -> Result<(PathBuf, PathBuf)> {
    std::fs::create_dir_all(out_dir).with_context(|| format!("create {}", out_dir.display()))?;
    let json_path = out_dir.join("compare.json");
    let md_path = out_dir.join("compare.md");
    report::write_compare_json(&json_path, comparison)?;
    report::write_compare_markdown(&md_path, comparison)?;
    Ok((json_path, md_path))
}

/// Exit code for a comparison: `0` comparable, `1` inconclusive or a declared bar crossed,
/// `2` an input could not be read. A refusal is never 0.
pub const fn exit_code(comparison: &Comparison) -> i32 {
    match comparison.verdict {
        Verdict::Inconclusive => 1,
        Verdict::Comparable => {
            if comparison.threshold.violated {
                1
            } else {
                0
            }
        }
    }
}
