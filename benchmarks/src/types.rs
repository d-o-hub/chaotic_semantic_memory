use serde::{Deserialize, Serialize};

/// Type of benchmark task for a query case.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    /// Simple memory recall task.
    Recall,
    /// Update/correction task where newer information supersedes old.
    Update,
    /// Temporal reasoning task requiring time-based context.
    Temporal,
    /// Abstention task where the system should decline to answer.
    Abstain,
    /// Association task requiring cross-session linking.
    Association,
    /// Multi-session task requiring aggregation across sessions.
    MultiSession,
    /// Isolation task where a session should NOT have access to other session data.
    Isolation,
    /// TTL expiration task.
    Ttl,
    /// Semantic bridge expansion task.
    Bridge,
    /// Version history retrieval task.
    History,
    /// BM25 keyword search task.
    Bm25,
    /// Hybrid semantic/keyword search task.
    Hybrid,
}

/// A single turn in a conversation session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTurn {
    /// Timestamp of the turn (ISO 8601 format).
    pub ts: String,
    /// Speaker identifier (e.g., "user", "assistant").
    pub speaker: String,
    /// Text content of the turn.
    pub text: String,
    /// Optional memory ID assigned to this turn.
    pub memory_id: Option<String>,
    /// Optional TTL in seconds for this memory.
    pub ttl_seconds: Option<u64>,
}

/// A conversation session containing multiple turns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Unique identifier for the session.
    pub session_id: String,
    /// List of turns in chronological order.
    pub turns: Vec<SessionTurn>,
}

/// A single query case for benchmark evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryCase {
    /// Unique identifier for this query.
    pub query_id: String,
    /// ID of the session this query relates to.
    pub session_id: String,
    /// Type of task this query represents.
    pub task_type: TaskType,
    /// The query text.
    pub query: String,
    /// IDs of memory items that should be retrieved (gold evidence).
    pub gold_evidence_ids: Vec<String>,
    /// Expected answer for answer-quality evaluation (optional).
    pub expected_answer: Option<String>,
    /// Whether the system should abstain from answering.
    pub should_abstain: bool,
}

/// A single retrieved item from the memory system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrievedItem {
    /// Memory ID of the retrieved item.
    pub memory_id: String,
    /// Rank position in the result list (1-indexed).
    pub rank: usize,
    /// Similarity score from the memory system.
    pub score: f32,
}

/// Result for a single query case evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseResult {
    /// Query ID this result corresponds to.
    pub query_id: String,
    /// ID of the session this query relates to.
    pub session_id: String,
    /// Task type of the query.
    pub task_type: TaskType,
    /// List of retrieved items.
    pub retrieved: Vec<RetrievedItem>,
    /// Multi-label recall@1: |gold ∩ top-1| / |gold| (0 if gold empty).
    pub recall_at_1: f32,
    /// Multi-label recall@5: |gold ∩ top-5| / |gold| (0 if gold empty).
    pub recall_at_5: f32,
    /// Multi-label recall@10: |gold ∩ top-10| / |gold| (0 if gold empty).
    pub recall_at_10: f32,
    /// Reciprocal rank of first gold evidence match.
    pub reciprocal_rank: f32,
    /// NDCG@10 with log2 position discount for multi-gold evidence cases.
    pub ndcg_at_10: f32,
    /// Predicted answer (in reader-lite mode).
    pub predicted_answer: Option<String>,
    /// Whether predicted answer matches expected (exact match).
    pub exact_match: Option<bool>,
    /// Whether the system abstained from answering.
    pub abstained: bool,
    /// Gold label: whether the system *should* abstain (from QueryCase.should_abstain).
    #[serde(default)]
    pub should_abstain: bool,
    /// Query latency in milliseconds.
    pub latency_ms: u128,
    /// Query latency in microseconds (precise for sub-ms measurements).
    #[serde(default)]
    pub latency_us: u128,
    /// Number of prompt tokens used (reader mode).
    pub prompt_tokens: u32,
    /// Number of completion tokens used (reader mode).
    pub completion_tokens: u32,
}

/// Aggregated metrics across all query cases.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SummaryMetrics {
    /// Total number of query cases evaluated.
    pub cases: usize,
    /// Mean multi-label recall@1 across gold cases.
    pub recall_at_1: f32,
    /// Mean multi-label recall@5 across gold cases.
    pub recall_at_5: f32,
    /// Mean multi-label recall@10 across gold cases.
    pub recall_at_10: f32,
    /// Mean reciprocal rank across all cases.
    pub mrr: f32,
    /// Mean NDCG@10 (log2 discount) across all cases.
    #[serde(default)]
    pub ndcg_at_10: f32,
    /// Exact match accuracy (reader mode only).
    pub exact_match: Option<f32>,
    /// Precision of abstention decisions (gold = should_abstain).
    pub abstain_precision: f32,
    /// Recall of abstention decisions (gold = should_abstain).
    pub abstain_recall: f32,
    /// Success rate of association tasks.
    #[serde(default)]
    pub association_success_rate: f32,
    /// Success rate of multi-session aggregation tasks.
    #[serde(default)]
    pub multisession_recall: f32,
    /// Success rate of session isolation verification.
    #[serde(default)]
    pub session_isolation: f32,
    /// Total ingestion time in milliseconds.
    pub ingest_ms: u128,
    /// Median (p50) query latency in milliseconds.
    pub p50_latency_ms: u128,
    /// Median (p50) query latency in microseconds (precise for sub-ms).
    #[serde(default)]
    pub p50_latency_us: u128,
    /// 95th percentile query latency in milliseconds.
    pub p95_latency_ms: u128,
    /// 99th percentile query latency in milliseconds.
    #[serde(default)]
    pub p99_latency_ms: u128,
    /// Estimated storage size in bytes.
    pub storage_bytes: u64,
    /// Peak memory usage during benchmark in bytes.
    pub peak_memory_bytes: u64,
    /// Total prompt tokens used (reader mode).
    pub prompt_tokens: u64,
    /// Total completion tokens used (reader mode).
    pub completion_tokens: u64,
}

/// Dataset manifest metadata loaded from `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub version: String,
    pub seed: u64,
    pub session_count: usize,
}

/// The canonical snake_case name of a task type, as `results.jsonl` serialises it.
///
/// The comparator keys its reports on this string rather than deriving `Ord`/`Hash` on
/// `TaskType`: the serialised name is already the public spelling in every artifact, so a
/// map keyed on it cannot drift from what a reader sees (ADR-0108).
pub fn task_type_name(task_type: &TaskType) -> String {
    serde_json::to_value(task_type)
        .ok()
        .and_then(|value| value.as_str().map(ToString::to_string))
        .unwrap_or_else(|| format!("{task_type:?}"))
}

/// Machine-readable context for one benchmark run (ADR-0108).
///
/// Deliberately carries **no timestamp**: this file must be a pure function of the inputs,
/// the configuration and the source revision, so a frozen-input re-run produces a
/// byte-identical copy and a comparison of "the same run twice" is a zero delta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunMetadata {
    /// Schema version of this file; bump when a field's meaning changes.
    pub schema: u32,
    /// What the run ingested.
    pub dataset: DatasetFacts,
    /// What it was scored against.
    pub gold_labels: GoldFacts,
    /// How retrieval was configured.
    pub config: RunConfigFacts,
    /// `scorer::VERSION` at the time of the run: two different graders are not comparable.
    pub scorer_version: u32,
    /// Memory-system identity, e.g. `in-memory` for the benchmark adapter.
    pub adapter: String,
    /// Source revision when one could be resolved (env `GITHUB_SHA`, else `git rev-parse HEAD`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_revision: Option<String>,
}

/// Dataset facts: identity plus a digest of the exact bytes that were ingested.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetFacts {
    pub dir: String,
    pub version: String,
    pub seed: u64,
    pub session_count: usize,
    /// FNV-1a of `sessions.jsonl`, i.e. of what `MemoryAdapter` actually ingested.
    pub sessions_digest: String,
}

/// Gold-label facts: identity plus a digest of the labels, not of the file (see `digest`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoldFacts {
    pub digest: String,
    pub cases: usize,
    pub abstain_cases: usize,
    /// Case count per task type, keyed by `task_type_name`, so the mix is visible.
    pub task_mix: std::collections::BTreeMap<String, usize>,
}

/// The retrieval/reader configuration a run was executed with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunConfigFacts {
    pub mode: String,
    pub top_k: usize,
    pub abstain_threshold: f32,
    pub reader_mode_enabled: bool,
}

/// High-level benchmark metadata recorded alongside reports.
#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkMetadata {
    pub dataset_dir: String,
    pub dataset_version: String,
    pub dataset_seed: u64,
    pub dataset_session_count: usize,
    pub mode: String,
    pub reader_mode_enabled: bool,
    pub top_k: usize,
    pub abstain_threshold: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_sha: Option<String>,
}
