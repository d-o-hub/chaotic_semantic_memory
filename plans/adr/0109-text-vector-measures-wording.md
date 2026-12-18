# ADR-0109: The Text Vector Measures Wording, and the CLI Says So Instead of Filtering

## Status

Accepted (2026-12-17). Changes `csm query` output (an advisory notice on stderr) and the
documented contract of `--semantic-only`. No stored vector, dataset or index changes.

## Context

`TextEncoder` (`crates/csm-core-lib/src/encoder.rs`) is a **position-sensitive bag of hashed
tokens**: lowercase, `split_whitespace`, one FNV-1a-hashed `HVec10240` per token, each permuted by
its position (`permute(pos * position_stride)`, stride 1), then bundled. With the defaults
(`position_stride: 1`, `ngram_size: None`, `lowercase: true`, `code_aware: false` at `:88-96`)
there is no stemming, no synonymy and no character overlay, and word order changes the vector by
construction. Its doc comment nevertheless promised "**Similarity-preserving**: Similar texts
produce similar vectors", and `skill-memory-internal` documented "Recall by meaning" with
`--semantic-only` as the test of whether "the vector carries the meaning".

Measured 2026-12-17 on `6edfec6b`, `./target/debug/csm`, across two databases (a scratch DB with
one-sentence `-t` observations, and the throwaway DB the `skill-memory-internal` page builds):

| query | top score | correct hit? |
|---|---|---|
| the stored sentence, verbatim | 1.0000 | yes |
| one word changed | 0.7553 | yes |
| the same words, reordered | 0.1354 | yes |
| the page's own recall phrase | 0.1084, 0.0963 | yes |
| an unrelated concept in the same database | 0.0816 | **no** |
| a paraphrase | 0.0576, 0.0541 | yes |
| an unrelated concept, same domain | 0.0566 | **no** |
| an unrelated domain | 0.0068 | **no** |

Correct and incorrect hits **interleave** in `0.054..0.109`. The consequence is the decision
below: no threshold can separate them, because a floor that excludes the unrelated `0.0816` also
excludes the correct `0.0963`, and a floor low enough to keep the paraphrase `0.0541` keeps
everything. Length compounds it: a 300-character observation scored `0.393` against its own
opening phrase while a one-sentence observation scored `1.000` against identical text, because a
bundle of many tokens dilutes each one.

The failure is not the encoder's behaviour, which is coherent, but the **claim**: an agent told to
"recall by meaning" writes a paraphrase, receives a confident-looking number attached to an
unrelated concept, and cannot tell that from a real hit.

## Decision

1. **The documentation states the mechanism, not an aspiration.** `skill-memory-internal` says
   the encoder matches wording, gives the measured table, and tells the writer to use one short
   sentence and to recall it with the words it uses. `csm query --help` says the same at the flag.
2. **The CLI reports low confidence instead of filtering.** `--confidence-floor <SCORE>`
   (default `0.15`, `0` disables) makes `--semantic-only` print one line on **stderr** when the
   best score in the unfiltered result set is below the floor. The floor sits in the empty band
   between the highest paraphrase/noise score (`0.1084`) and the lowest same-words score
   (`0.1354`).
3. **The notice never removes a row.** `--min-score` remains the only filter, so a caller who
   wants the raw ranking keeps it (and `--confidence-floor 0` silences the advice). This is the
   part that departs from the issue that requested the work: it proposed refusing to report below
   the floor, and the measurement above shows that refusal would hide correct hits.
4. **Hybrid mode is not judged.** A hybrid score is a fusion of BM25 and vector similarity
   (`retrieval/hybrid.rs`), not a similarity on its own, so a floor on it would be meaningless in
   both directions — measured: an unrelated concept scored `0.8000` through a metadata keyword
   hit.
5. **The behaviour is pinned by the page's own fixture.** `scripts/test-skill-memory-doc.sh`
   asserts that a verbatim query is *not* flagged, that a paraphrase *is* flagged, that
   `--confidence-floor 0` silences it, and that no page claims semantic recall. `validate.sh`
   runs it.
6. **The encoder is out of scope.** Stemming, synonymy, n-gram defaults or order-invariant
   binding would invalidate every stored vector in `.agents/csm-memory/`, the ANN/scale evidence
   and the retrieval benchmarks, so it needs its own ADR with migration and measured evidence.

## Consequences

- A score below `0.15` is now visibly a wording measure, and the number beside a concept is no
  longer evidence of meaning on its own. Consumers that only read stdout (table or JSON array)
  are unaffected; consumers that parse stderr must tolerate a `warning: low confidence:` line.
- `src/cli/commands/query_confidence.rs` owns the threshold, the message and the measurement
  table, with unit tests in the lib target (the mutation gate's profile) for the boundary, the
  disabled floor, the hybrid exclusion and the empty result set.
- The fixture had to stop merging stderr into the JSON it parses (`2>&1` into a `.json` file is
  how a correct score becomes a `JSONDecodeError` once anything writes to stderr) — a real
  second-order defect this change exposed, fixed in the same diff.
- Recall of a *paraphrase* remains impossible, and the tool now says so at the moment it happens
  rather than in a document nobody reads at the moment of the query.

## Alternatives rejected

- **Filter below the floor (the requested behaviour).** Measured to hide correct hits: the
  unrelated `0.0816` and the correct `0.0963` are indistinguishable, so any threshold converts
  real recall into "no match" while a `0.082` wrong answer is already excluded. It also destroys
  the fixture's measurement path, which needs raw scores.
- **Exit non-zero when below the floor.** `query` returning nothing is a search result, not an
  error; scripts that iterate concepts would break, and the page fixture executes documented
  commands whose exit code must stay 0.
- **Raise the default `--min-score` instead of adding a flag.** It would silently change the
  semantics of every existing invocation (and of hybrid mode), and it conflates "what I asked to
  see" with "what the tool believes".
- **Rewrite the encoder now.** Invalidates every stored vector and all retrieval evidence; its own
  ADR, per decision 6.
