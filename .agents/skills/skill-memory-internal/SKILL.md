---
name: skill-memory-internal
description: Internal dogfooding skill for storing and recalling engineering context through the csm CLI during day-to-day development.
---

# Internal Skill Memory (Dogfooding)

Use this skill when you want agents to persist operational context while implementing, fixing, testing, or planning.

## Purpose

- Keep short-lived engineering memory in a local CSM database.
- Record decisions, failures, and successful patterns in a reusable format.
- Improve continuity across multi-step tasks without external dependencies.

## Scope

- Internal development workflows in this repository.
- Fast write/read cycles during coding sessions.
- Not intended as a portability or compliance skill.

## Write the observation, or recall cannot find it

`inject` defaults to `--vector-source random`: the concept is retrievable by id
and by nothing else. Measured 2026-12-08, three concepts written that way —
`query "release tag gate changelog ordering"` scored the topically exact
`skill::fix::release::tag-gate-changelog-order` at `0.004`, while a concept
written with `--vector-source text` scored `0.600`. Always pass
`--vector-source text -t "<observation>"`.

`probe` takes a **concept id** and returns its graph neighbours; it is not a text
search (a prose argument exits non-zero with `concept '<text>' not found`). Text
similarity is `query "<prose>"`. Encode ids as
`skill::<area>::<category>::<slug>` so `probe` links stay readable.

`scripts/test-skill-memory-doc.sh` executes every `bash` block on this page
against a temporary database, so a command that no longer exists fails the gate
instead of misleading the next session.

## Required Environment

```bash
export CSM_MEMORY_DB=".agents/csm-memory/skill-memory.db"
mkdir -p "$(dirname "$CSM_MEMORY_DB")"
```

## Remember

```bash
csm --database "$CSM_MEMORY_DB" inject \
  "skill::fix::error-resolution::load-merge-overwrite" \
  --vector-source text \
  -t "load_merge skips a conflicting on-disk entry instead of overwriting it" \
  --metadata '{"operation":"error_resolution","context":"load_merge conflict policy","result":"skip-on-conflict","timestamp":"2026-12-08"}'
```

## Recall by wording, not by meaning

The text encoder is a **position-sensitive bag of hashed tokens**
(`crates/csm-core-lib/src/encoder.rs`): lowercase, split on whitespace, hash each token, permute
it by its position, bundle. There is no stemming, no synonymy and no n-gram overlay, and word
order changes the vector by construction. A semantic score therefore measures **shared wording**,
and this page promised semantic recall until ADR-0109 measured otherwise on `6edfec6b`:

| query | top score |
|---|---|
| the stored sentence, verbatim | 1.0000 |
| one word changed | 0.7553 |
| the same words, reordered | 0.1354 |
| the stored sentence's own recall phrase — **correct** hit | 0.1084, 0.0963 |
| an unrelated concept in the same database — **wrong** hit | 0.0816 |
| a paraphrase — **correct** hit | 0.0576, 0.0541 |
| an unrelated concept, same domain — **wrong** hit | 0.0566 |

Correct and wrong hits **interleave** in `0.054..0.109`, so no threshold separates them: read a
score as "how much of my wording is in there", never as "is this the concept I meant". Below
`0.15` the CLI now prints `low confidence` on stderr and still shows the ranking, because a floor
that hides the unrelated `0.0816` also hides the correct `0.0963`
(`src/cli/commands/query_confidence.rs` carries the table and the reasoning). Silence it with
`--confidence-floor 0`; filter on a score you chose with `--min-score`.

Long text makes it worse, because every token's contribution is diluted: a 300-character
observation scored `0.393` against its own opening phrase, while a one-sentence observation scored
`1.000` against its identical text. **Write one short sentence with `-t`** and recall it with the
words it uses.

`query` is hybrid (semantic + keyword) unless told otherwise, so a keyword hit on the metadata can
return the concept while the vector itself is noise. `--semantic-only` asks the vector alone; use
it when the question is whether the vector carries the *wording*:

```bash
csm --database "$CSM_MEMORY_DB" query "load merge overwrite policy" -k 5 --output-format json
csm --database "$CSM_MEMORY_DB" query "load merge overwrite policy" -k 5 --semantic-only --output-format json
```

## Recall by id (neighbours)

```bash
csm --database "$CSM_MEMORY_DB" probe "skill::fix::error-resolution::load-merge-overwrite" -k 5 --output-format json
```

## Link patterns

```bash
csm --database "$CSM_MEMORY_DB" inject \
  "skill::test::regression::load-merge-no-overwrite" \
  --vector-source text \
  -t "regression test asserts load_merge keeps the on-disk concept" \
  --metadata '{"operation":"test_case","context":"load_merge conflict policy","result":"asserts no overwrite","timestamp":"2026-12-08"}'
csm --database "$CSM_MEMORY_DB" associate \
  "skill::fix::error-resolution::load-merge-overwrite" \
  "skill::test::regression::load-merge-no-overwrite" \
  -s 0.9
```

## Operational Rules

- Write only concrete observations and outcomes.
- Include enough metadata to replay context (`operation`, `context`, `result`, `timestamp`).
- Verify the write at database level, not from the inject exit code alone: `stats` reports the concept count, and
  `query`/`probe` must return the new id.
- Always pass `--database "$CSM_MEMORY_DB"`. Omitting it falls back to git-local storage (`.git/memory-index/csm.db`,
  per-clone) while still printing `✓ concept injected`, so the write reports success and the shared page database does
  not change (measured 2026-12-21: three such writes left `.agents/csm-memory/skill-memory.db` at 41 concepts and added
  their rows to the existing per-clone `.git/memory-index/csm.db`, which already held a 2026-12-04 entry).
  `scripts/test-skill-memory-doc.sh` catches this only because its `stats`/`get` assertions read the redirected
  database.
- Keep this memory local and non-sensitive (`.agents/csm-memory/` is gitignored).

## Quick Validation

```bash
csm --database "$CSM_MEMORY_DB" inject "skill::internal::smoke::$(date +%s)" --vector-source text -t "smoke test writes one concept and reads it back" --metadata '{"smoke":true}'
csm --database "$CSM_MEMORY_DB" query "smoke test reads a concept back" -k 1 --output-format json
csm --database "$CSM_MEMORY_DB" stats
```

Both reads must succeed, and `stats` must report at least one concept stamped
after the inject. No concepts at all means the write went to a different
database — check `CSM_MEMORY_DB` and `--database`.
