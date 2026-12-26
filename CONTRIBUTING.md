# Contributing

## First stop for repository rules

The operative workflow — gates, state files, merge discipline — lives in
[AGENTS.md](AGENTS.md); every session (human or agent) reads it first. The
two mandatory local gates are `./scripts/validate.sh` (fmt, clippy
`-D warnings`, tests, `cargo deny`, ADR parity, generated-artifact drift
checks) and `./scripts/harness-check.sh all`. Commits must pass
[commitlint](commitlint.config.cjs) with the scopes enumerated there (run
`npx commitlint --from origin/main --to HEAD --verbose` before pushing), and
merges are one PR at a time, squash-only, from a green current head — every
PR is reviewed under the roast discipline first. The CI surface is mapped in
[agents-docs/ci-workflows.md](agents-docs/ci-workflows.md); the operating
skills live in `.agents/skills/`.

## Development Setup

### Nix (Recommended)

This project provides a `flake.nix` for a reproducible development environment.

```bash
# Enter the development shell with all tools pinned (Rust, WASM, Node.js)
nix develop
```

### Manual Setup

```bash
# Install Rust 1.88+ (edition 2024)
rustup install stable

# Install components
rustup component add rustfmt clippy

# Install WASM target (optional)
rustup target add wasm32-unknown-unknown

# Set up the repository's canonical hooks
scripts/install-hooks.sh
```

## Code Standards

- Format: `cargo fmt`
- Lint: `cargo clippy --all-targets --all-features -- -D warnings`
- Max 500 LOC per source file
- All public APIs return `Result<T, Error>`
- Use `libsql` (never `turso-client`)
- Gate WASM threading with `#[cfg(not(target_arch = "wasm32"))]`
- No hardcoded magic numbers — use named constants

## Resource-Constrained Rust Validation

When the full workspace test/link step exceeds available memory, run the
bounded-memory Rust path:

```bash
scripts/validate-low-memory.sh
```

It uses one Cargo job, disables debug info and incremental compilation, runs
workspace-wide all-feature Clippy, then tests every workspace package and target
separately. `set -e` propagates every compile, test, or linker failure. This is
not a replacement for `scripts/validate.sh` or `scripts/harness-check.sh all`;
it does not run their non-Cargo gates.

## Commit Conventions

We use [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<scope>): <description>

<body>
```

| Type | Purpose | Version Bump |
|------|---------|-------------|
| `feat` | New feature | Minor |
| `fix` | Bug fix | Patch |
| `perf` | Performance | Patch |
| `docs` | Documentation | None |
| `test` | Testing | None |
| `chore` | Maintenance | None |
| `ci` | CI/CD | None |

Breaking changes: add `!` after type (e.g., `feat!:`) or include `BREAKING CHANGE:` in body.

## Validation

Run all gates before committing:

```bash
scripts/validate.sh
```

Or individually:

```bash
cargo check --all-targets --all-features
cargo test --all-features
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
```

## Testing

```bash
# All tests
cargo test --all-features

# Benchmarks
cargo bench --bench benchmark
cargo bench --bench binary_benchmark              # BHVec10240::hamming direct dispatch
cargo bench --bench graph_candidates_benchmark    # graph candidate retrieval path

# Mutation testing
scripts/mutation_test.sh fast

# Property-based tests
cargo test --test property_based
```

## Profiling

To profile the application with `perf` or `flamegraph` while maintaining release-level optimizations, use the
`profiling` profile:

```bash
# Build with profiling symbols preserved
cargo build --profile profiling

# Run with perf
perf record --call-graph dwarf ./target/profiling/csm
```

This profile inherits from `release` but preserves debug symbols (`debug = 1`) and disables stripping.

## Pull Request Process

1. Create a feature branch from `main`
2. Follow commit conventions above
3. Run `scripts/validate.sh` locally
4. Update `CHANGELOG.md` under `[Unreleased]` if applicable
5. Open PR — CI will run automatically
6. Ensure all CI checks pass

## Release Process

Releases are managed by the repository's release scripts and GitHub Actions.
Do not push release tags from an unreviewed local branch; `main` is protected.

### 1. Preparation

Ensure your workspace is clean and the reviewed release commit is on `main`.

### 2. Validation

Run the validation gates to ensure the project is in a releasable state:

```bash
scripts/validate.sh
```

### 3. Release Dry-run

Verify the release process without making any changes:

```bash
scripts/release-manager.sh full X.Y.Z --dry-run
```

### 4. Execute Release

Perform the release. This will bump the version, update `CHANGELOG.md` using `git-cliff`, sync versions across the
codebase, create a git tag, and push to GitHub.

```bash
scripts/release-manager.sh full X.Y.Z --yes
```

### 5. Distribution

After the reviewed commit lands on `main`, the release workflow is triggered by
successful completion of the matching CI workflow. GitHub Actions then:

1. Build and publish workspace crates to crates.io.
2. Build and publish WASM bindings to npm.
3. Build and publish the CLI to npm.
4. Create a GitHub Release with binaries for all supported platforms (managed by `cargo-dist`).

See [book/src/release.md](book/src/release.md) for the current workflow and
[ADR-0042](plans/adr/0042-release-automation-v010.md) for historical details.

## Security

- Never commit API tokens or secrets
- Report vulnerabilities via [GitHub Security Advisories](https://github.com/d-o-hub/chaotic_semantic_memory/security/advisories/new)
- See [SECURITY.md](SECURITY.md) for full policy
