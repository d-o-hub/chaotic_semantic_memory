# Architecture Diagrams

This directory contains architecture documentation using a **two-tier approach** optimized for both LLM APIs and human developers.

## Two-Tier Architecture

### Tier 1: Structured YAML (For LLMs)

**File**: `context.yaml`

Machine-optimized context with:

- Pure semantic data (no markup)
- Structured constraints, modules, skills
- Data flow definitions
- Validation gates
- Performance targets

### Tier 2: Visual Diagram (For Humans)

**File**: `agents-context.drawio`

Visual representation of AGENTS.md context with:

- Color-coded sections (Mission, Constraints, Skills, Gates)
- Relationship arrows showing workflow
- Spatial layout for quick scanning
- Exportable to PNG/PDF

## For LLM APIs

Use Python 3 and PyYAML from the repository root.

```bash
python3 scripts/generate_llm_context.py --format yaml
```

The command writes the complete document to stdout. The checked-in YAML holds
architecture and policy. Format 2 adds live fields during generation only.
Read `current_status.total_tests` as a source inventory of Rust test functions.
Parameterized cases and feature selection can change the number actually run.
The generator omits `tests_passing` and `performance_gates`. Use the test and
benchmark output for the commit being reviewed. For main CI, run
`scripts/goap-orchestrator.sh status`.

The LOC check covers regular Rust files in `src/` and `crates/`, skipping
`target/`. Skill categories come from the generated catalog. The ADR file
count under `plans/adr/`, unique IDs across `plans/adr/` and `docs/adr/`, and registry rows can differ because multiple
files may share an ID and a superseded decision may have no file.

Example understanding:

```yaml
constraints:
  hard:
    - name: max_loc_per_file
      value: 500
    - name: database_libsql
      value: "libsql"
      forbidden: "turso-client"
```

## For Human Developers

**Primary source**: `agents-context.drawio`

View in draw.io:

1. Open [draw.io](https://app.diagrams.net)
2. File → Open From → Device
3. Select `agents-context.drawio`

## Files

| File | Purpose | Audience |
|------|---------|----------|
| `context.yaml` | Structured context | LLM APIs |
| `agents-context.drawio` | AGENTS.md visual guide | Humans |
| `arch.drawio` | Module architecture | Both |
| `high-level-arch.drawio` | System overview | Both |

## Validation

```bash
python3 tests/validate_llm_context.py
bash scripts/test-validate-llm-context.sh
```

The validator checks generated context, source limits and referenced files.
The fixture changes the tree without refreshing the template and exercises
missing inputs, stale declarations and oversized files.

---

*This two-tier approach ensures both machines and humans can understand the codebase effectively.*
