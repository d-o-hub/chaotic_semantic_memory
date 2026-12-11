//! Differential audit of the incremental index (#audit).
//!
//! The main test module covers hand-written scenarios. This module asks a
//! different question: does the *incrementally maintained* index — after an
//! arbitrary interleaving of `add_document`, `remove_document`, and re-adds —
//! agree with a from-scratch BM25 computation over the same document set?
//!
//! Removals are the risky half. `remove_document_at` keeps postings, the
//! document vector, the id map, and `total_length` consistent by swapping the
//! last document into the freed slot and rewriting every posting index that
//! pointed at it; a single missed rewrite silently mis-attributes term
//! frequencies to the wrong document, which scores plausibly and ranks wrongly.
//! The scenario is deterministic (a fixed xorshift seed) so a failure is
//! reproducible.

use std::collections::HashMap;

use super::{Bm25Config, Bm25Index};

/// The vocabulary the audit draws from; small so terms collide often.
const VOCAB: [&str; 6] = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];

/// Deterministic xorshift64* so a failing run reproduces exactly.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next() % bound as u64) as usize
    }

    /// A token list of `0..=6` terms drawn from [`VOCAB`].
    fn tokens(&mut self) -> Vec<&'static str> {
        let length = self.below(7);
        (0..length)
            .map(|_| VOCAB[self.below(VOCAB.len())])
            .collect()
    }
}

/// A document set the index is expected to mirror.
type Docs = Vec<(String, Vec<&'static str>)>;

/// Scores every document from scratch with the same BM25 variant the index
/// implements: `idf = ln(N + 1) - ln(df + 0.5)`, `k1 = 1.2`, `b = 0.75`.
fn reference(docs: &Docs, query: &[&str]) -> Vec<(String, f32)> {
    if docs.is_empty() || query.is_empty() {
        return Vec::new();
    }
    let config = Bm25Config::default();
    let n = docs.len() as f32;
    let total: usize = docs.iter().map(|(_, tokens)| tokens.len()).sum();
    let avgdl = total as f32 / n;
    let mut per_term: Vec<(&str, f32)> = Vec::new();
    for term in query {
        if per_term.iter().any(|(seen, _)| seen == term) {
            continue;
        }
        let df = docs
            .iter()
            .filter(|(_, tokens)| tokens.contains(term))
            .count();
        if df == 0 {
            continue;
        }
        let idf = (n + 1.0).ln() - (df as f32 + 0.5).ln();
        if idf > 0.0 {
            per_term.push((term, idf));
        }
    }
    let mut scored: Vec<(String, f32, usize)> = docs
        .iter()
        .enumerate()
        .filter_map(|(index, (id, tokens))| {
            let mut score = 0.0_f32;
            for (term, idf) in &per_term {
                let tf = tokens.iter().filter(|token| *token == term).count();
                if tf == 0 {
                    continue;
                }
                let tf = tf as f32;
                let norm = config.k1 * (1.0 - config.b)
                    + config.k1 * config.b * tokens.len() as f32 / avgdl;
                score += idf * (config.k1 + 1.0) * tf / (tf + norm);
            }
            (score > 0.0).then(|| (id.clone(), score, index))
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .1
            .total_cmp(&left.1)
            .then_with(|| left.2.cmp(&right.2))
    });
    scored
        .into_iter()
        .map(|(id, score, _)| (id, score))
        .collect()
}

/// Whether two ranked lists carry the same documents with the same scores.
///
/// Ties are equal-scored by definition, and the index breaks them by storage
/// slot while the reference breaks them by insertion order, so the comparison is
/// by score and identity, never by position: an audit that fails on a tie order
/// says nothing about correctness.
fn agrees(actual: &[(String, f32)], expected: &[(String, f32)]) -> bool {
    if actual.len() != expected.len() {
        return false;
    }
    let mut actual = actual.to_vec();
    let mut expected = expected.to_vec();
    actual.sort_by(|left, right| left.0.cmp(&right.0));
    expected.sort_by(|left, right| left.0.cmp(&right.0));
    actual
        .iter()
        .zip(expected)
        .all(|((left_id, left_score), (right_id, right_score))| {
            left_id == &right_id && (left_score - right_score).abs() <= 1e-4
        })
}

#[test]
fn the_incremental_index_agrees_with_a_from_scratch_scorer() {
    let mut rng = Rng::new(0x5EED_1234_ABCD_0001);
    let mut index = Bm25Index::new();
    let mut docs: Docs = Vec::new();
    for step in 0..400 {
        let id = format!("doc{}", rng.below(12));
        match rng.below(3) {
            0 => {
                // Remove, whether or not the id is present.
                index.remove_document(&id);
                docs.retain(|(existing, _)| existing != &id);
            }
            _ => {
                let tokens = rng.tokens();
                index.add_document(&id, &tokens);
                docs.retain(|(existing, _)| existing != &id);
                docs.push((id, tokens));
            }
        }
        assert_eq!(index.len(), docs.len(), "step {step}: document count");
        let query: Vec<&str> = (0..rng.below(3) + 1)
            .map(|_| VOCAB[rng.below(VOCAB.len())])
            .collect();
        let expected = reference(&docs, &query);
        let actual = index.search(&query, 100);
        assert!(
            agrees(&actual, &expected),
            "step {step}: query {query:?} disagrees with the reference\n\
             index:     {actual:?}\n\
             reference: {expected:?}\n\
             documents: {docs:?}"
        );
    }
}

#[test]
fn removals_leave_every_index_structure_consistent() {
    let mut rng = Rng::new(0x5EED_1234_ABCD_0002);
    let mut index = Bm25Index::new();
    let mut docs: HashMap<String, Vec<&'static str>> = HashMap::new();
    for _ in 0..200 {
        let id = format!("doc{}", rng.below(8));
        if rng.below(4) == 0 {
            index.remove_document(&id);
            docs.remove(&id);
        } else {
            let tokens = rng.tokens();
            index.add_document(&id, &tokens);
            docs.insert(id, tokens);
        }
        // A removed id must never surface again: postings are keyed by document
        // index, and a stale entry would score the *swapped* document's slot.
        for (returned, score) in index.search(&VOCAB, 1_000) {
            assert!(
                docs.contains_key(&returned),
                "search returned removed document {returned} (score {score})"
            );
        }
        let live_length: usize = docs.values().map(Vec::len).sum();
        let observed_avg = index.avg_doc_length();
        let expected_avg = if docs.is_empty() {
            0.0
        } else {
            live_length as f32 / docs.len() as f32
        };
        assert!(
            (observed_avg - expected_avg).abs() <= 1e-4,
            "average document length {observed_avg} must follow the live document set \
             ({live_length} tokens over {} documents)",
            docs.len()
        );
        assert_eq!(index.len(), docs.len());
    }
}
