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

## Recall by meaning

`query` is hybrid (semantic + keyword) unless told otherwise, so a keyword hit
on the metadata can return the concept while the vector itself is noise. Use
`--semantic-only` when the question is whether the vector carries the meaning:
measured on the concepts this page writes, `0.108` semantic against `0.011` for
a random-vector concept in the same database.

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
- Verify the write at database level, not from the inject exit code alone: `stats` reports the concept count, and `query`/`probe` must return the new id.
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
