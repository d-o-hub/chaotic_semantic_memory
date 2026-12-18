# ADR-0110: One CLI Dispatcher, Two Thin Binary Shims

## Status

Accepted (2026-12-17). Refactor with no behaviour change: it moves the CLI's argument→handler
dispatch from two binary targets into the library. The two `csm` binaries and both distribution
paths stay.

## Context

The workspace builds **two binary targets named `csm`**:

- `src/bin/csm.rs` — the root facade, `required-features = ["cli"]`, `doc = false` since #905
  (rustdoc refuses the duplicate document output path).
- `crates/csm-cli/src/main.rs` — the publishable CLI crate, which is how `cargo install csm-cli`
  and the npm CLI channel get a binary.

Both are **copies of the same 247/250-line program**: the same imports, the same 30
`Commands::*` arms, the same `resolve_database_path` priority ladder, the same tracing/colour
setup, the same exit-code mapping. A full `diff` of the two files returns a file-level
`#![allow(clippy::unwrap_used, expect_used, panic)]` and one rustfmt difference in a closure, and
nothing else. Everything those 247 lines call already lives in the library
(`chaotic_semantic_memory::cli`); only the glue was duplicated.

Two consequences followed, and both were measured:

1. **Drift is free.** A new subcommand has to be wired in two files, and no gate compares them —
   the copies stayed identical by attention, not by construction.
2. **`--bin csm` is ambiguous.** `cargo build --bin csm` matches both packages, prints two
   `output filename collision` warnings (including one for `.dwp`), and leaves
   `target/debug/csm` as whichever finished last. Measured 2026-12-17: two warnings on a clean
   touch, and one build that failed with no error line of its own. `validate.sh` itself used the
   unqualified form, and `scripts/test-skill-memory-doc.sh`'s error message told the developer to
   run it.

## Decision

1. **The dispatcher moves into the library** as `src/cli/entry.rs` (behind the existing
   `#[cfg(all(not(target_arch = "wasm32"), feature = "cli"))]` on `pub mod cli`). It exposes
   `entry::main() -> std::process::ExitCode`, which parses, initialises tracing, dispatches and
   maps the result, exactly as each binary did.
2. **Both binaries become shims** — 5 and 12 lines, calling `entry::main()`. `csm-cli` keeps a
   `#[cfg(not(feature = "cli"))]` fallback so a no-feature build still says how to get a CLI
   instead of failing to link.
3. **Neither binary is removed.** They serve different channels (`cargo install --path .` from the
   workspace root versus `cargo install csm-cli`/npm), and collapsing them is a distribution
   decision with its own evidence, not a refactor side effect.
4. **Every `--bin csm` invocation names its package**, and `validate.sh` gains a sensor: it greps
   `scripts/` and `.github/workflows/` for an unqualified `--bin csm` (skipping comment lines and
   its own line) and fails with the offending lines. `ci.yml` already did this; the rule is now
   checked instead of remembered.

## Consequences

- One `Commands::*` arm list. A new subcommand cannot be wired into one binary and forgotten in
  the other, because there is nothing to wire twice.
- The `#![allow(clippy::unwrap_used, expect_used, panic)]` that `csm-cli`'s copy needed is gone
  with the copy: the glue lives in the library, which forbids those.
- 497 lines of duplicated glue become 249 lines plus two shims (266 total). `cargo build --bin
  csm` still collides — the ambiguity is inherent in two targets sharing a name — which is why the
  sensor covers invocations rather than the manifests.
- `cargo doc` is unaffected: the root target keeps `doc = false` from #905, and the shared code is
  now documented once, in the library.
- Behaviour is unchanged by construction, and checked end to end: the page fixture executes 14
  documented commands through the binary (11 cases green), `cli_parity` passes, and a command
  matrix (inject/query/get/stats/probe/completions/export plus the error path's exit code 3) was
  run against the built shim.

## Alternatives rejected

- **Delete the root facade bin.** `cargo install --path . --features cli` — the canonical command
  in `dist-channel-selection` and the book — would stop producing a binary, so the refactor would
  silently break a documented install path.
- **Delete `csm-cli`'s bin (or the crate).** It is the publishable CLI channel (`cargo install
  csm-cli`, npm `@d-o-hub/csm` postinstall); removing it is a release decision, not a cleanup.
- **Rename one binary.** It changes what users invoke (`csm`), or leaves a second name nobody
  asked for; the duplicate output path also has to stay handled either way (`doc = false`).
- **Make `csm-cli` a `lib` + thin bin.** It would have to depend on a library that is already the
  root crate, i.e. the same two-crate shape with an extra indirection.
