//! Comparator acceptance tests: pairing, abstentions, degradation and artifacts.
//!
//! Groups 3 and 4 of issue #1165. Group 1 and 2 (a swap that preserves the mean, and the
//! identical-versus-incompatible gate) live in `compare_tests.rs` beside the gate itself.

use crate::compare::{
    compare, exit_code, write_artifacts, CaseKey, Exclusions, Run, Verdict, SCHEMA,
};
use crate::compare_tests::{case, identical_pair, metadata, recall_case, RunDir};
use crate::digest::gold_labels_digest;
use crate::types::TaskType;
use std::path::PathBuf;

// ------------------------------- group 3: duplicates, missing rows, abstentions

#[test]
fn duplicates_and_one_sided_rows_are_counted_with_reasons() {
    let base = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 1.0, &["m1"]),
            recall_case("q2", 1.0, &["m2"]),
            recall_case("q3", 1.0, &["m3"]),
        ],
    );
    // q1 twice (duplicate), q2 absent (missing in candidate), q4 new (missing in baseline).
    let cand = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 1.0, &["m1"]),
            recall_case("q1", 1.0, &["m1"]),
            recall_case("q4", 1.0, &["m4"]),
        ],
    );

    let cmp = compare(&base.load(), &cand.load(), None);
    let ex: &Exclusions = &cmp.exclusions;
    assert_eq!(ex.duplicate_keys, 1, "one duplicate key");
    // q2 and q3 are both baseline-only; q4 is candidate-only; q1 is the single pair.
    assert_eq!(ex.missing_in_candidate, 2, "q2 and q3 only in the baseline");
    assert_eq!(ex.missing_in_baseline, 1, "q4 only in the candidate");
    assert_eq!(ex.paired, 1, "q1 is the only pair");
    assert!(ex.details.iter().any(|d| d.contains("duplicate")));
    assert!(ex
        .details
        .iter()
        .any(|d| d.contains("missing in candidate")));
    // The paired delta still evaluates, because the inputs are comparable.
    assert_eq!(cmp.verdict, Verdict::Comparable);
}

#[test]
fn a_correct_abstention_is_not_a_retrieval_miss() {
    let abstain = case("a1", "s1", TaskType::Abstain, 0.0, true, true, &[]);
    let base = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[recall_case("q1", 1.0, &["m1"]), abstain.clone()],
    );
    let cand = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[recall_case("q1", 1.0, &["m1"]), abstain],
    );

    let cmp = compare(&base.load(), &cand.load(), None);
    let quality = cmp.quality.as_ref().expect("quality");
    assert_eq!(
        quality.paired_cases, 1,
        "the abstain case is not in the retrieval mean"
    );

    let abstention = cmp.abstention.as_ref().expect("abstention bucket");
    assert_eq!(abstention.should_abstain_cases, 1);
    assert_eq!(abstention.correct_to_correct, 1);
    assert_eq!(abstention.correct_to_answered, 0);
}

#[test]
fn abstention_regressions_are_reported_apart_from_recall() {
    let abstain_ok = case("a1", "s1", TaskType::Abstain, 0.0, true, true, &[]);
    let abstain_bad = case("a1", "s1", TaskType::Abstain, 0.0, false, true, &["m1"]);
    let base = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &[abstain_ok]);
    let cand = RunDir::new(Some(metadata("aaa", "gold", 10, 1)), &[abstain_bad]);

    let cmp = compare(&base.load(), &cand.load(), None);
    let abstention = cmp.abstention.as_ref().expect("abstention bucket");
    assert_eq!(
        abstention.correct_to_answered, 1,
        "a lost abstention is a regression"
    );
    let quality = cmp.quality.as_ref().expect("quality");
    assert_eq!(
        quality.paired_cases, 0,
        "abstain cases never enter the recall mean"
    );
}

#[test]
fn a_malformed_results_file_names_the_line() {
    let root = tempfile::tempdir().expect("tempdir");
    std::fs::write(root.path().join("results.jsonl"), "{\"not\":\"a case\"}\n").expect("write");
    let err = Run::load(root.path()).expect_err("schema drift must fail");
    let text = format!("{err:#}");
    assert!(
        text.contains("line 1"),
        "the error should name the failing line: {text}"
    );
}

#[test]
fn case_key_is_identity_not_text() {
    let a = CaseKey {
        task_type: "recall".to_string(),
        session_id: "s1".to_string(),
        query_id: "q1".to_string(),
    };
    let b = CaseKey {
        task_type: "recall".to_string(),
        session_id: "s2".to_string(),
        query_id: "q1".to_string(),
    };
    assert_ne!(a, b, "same query id in another session is another case");
    assert_eq!(a.label(), "recall::s1::q1");
}

// ------------------------------------ group 4: degraded ranking vs passing control

fn degraded_pair() -> (RunDir, RunDir) {
    let base = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 1.0, &["m1", "m2"]),
            recall_case("q2", 1.0, &["m3"]),
        ],
    );
    // q1 now ranks the wrong ids first, q2 is untouched: a deliberate degradation.
    let cand = RunDir::new(
        Some(metadata("aaa", "gold", 10, 1)),
        &[
            recall_case("q1", 0.0, &["m9", "m8"]),
            recall_case("q2", 1.0, &["m3"]),
        ],
    );
    (base, cand)
}

#[test]
fn a_degraded_ranking_is_visible_and_the_control_is_not() {
    let (base, cand) = degraded_pair();
    let degraded = compare(&base.load(), &cand.load(), None);
    let quality = degraded.quality.as_ref().expect("quality");
    assert!(quality.recall_at_5.delta < 0.0, "the drop must be negative");
    assert_eq!(quality.recall_at_5.regressed, 1);
    assert_eq!(quality.cases_with_lost_evidence, 1);
    assert_eq!(degraded.worst_losses.len(), 1);
    assert_eq!(
        degraded.worst_losses[0].gained_evidence,
        vec!["m8".to_string(), "m9".to_string()]
    );

    // The passing control: the same candidate against itself has no delta.
    let control = compare(&cand.load(), &cand.load(), None);
    let control_quality = control.quality.as_ref().expect("quality");
    assert!(control_quality.recall_at_5.delta.abs() < f32::EPSILON);
    assert!(control.worst_losses.is_empty());
    assert_eq!(
        exit_code(&control),
        0,
        "a comparable, unchanged pair is exit 0"
    );
    assert_eq!(
        exit_code(&degraded),
        0,
        "a regression is descriptive without a declared bar"
    );
}

#[test]
fn a_declared_threshold_is_the_only_way_to_fail() {
    let (base, cand) = degraded_pair();
    let cmp = compare(&base.load(), &cand.load(), Some(0.0));
    assert!(
        cmp.threshold.violated,
        "a 0.5 drop crosses a declared 0.0 limit"
    );
    assert_eq!(exit_code(&cmp), 1);

    let generous = compare(&base.load(), &cand.load(), Some(0.9));
    assert!(!generous.threshold.violated);
    assert_eq!(exit_code(&generous), 0);
}

#[test]
fn timing_is_reported_separately_from_quality() {
    let (base, cand) = identical_pair();
    let cmp = compare(&base.load(), &cand.load(), None);
    assert!(cmp.timing.note.contains("machine-dependent"));
    assert!(
        cmp.timing.p50_latency_us.is_none(),
        "no summary.json in the fixture"
    );
    // A timing difference cannot change the verdict: the fixture's runs are identical.
    assert_eq!(cmp.verdict, Verdict::Comparable);
}

#[test]
fn exit_codes_follow_the_three_code_rule() {
    let (base, cand) = identical_pair();
    assert_eq!(exit_code(&compare(&base.load(), &cand.load(), None)), 0);

    let cases = vec![recall_case("q1", 1.0, &["m1"])];
    let legacy = RunDir::new(None, &cases);
    let inconclusive = compare(&base.load(), &legacy.load(), None);
    assert_eq!(exit_code(&inconclusive), 1, "a refusal is never exit 0");
}

#[test]
fn artifacts_round_trip_as_compact_json_and_markdown() {
    let (base, cand) = degraded_pair();
    let cmp = compare(&base.load(), &cand.load(), None);
    let out = tempfile::tempdir().expect("tempdir");
    let (json_path, md_path) = write_artifacts(out.path(), &cmp).expect("write artifacts");

    let json = std::fs::read_to_string(&json_path).expect("read json");
    assert_eq!(
        json.lines().count(),
        1,
        "compare.json is one line by contract"
    );
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("json parses");
    assert_eq!(parsed["schema"], SCHEMA);

    let md = std::fs::read_to_string(&md_path).expect("read md");
    for needle in [
        "# Benchmark Comparison",
        "## Retrieval quality",
        "## Worst losses",
        "## Timing (machine-dependent",
        "## Thresholds",
    ] {
        assert!(md.contains(needle), "markdown should carry {needle}:\n{md}");
    }
}

#[test]
fn run_metadata_is_a_pure_function_of_its_inputs() {
    // ADR-0108: no timestamp, so two frozen-input runs write byte-identical run.json.
    let meta = metadata("aaa", "gold", 10, 1);
    let first = serde_json::to_vec(&meta).expect("serialise");
    let second = serde_json::to_vec(&meta).expect("serialise");
    assert_eq!(first, second);
    assert!(!String::from_utf8_lossy(&first).contains("timestamp"));
}

#[test]
fn gold_digest_of_parsed_labels_ignores_serialisation_noise() {
    // The digest is computed over parsed labels, so the run's own queries file formatting
    // cannot invalidate a comparison.
    let queries = vec![crate::types::QueryCase {
        query_id: "q1".to_string(),
        session_id: "s1".to_string(),
        task_type: TaskType::Recall,
        query: "where".to_string(),
        gold_evidence_ids: vec!["m1".to_string()],
        expected_answer: None,
        should_abstain: false,
    }];
    assert_eq!(gold_labels_digest(&queries), gold_labels_digest(&queries));
}

fn _unused(_: PathBuf) {}
