# CLI Usage

The `csm` binary provides command-line access to the memory system.

## Installation

```bash
cargo install chaotic_semantic_memory --features cli
```

## Commands

### inject

Inject a new concept:

```bash
# Random vector
csm inject my-concept --database csm_memory.db

# Vector from file
csm inject my-concept --from-file vector.bin --database memory.db

# Vector from stdin
echo "vector data" | csm inject my-concept --vector-source stdin --database memory.db

# With metadata
csm inject my-concept --metadata '{"key":"value"}' --database memory.db
```

### probe

Find similar concepts:

```bash
# By concept ID
csm probe my-concept -k 10 --database csm_memory.db

# Output as JSON
csm probe my-concept -k 10 --output-format json --database memory.db
```

### query

Text-based similarity search (encodes text and finds similar concepts):

```bash
# Hybrid search (keyword + semantic)
csm query "machine learning neural networks" -k 10 --database csm_memory.db

# Semantic-only HDC search. The text vector matches wording, not meaning: below the
# 0.15 confidence floor the CLI prints `low confidence` on stderr (ADR-0109).
csm query "machine learning" --semantic-only -k 5 --database memory.db

# Keyword-only BM25 search
csm query "exact term match" --keyword-only -k 5 --database memory.db

# With minimum score threshold
csm query "AI concepts" -k 10 --min-score 0.5 --database memory.db

# Compact output (trim long text)
csm query "long document content" --compact -k 5 --database memory.db

# Code-aware encoding for source code
csm query "fn process_data" --code-aware -k 5 --database memory.db
```

### index-dir

Index Markdown files from a directory into memory:

```bash
# Index all markdown files in a directory
csm index-dir -g "docs/**/*.md" --database csm_memory.db

# Index with multiple glob patterns
csm index-dir -g "src/**/*.md" -g "book/**/*.md" --database memory.db

# Index code files with code-aware encoding
csm index-dir -g "src/**/*.rs" --code-aware --database memory.db

# Control heading chunking level (default: 2 for ## sections)
csm index-dir -g "docs/**/*.md" --heading-level 3 --database memory.db
```

**Important**: `index-dir` requires `--glob <PATTERN>` (not a direct path).
Concept IDs follow format: `md:<path>:<heading_level>:<chunk_index>`

### index-jsonl

Index JSONL file content into memory:

```bash
# Index from JSONL file
csm index-jsonl --file data.jsonl --database csm_memory.db

# Each line must be valid JSON with 'id' and optional 'text'/'metadata' fields
```

### associate

Create associations:

```bash
csm associate source target --strength 0.8 --database csm_memory.db
```

### export

Export memory state:

```bash
# JSON format
csm export --output backup.json --database csm_memory.db

# Binary format (smaller)
csm export --output backup.bin --format binary --database csm_memory.db
```

### import

Import memory state:

```bash
# Replace existing
csm import backup.json --database csm_memory.db

# Merge with existing
csm import backup.json --merge --database memory.db
```

### completions

Generate shell completions:

```bash
# Bash
csm completions bash > ~/.local/share/bash-completion/completions/csm

# Zsh
csm completions zsh > ~/.zsh/completions/_csm

# Fish
csm completions fish > ~/.config/fish/completions/csm.fish

# PowerShell
csm completions powershell > $HOME\.config\powershell\completions\csm.ps1
```

## MCP Server

The MCP server defaults to stdio for desktop clients. Streamable HTTP supports
the current stateless `2026-07-28` protocol and keeps negotiated legacy sessions
only for older clients:

```bash
# Desktop/client stdio
csm mcp serve

# Local Streamable HTTP
csm --database memory.db mcp serve \
  --transport streamable-http \
  --bind 127.0.0.1:8765
```

Non-loopback binds fail unless `CSM_MCP_BEARER_TOKEN` is set. Configure the
HTTP `Host` allowlist with repeatable `--allowed-host` values. Present browser
`Origin` headers are rejected unless explicitly allowed with `--allowed-origin`.
The token is read only from the environment, never a command-line argument, and
is redacted from `McpConfig` debug output.

The server speaks plain HTTP; direct network binds require a trusted TLS
terminating proxy. Keep the process behind that proxy, restrict its network
reachability, and require authentication at the proxy as well. Browser requests
need an explicit origin allowlist.

```bash
export CSM_MCP_BEARER_TOKEN="$(openssl rand -hex 32)"
csm --database memory.db mcp serve \
  --transport streamable-http \
  --bind 192.0.2.10:8765 \
  --allowed-host memory.example \
  --allowed-origin https://app.example
```

## Output Formats

| Format | Flag | Description |
|--------|------|-------------|
| Table | `--output-format table` | Human-readable table (default) |
| JSON | `--output-format json` | Machine-parseable JSON |
| Quiet | `--output-format quiet` | IDs/results only, suitable for scripts |

The `query` command also accepts `--compact` to trim long result text; it is a
query flag, not an output-format value.

### `import` and `export` JSON result objects

`import` and `export` print **exactly one** JSON object per successful
invocation, so the whole of stdout is a single JSON text and parses in one call
(`serde_json::from_slice`, `jq .`, `json.load(sys.stdin)`):

```bash
csm --output-format json export -o backup.json | jq -r '.exported'
```

| Command  | Fields                                                       |
| -------- | ------------------------------------------------------------ |
| `export` | `status`, `message`, `exported`, `path`, `warnings`          |
| `import` | `status`, `message`, `imported`, `path`, `merge`, `warnings` |

`status` is `success` and `message` is the human sentence the table output shows.
`warnings` is always an array — empty when nothing was reported — and carries
what used to be a separate warning line:

```json
{"status":"success","message":"exported 0 concepts to backup.json","exported":0,"path":"backup.json","warnings":["exporting empty memory state"]}
{"status":"success","message":"imported 2 concepts from backup.json","imported":2,"path":"backup.json","merge":false,"warnings":["existing state cleared before import"]}
```

A failed `import` writes nothing to stdout: the error goes to stderr and the
process exits with `3` (input error). Table output keeps stdout empty and reports
progress on stderr, and `--output-format quiet` prints nothing at all.

`import --dry-run` also prints exactly one object, with its own preview fields
(`dry_run`, `namespace`, `mode`, `format`, `path` and the before/after counts) and
without `status`, `message` or `warnings`.

#### Migrating scripts that consumed the multi-line output

Before this contract a successful run printed a `{"status":"success",…}` object,
then a payload object holding `exported`/`imported`, `path` and `merge`; an empty
export or a replacing import printed a `{"status":"warning",…}` object first.
Parsers that took the last line or joined every line must change:

- Parse stdout once. `tail -1`, `sed -n '$p'` and `grep '"exported"'` no longer
  isolate the payload — the counts, `path` and `merge` moved into the single
  object that also carries `status` and `message`. Names and types are unchanged.
- Replace `tail -1 | jq '.exported'` with `jq '.exported'` (same for `imported`,
  `path` and `merge`).
- Read warnings from the `warnings` array instead of a separate
  `{"status":"warning"}` line; an empty array means the run reported none.

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Configuration error |
| 2 | Database error |
| 3 | Input error |
| 4 | Output error |
| 5 | Validation error |
| 6 | Memory error |
| 7 | I/O error |
| 255 | Unknown error |
