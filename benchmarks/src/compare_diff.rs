//! Pairing and metric diffs for the offline comparator (ADR-0108).
//!
//! Split from `compare.rs` to keep each file to one responsibility (and under the repository's
//! 500-line source limit). `compare.rs` owns the artifact schema and the comparability gate; this
//! module owns what happens *after* the gate passes, and nothing here can emit a delta that the
//! caller has not been told is comparable.

use crate::compare::{
    AbstentionDelta, CaseDelta, CaseKey, Exclusions, MetricDelta, QualityDelta, Run, TaskDelta,
    ThresholdReport, TimingDelta, WORST_LOSSES,
};
use crate::types::{task_type_name, CaseResult};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Pair cases by identity, reporting duplicates and one-sided rows.
pub(crate) fn pair_cases(
    baseline: &Run,
    candidate: &Run,
) -> (Vec<(CaseResult, CaseResult)>, Exclusions) {
    let mut exclusions = Exclusions::default();
    let mut base_map: HashMap<CaseKey, CaseResult> = HashMap::new();
    for case in &baseline.cases {
        let key = CaseKey::of(case);
        if base_map.insert(key.clone(), case.clone()).is_some() {
            exclusions.duplicate_keys += 1;
            exclusions
                .details
                .push(format!("duplicate in baseline: {}", key.label()));
        }
    }
    let mut cand_map: HashMap<CaseKey, CaseResult> = HashMap::new();
    for case in &candidate.cases {
        let key = CaseKey::of(case);
        if cand_map.insert(key.clone(), case.clone()).is_some() {
            exclusions.duplicate_keys += 1;
            exclusions
                .details
                .push(format!("duplicate in candidate: {}", key.label()));
        }
    }

    let mut keys: BTreeSet<CaseKey> = base_map.keys().cloned().collect();
    keys.extend(cand_map.keys().cloned());

    let mut pairs = Vec::new();
    for key in keys {
        match (base_map.remove(&key), cand_map.remove(&key)) {
            (Some(b), Some(c)) => {
                if b.should_abstain != c.should_abstain {
                    exclusions.label_mismatch += 1;
                    exclusions.details.push(format!(
                        "abstain label differs between runs: {}",
                        key.label()
                    ));
                    continue;
                }
                pairs.push((b, c));
            }
            (Some(_), None) => {
                exclusions.missing_in_candidate += 1;
                exclusions
                    .details
                    .push(format!("missing in candidate: {}", key.label()));
            }
            (None, Some(_)) => {
                exclusions.missing_in_baseline += 1;
                exclusions
                    .details
                    .push(format!("missing in baseline: {}", key.label()));
            }
            (None, None) => {}
        }
    }
    exclusions.paired = pairs.len();
    (pairs, exclusions)
}

/// Arithmetic mean of a metric column, `0.0` for an empty column.
///
/// The loop is an iterator on purpose: a hand-rolled counter is a mutant-shaped hang (ADR-0108
/// records the reasoning), and a case count is small enough that `f32` loses nothing real.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn mean(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().copied().sum::<f32>() / values.len() as f32
}

pub(crate) fn metric_delta(baseline: &[f32], candidate: &[f32]) -> MetricDelta {
    let mut improved = 0;
    let mut regressed = 0;
    let mut unchanged = 0;
    for (b, c) in baseline.iter().zip(candidate.iter()) {
        if c > b {
            improved += 1;
        } else if c < b {
            regressed += 1;
        } else {
            unchanged += 1;
        }
    }
    let b = mean(baseline);
    let c = mean(candidate);
    MetricDelta {
        baseline: b,
        candidate: c,
        delta: c - b,
        improved,
        regressed,
        unchanged,
    }
}

/// Retrieval-quality pairs: non-abstain only, matching `metrics::aggregate`.
pub(crate) fn quality_pairs(pairs: &[(CaseResult, CaseResult)]) -> Vec<&(CaseResult, CaseResult)> {
    pairs.iter().filter(|(b, _)| !b.should_abstain).collect()
}

pub(crate) fn quality_delta(pairs: &[(CaseResult, CaseResult)]) -> QualityDelta {
    let quality = quality_pairs(pairs);
    let pick = |f: fn(&CaseResult) -> f32| -> MetricDelta {
        let baseline: Vec<f32> = quality.iter().map(|(b, _)| f(b)).collect();
        let candidate: Vec<f32> = quality.iter().map(|(_, c)| f(c)).collect();
        metric_delta(&baseline, &candidate)
    };

    let mut gained_ids: BTreeSet<String> = BTreeSet::new();
    let mut lost_ids: BTreeSet<String> = BTreeSet::new();
    let mut gained_cases = 0;
    let mut lost_cases = 0;
    for (b, c) in &quality {
        let base_ids: BTreeSet<&String> = b.retrieved.iter().map(|r| &r.memory_id).collect();
        let cand_ids: BTreeSet<&String> = c.retrieved.iter().map(|r| &r.memory_id).collect();
        let gained: Vec<&String> = cand_ids.difference(&base_ids).copied().collect();
        let lost: Vec<&String> = base_ids.difference(&cand_ids).copied().collect();
        if !gained.is_empty() {
            gained_cases += 1;
            gained_ids.extend(gained.into_iter().cloned());
        }
        if !lost.is_empty() {
            lost_cases += 1;
            lost_ids.extend(lost.into_iter().cloned());
        }
    }

    QualityDelta {
        paired_cases: quality.len(),
        recall_at_1: pick(|r| r.recall_at_1),
        recall_at_5: pick(|r| r.recall_at_5),
        recall_at_10: pick(|r| r.recall_at_10),
        reciprocal_rank: pick(|r| r.reciprocal_rank),
        ndcg_at_10: pick(|r| r.ndcg_at_10),
        cases_with_gained_evidence: gained_cases,
        cases_with_lost_evidence: lost_cases,
        gained_evidence_ids: gained_ids.len(),
        lost_evidence_ids: lost_ids.len(),
    }
}

pub(crate) fn abstention_delta(pairs: &[(CaseResult, CaseResult)]) -> AbstentionDelta {
    let mut delta = AbstentionDelta::default();
    for (b, c) in pairs.iter().filter(|(b, _)| b.should_abstain) {
        delta.should_abstain_cases += 1;
        match (b.abstained, c.abstained) {
            (true, true) => delta.correct_to_correct += 1,
            (true, false) => delta.correct_to_answered += 1,
            (false, true) => delta.answered_to_abstained += 1,
            (false, false) => delta.still_false_abstain += 1,
        }
    }
    delta
}

pub(crate) fn per_task_delta(pairs: &[(CaseResult, CaseResult)]) -> Vec<TaskDelta> {
    let quality = quality_pairs(pairs);
    let mut groups: BTreeMap<String, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
    for (b, c) in quality {
        let entry = groups
            .entry(task_type_name(&b.task_type))
            .or_insert_with(|| (Vec::new(), Vec::new()));
        entry.0.push(b.recall_at_5);
        entry.1.push(c.recall_at_5);
    }
    groups
        .into_iter()
        .map(|(task_type, (baseline, candidate))| TaskDelta {
            task_type,
            paired_cases: baseline.len(),
            recall_at_5: metric_delta(&baseline, &candidate),
        })
        .collect()
}

pub(crate) fn worst_losses(pairs: &[(CaseResult, CaseResult)]) -> Vec<CaseDelta> {
    let quality = quality_pairs(pairs);
    let mut deltas: Vec<CaseDelta> = quality
        .iter()
        .map(|(b, c)| {
            let base_ids: BTreeSet<&String> = b.retrieved.iter().map(|r| &r.memory_id).collect();
            let cand_ids: BTreeSet<&String> = c.retrieved.iter().map(|r| &r.memory_id).collect();
            let mut lost: Vec<String> = base_ids
                .difference(&cand_ids)
                .map(|id| (*id).clone())
                .collect();
            let mut gained: Vec<String> = cand_ids
                .difference(&base_ids)
                .map(|id| (*id).clone())
                .collect();
            lost.sort();
            gained.sort();
            CaseDelta {
                case: CaseKey::of(b).label(),
                recall_at_5_baseline: b.recall_at_5,
                recall_at_5_candidate: c.recall_at_5,
                delta: c.recall_at_5 - b.recall_at_5,
                lost_evidence: lost,
                gained_evidence: gained,
            }
        })
        .filter(|d| d.delta < 0.0)
        .collect();
    deltas.sort_by(|a, b| {
        a.delta
            .partial_cmp(&b.delta)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.case.cmp(&b.case))
    });
    deltas.truncate(WORST_LOSSES);
    deltas
}

pub(crate) fn timing_delta(baseline: &Run, candidate: &Run) -> TimingDelta {
    let (b, c) = (baseline.summary.as_ref(), candidate.summary.as_ref());
    let p50_b = b.map(|s| s.p50_latency_us);
    let p50_c = c.map(|s| s.p50_latency_us);
    let p95_b = b.map(|s| s.p95_latency_ms);
    let p95_c = c.map(|s| s.p95_latency_ms);
    TimingDelta {
        p50_latency_us: p50_c,
        p50_latency_us_delta: match (p50_b, p50_c) {
            (Some(a), Some(b)) => Some(b as i128 - a as i128),
            _ => None,
        },
        p95_latency_ms: p95_c,
        p95_latency_ms_delta: match (p95_b, p95_c) {
            (Some(a), Some(b)) => Some(b as i128 - a as i128),
            _ => None,
        },
        note: "latency and memory are machine-dependent: reported for context, excluded from the verdict".to_string(),
    }
}

pub(crate) fn threshold_report(
    quality: Option<&QualityDelta>,
    declared: Option<f32>,
    comparable: bool,
) -> ThresholdReport {
    let Some(declared) = declared else {
        return ThresholdReport {
            declared_max_recall_at_5_drop: None,
            violated: false,
            detail: "no threshold declared by the caller; deltas are descriptive".to_string(),
        };
    };
    if !comparable {
        return ThresholdReport {
            declared_max_recall_at_5_drop: Some(declared),
            violated: false,
            detail: "threshold not evaluated: the runs are not comparable".to_string(),
        };
    }
    let drop = quality.map_or(0.0, |q| -q.recall_at_5.delta);
    ThresholdReport {
        declared_max_recall_at_5_drop: Some(declared),
        violated: drop > declared,
        detail: format!("recall@5 drop {drop:.4} against a declared limit {declared:.4}"),
    }
}
