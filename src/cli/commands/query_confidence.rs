//! Confidence reporting for `csm query --semantic-only` (ADR-0109).
//!
//! The text encoder is a position-sensitive bag of FNV-hashed tokens
//! (`crates/csm-core-lib/src/encoder.rs`), so a semantic score measures **shared wording**, not
//! shared meaning. Measured 2026-12-17 on `6edfec6b` across two databases:
//!
//! | query | top score |
//! |---|---|
//! | the stored sentence, verbatim | 1.0000 |
//! | one word changed | 0.7553 |
//! | the same words, reordered | 0.1354 |
//! | the stored sentence's own recall phrase (correct hit) | 0.1084, 0.0963 |
//! | an unrelated concept in the same database (wrong hit) | 0.0816 |
//! | a paraphrase (correct hit) | 0.0576, 0.0541 |
//! | an unrelated concept, same domain (wrong hit) | 0.0566 |
//! | an unrelated domain | 0.0068 |
//!
//! The correct and incorrect hits **interleave** in `0.054..0.109`, so no threshold can filter
//! them apart: a floor that hides the unrelated `0.0816` also hides the correct `0.0963`, and a
//! floor low enough to keep `0.0541` keeps everything. Filtering by a default floor would
//! therefore manufacture false negatives while proving nothing.
//!
//! What *is* measurable is the gap between "reuses the query's own words" (`>= 0.1354`, the
//! reordered case) and "shares meaning but not wording" (`<= 0.1084`). Below that gap a score
//! cannot be read as a match, so the CLI says so instead of letting the number look confident.
//! The notice is advisory only: it never removes a row, and `--confidence-floor 0` silences it.

/// Default floor, in the empty band between the highest paraphrase/noise score (`0.1084`) and the
/// lowest same-words score (`0.1354`) measured on 2026-12-17. See the module docs for the table.
pub const DEFAULT_CONFIDENCE_FLOOR: f64 = 0.15;

/// Best score in a result set, or `None` when the set is empty.
///
/// Lives here rather than in the command so the mutation gate can see it: `--lib` runs these
/// tests, and a flipped comparison in a hand-rolled max is exactly the kind of mutant a CLI
/// integration test would never catch.
pub fn top_score<I: IntoIterator<Item = f32>>(scores: I) -> Option<f32> {
    scores.into_iter().fold(None, |best, score| match best {
        Some(best) if best >= score => Some(best),
        _ => Some(score),
    })
}

/// Build the low-confidence notice for a semantic-only result set.
///
/// Returns `None` when there is nothing to say: the notice is scoped to `--semantic-only`
/// (a hybrid score is a fusion score, not a similarity, so a floor on it would be meaningless),
/// to an enabled floor (`0.0` disables), to a non-empty result set (an empty one already reports
/// "no similar concepts found"), and to a top score that actually clears the floor.
///
/// `top` is the best score **before** `--min-score` filtering, so the message stays true even
/// when the caller's own filter hides every row.
pub fn low_confidence_notice(semantic_only: bool, top: Option<f32>, floor: f64) -> Option<String> {
    if !semantic_only || floor <= 0.0 {
        return None;
    }
    let top = top?;
    if f64::from(top) >= floor {
        return None;
    }
    Some(format!(
        "low confidence: top score {top:.4} is below the {floor:.2} lexical floor, where a \
         correct paraphrase and an unrelated concept score alike - the text vector matches \
         wording, not meaning (ADR-0109). Use --confidence-floor 0 to silence this."
    ))
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_CONFIDENCE_FLOOR, low_confidence_notice};

    #[test]
    fn paraphrase_band_scores_are_reported_as_low_confidence() {
        // The two measured paraphrase-grade hits from the module table, plus the unrelated
        // concept that sits beside them: all of them must be reported, because none of them is
        // distinguishable from the others.
        for score in [0.0576_f32, 0.0541, 0.0963, 0.1084, 0.0816] {
            let notice = low_confidence_notice(true, Some(score), DEFAULT_CONFIDENCE_FLOOR)
                .unwrap_or_else(|| panic!("{score} should be low confidence"));
            assert!(notice.contains("low confidence"), "{notice}");
            assert!(notice.contains("ADR-0109"), "{notice}");
        }
    }

    #[test]
    fn same_wording_scores_are_not_flagged() {
        // Reordered same words (0.1354 is below the floor by design), one word changed, verbatim.
        for score in [0.7553_f32, 1.0] {
            assert!(low_confidence_notice(true, Some(score), DEFAULT_CONFIDENCE_FLOOR).is_none());
        }
    }

    #[test]
    fn the_floor_itself_is_not_low_confidence() {
        // Boundary: `>=` the floor clears it. Off-by-one here would flag every exact-floor score.
        let notice = low_confidence_notice(true, Some(0.15), DEFAULT_CONFIDENCE_FLOOR);
        assert!(notice.is_none(), "{notice:?}");
    }

    #[test]
    fn a_disabled_floor_says_nothing() {
        assert!(low_confidence_notice(true, Some(0.001), 0.0).is_none());
        // Not a business rule to allow negatives, but the notice must not fire on nonsense.
        assert!(low_confidence_notice(true, Some(0.001), -1.0).is_none());
    }

    #[test]
    fn hybrid_and_empty_result_sets_say_nothing() {
        assert!(low_confidence_notice(false, Some(0.001), DEFAULT_CONFIDENCE_FLOOR).is_none());
        assert!(low_confidence_notice(true, None, DEFAULT_CONFIDENCE_FLOOR).is_none());
    }

    #[test]
    fn top_score_finds_the_best_value_wherever_it_sits() {
        assert_eq!(super::top_score(std::iter::empty()), None);
        assert_eq!(super::top_score([0.4_f32]), Some(0.4));
        // Best first, best last, best in the middle: a `>=`/`<` flip shows up in one of these.
        assert_eq!(super::top_score([0.9_f32, 0.2, 0.1]), Some(0.9));
        assert_eq!(super::top_score([0.1_f32, 0.2, 0.9]), Some(0.9));
        assert_eq!(super::top_score([0.1_f32, 0.9, 0.2]), Some(0.9));
        // Ties must not reset the maximum to a later, smaller comparison result.
        assert_eq!(super::top_score([0.5_f32, 0.5, 0.3]), Some(0.5));
    }

    #[test]
    fn the_notice_names_the_measured_score_and_the_floor() {
        let notice = low_confidence_notice(true, Some(0.0576), DEFAULT_CONFIDENCE_FLOOR)
            .expect("paraphrase is low confidence");
        assert!(notice.contains("0.0576"), "{notice}");
        assert!(notice.contains("0.15"), "{notice}");
        assert!(notice.contains("--confidence-floor 0"), "{notice}");
    }
}
