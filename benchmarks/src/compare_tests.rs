//! Acceptance tests for the offline comparator (issue #1165, ADR-0108).
//!
//! The four groups from the issue, in order: a swap that preserves the mean must still show both
//! directions; identical input must be a zero delta and a changed input must never be an
//! equivalence verdict; duplicates, one-sided rows, abstentions and legacy metadata must be
//! counted with reasons; and a degraded ranking must be visible against a passing control.

use crate::compare::{compare, Run, Verdict, SCHEMA};
use crate::types::{
    task_type_name, CaseResult, DatasetFacts, GoldFacts, RetrievedItem, RunConfigFacts,
    RunMetadata, TaskType,
};
use std::path::Path;

// ---------------------------------------------------------------- fixtures

// A fixture: ten ranks score-tapered by construction, so the cast cannot lose a real value.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn retrieved(ids: &[&str]) -> Vec<RetrievedItem> {
    ids.iter()
        .enumerate()
        .map(|(i, id)| RetrievedItem {
            memory_id: (*id).to_string(),
            rank: i + 1,
            score: 1.0 - (i as f32 / 10.0),
        })
        .collect()
}

pub(crate) fn case(
    query_id: &str,
    session_id: &str,
    task_type: TaskType,
    recall_at_5: f32,
    abstained: bool,
    should_abstain: bool,
    ids: &[&str],
) -> CaseResult {
    CaseResult {
        query_id: query_id.to_string(),
        session_id: session_id.to_string(),
        task_type,
        retrieved: retrieved(ids),
        recall_at_1: recall_at_5,
        recall_at_5,
        recall_at_10: recall_at_5,
        reciprocal_rank: recall_at_5,
        ndcg_at_10: recall_at_5,
        predicted_answer: None,
        exact_match: None,
        abstained,
        should_abstain,
        latency_ms: 1,
        latency_us: 1000,
        prompt_tokens: 0,
        completion_tokens: 0,
    }
}

pub(crate) fn recall_case(query_id: &str, recall_at_5: f32, ids: &[&str]) -> CaseResult {
    case(
        query_id,
        "s1",
        TaskType::Recall,
        recall_at_5,
        false,
        false,
        ids,
    )
}

pub(crate) fn metadata(
    dataset_digest: &str,
    gold_digest: &str,
    top_k: usize,
    scorer: u32,
) -> RunMetadata {
    RunMetadata {
        schema: SCHEMA,
        dataset: DatasetFacts {
            dir: "datasets/v1/small".to_string(),
            version: "v1".to_string(),
            seed: 42,
            session_count: 10,
            sessions_digest: dataset_digest.to_string(),
        },
        gold_labels: GoldFacts {
            digest: gold_digest.to_string(),
            cases: 3,
            abstain_cases: 1,
            task_mix: [(task_type_name(&TaskType::Recall), 3)].into(),
        },
        config: RunConfigFacts {
            mode: "retrieval-only".to_string(),
            top_k,
            abstain_threshold: 0.1,
            reader_mode_enabled: false,
        },
        scorer_version: scorer,
        adapter: "in-memory".to_string(),
        source_revision: Some("deadbeef".to_string()),
    }
}

/// Materialise a run directory: optional run.json, then results.jsonl.
pub(crate) struct RunDir {
    root: tempfile::TempDir,
}

impl RunDir {
    pub(crate) fn new(meta: Option<RunMetadata>, cases: &[CaseResult]) -> Self {
        let root = tempfile::tempdir().expect("tempdir");
        if let Some(meta) = meta {
            std::fs::write(
                root.path().join("run.json"),
                serde_json::to_vec_pretty(&meta).expect("serialise metadata"),
            )
            .expect("write run.json");
        }
        let mut jsonl = String::new();
        for case in cases {
            jsonl.push_str(&serde_json::to_string(case).expect("serialise case"));
            jsonl.push('\n');
        }
        std::fs::write(root.path().join("results.jsonl"), jsonl).expect("write results");
        Self { root }
    }

    pub(crate) fn path(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn load(&self) -> Run {
        Run::load(self.path()).expect("load run")
    }
}

pub(crate) fn identical_pair() -> (RunDir, RunDir) {
    let baseline_cases = vec![
        recall_case("q1", 1.0, &["m1"]),
        recall_case("q2", 0.5, &["m2"]),
        case("q3", "s2", TaskType::Abstain, 0.0, true, true, &[]),
    ];
    let candidate_cases = baseline_cases.clone();
    (
        RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &baseline_cases),
        RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &candidate_cases),
    )
}

// ---------------------------------------------------- group 1: a swap is not a wash

#[test]
fn a_swap_that_preserves_the_mean_shows_both_directions() {
    // q1 regresses 1.0 -> 0.0, q2 improves 0.0 -> 1.0: the mean recall@5 is unchanged.
    let baseline = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 1.0, &["m1"]),
            recall_case("q2", 0.0, &["m1"]),
        ],
    );
    let candidate = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 0.0, &["m9"]),
            recall_case("q2", 1.0, &["m2"]),
        ],
    );

    let cmp = compare(&baseline.load(), &candidate.load(), None);
    assert_eq!(cmp.verdict, Verdict::Comparable);
    let quality = cmp.quality.as_ref().expect("quality deltas");

    assert!(
        (quality.recall_at_5.delta).abs() < f32::EPSILON,
        "the mean must be unchanged: {}",
        quality.recall_at_5.delta
    );
    assert_eq!(quality.recall_at_5.improved, 1);
    assert_eq!(quality.recall_at_5.regressed, 1);
    assert_eq!(quality.recall_at_5.unchanged, 0);

    // Both directions must be visible by id, not only in the aggregate.
    assert_eq!(cmp.worst_losses.len(), 1, "one itemised loss");
    let loss = &cmp.worst_losses[0];
    assert!(
        loss.case.contains("q1"),
        "loss names the case: {}",
        loss.case
    );
    assert_eq!(loss.lost_evidence, vec!["m1".to_string()]);
    assert_eq!(quality.gained_evidence_ids, 2, "m9 and m2 are new ids");
    assert_eq!(quality.lost_evidence_ids, 1, "only m1 left the ranking");
}

// --------------------------------------------- group 2: identical vs incompatible

#[test]
fn identical_runs_are_zero_deltas_even_after_row_reordering() {
    let (baseline, candidate) = identical_pair();

    // Same rows, reversed order in results.jsonl: pairing is by identity, not position.
    let mut shuffled = candidate.load().cases;
    shuffled.reverse();
    let reordered = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &shuffled);

    let cmp = compare(&baseline.load(), &reordered.load(), None);
    assert_eq!(cmp.verdict, Verdict::Comparable);
    let quality = cmp.quality.as_ref().expect("quality deltas");
    assert_eq!(quality.paired_cases, 2, "non-abstain pairs only");
    for delta in [
        quality.recall_at_1.delta,
        quality.recall_at_5.delta,
        quality.recall_at_10.delta,
        quality.reciprocal_rank.delta,
        quality.ndcg_at_10.delta,
    ] {
        assert!(
            delta.abs() < f32::EPSILON,
            "identical input must be a zero delta: {delta}"
        );
    }
    assert_eq!(quality.recall_at_5.improved, 0);
    assert_eq!(quality.recall_at_5.regressed, 0);
}

#[test]
fn a_changed_input_is_never_an_equivalence_verdict() {
    let cases = vec![recall_case("q1", 1.0, &["m1"])];
    let base = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &cases);

    for (mutated, needle) in [
        (
            metadata("bbb", "gold", 10, 1),
            "dataset sessions digest differs",
        ),
        (metadata("aaa", "gold2", 10, 1), "gold-label digest differs"),
        (metadata("aaa", "gold", 5, 1), "retrieval top_k differs"),
        (metadata("aaa", "gold", 10, 2), "scorer version differs"),
    ] {
        let cand = RunDir::new(Some(mutated), &cases);
        let cmp = compare(&base.load(), &cand.load(), None);
        assert_eq!(
            cmp.verdict,
            Verdict::Inconclusive,
            "a mutated run must not be equivalent: {needle}"
        );
        assert!(
            cmp.reasons.iter().any(|r| r.contains(needle)),
            "reason should mention {needle}: {:?}",
            cmp.reasons
        );
        assert!(
            cmp.quality.is_none(),
            "no quality deltas from incomparable inputs"
        );
    }
}

#[test]
fn a_mode_change_is_incomparable() {
    let cases = vec![recall_case("q1", 1.0, &["m1"])];
    let mut reader = metadata("aaa", "gold", 10, 1);
    reader.config.mode = "reader-lite".to_string();
    reader.config.reader_mode_enabled = true;
    let base = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &cases);
    let cand = RunDir::new(Some(reader), &cases);

    let cmp = compare(&base.load(), &cand.load(), None);
    assert_eq!(cmp.verdict, Verdict::Inconclusive);
    assert!(cmp
        .reasons
        .iter()
        .any(|r| r.contains("benchmark mode differs")));
}

#[test]
fn legacy_metadata_refuses_with_a_reason_instead_of_guessing() {
    let cases = vec![recall_case("q1", 1.0, &["m1"])];
    let base = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &cases);
    let legacy = RunDir::new(None, &cases); // a run recorded before ADR-0108

    let cmp = compare(&base.load(), &legacy.load(), None);
    assert_eq!(cmp.verdict, Verdict::Inconclusive);
    assert!(
        cmp.reasons.iter().any(|r| r.contains("no run.json")),
        "the refusal must name the missing context: {:?}",
        cmp.reasons
    );
    assert!(!cmp.candidate.has_run_json);
}
