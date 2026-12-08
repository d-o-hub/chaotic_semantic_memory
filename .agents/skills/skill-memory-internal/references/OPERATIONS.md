# Internal Memory Operations

Use these commands for quick internal memory loops. Every block below is
executed by `scripts/test-skill-memory-doc.sh` against a temporary database, so
it has to keep working with the shipped binary.

## Setup

```bash
export CSM_MEMORY_DB=".agents/csm-memory/skill-memory.db"
mkdir -p "$(dirname "$CSM_MEMORY_DB")"
```

## Save

`--vector-source text -t "<observation>"` is what makes the concept findable by
`query`; without it `inject` stores a random vector (`--vector-source random` is
the default) and only id-based `probe` works.

```bash
csm --database "$CSM_MEMORY_DB" inject \
  "skill::impl::decision::fixture-decision" \
  --vector-source text \
  -t "decision accepted: keep the derived counter as the single source of truth" \
  --metadata '{"operation":"decision","result":"accepted"}'
```

## Load

```bash
csm --database "$CSM_MEMORY_DB" query "decision accepted single source of truth" -k 5 --output-format json
```

## Inspect one concept

`probe` takes the concept id, not a phrase.

```bash
csm --database "$CSM_MEMORY_DB" probe "skill::impl::decision::fixture-decision" -k 5 --output-format json
```

## Archive (soft)

```bash
csm --database "$CSM_MEMORY_DB" inject \
  "skill::archive::pointer::fixture-decision" \
  --vector-source text \
  -t "archived: skill::impl::decision::fixture-decision superseded" \
  --metadata '{"status":"archived","target":"skill::impl::decision::fixture-decision"}'
```

## Delete

`csm delete <concept-id>` hard-deletes; prefer the archive marker above when the
provenance matters.

```bash
csm --database "$CSM_MEMORY_DB" delete "skill::archive::pointer::fixture-decision"
```
