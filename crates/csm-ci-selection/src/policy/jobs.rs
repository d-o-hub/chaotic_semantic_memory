//! The declared job table: which change selects which job, and why.
//!
//! Split out of `policy.rs` when that file passed 400 lines: the table is data
//! a reviewer reads, while `policy.rs` holds the compiler and the classifier.
//! Tests in `policy_tests.rs` read this table directly, so the shipped decision
//! cannot drift from the documented one.

use super::{JobSpec, TrunkPolicy};

/// The seven outputs `detect-changes` publishes, in the order `ci.yml` declares
/// them. A job missing here is a job the workflow can never gate on names.
pub const JOBS: &[JobSpec<'static>] = &[
    JobSpec {
        name: "duckdb",
        why: "`test-duckdb` runs `cargo test -p csm-duckdb --all-features`, which \
              compiles csm-duckdb and the workspace crates it depends on",
        when_changed: &["crates/csm-duckdb/**"],
        excludes: &[],
        shared_inputs: true,
        trunk: TrunkPolicy::Always,
    },
    JobSpec {
        name: "wasm",
        why: "`wasm` checks csm-wasm for wasm32-unknown-unknown and runs the size gate \
              against the built package",
        when_changed: &[
            "crates/csm-wasm/**",
            "wasm/**",
            "scripts/build-wasm.sh",
            "scripts/check-wasm-freshness.sh",
            "scripts/wasm_size_gate.sh",
        ],
        excludes: &[],
        shared_inputs: true,
        trunk: TrunkPolicy::Always,
    },
    JobSpec {
        name: "fuzz",
        why: "`fuzz-build` runs `cargo check --manifest-path fuzz/Cargo.toml`, which \
              resolves the fuzz targets against the root crate",
        when_changed: &["fuzz/**"],
        excludes: &[],
        shared_inputs: true,
        trunk: TrunkPolicy::Always,
    },
    JobSpec {
        name: "mcp",
        why: "`mcp-feature` runs `cargo test -p chaotic_semantic_memory --features mcp`; \
              the MCP surface spans the server module, the CLI command and both \
              integration targets (issue #992: `src/cli/mcp.rs` and `tests/mcp*` were \
              not covered, so an MCP change skipped the job)",
        when_changed: &["src/mcp/**", "src/cli/mcp.rs", "tests/mcp*"],
        excludes: &[],
        shared_inputs: true,
        trunk: TrunkPolicy::Always,
    },
    JobSpec {
        name: "cli_cross",
        why: "`build-cli-cross` cross-builds the `csm` binary and `test-core-arm64` \
              runs its tests, so the CLI surface and the npm wrapper select it",
        when_changed: &[
            "src/bin/**",
            "src/cli/**",
            "crates/csm-cli/**",
            "cli-npm/**",
        ],
        excludes: &[],
        shared_inputs: true,
        trunk: TrunkPolicy::Always,
    },
    JobSpec {
        name: "mutation",
        why: "mutation evidence is required only where mutants can exist: production \
              Rust under `src/**` or `crates/*/src/**`, never tests, manifests or \
              tooling, and never on a push to main",
        when_changed: &[
            "src/**/*.rs",
            "crates/*/src/**/*.rs",
            "scripts/mutation_test.sh",
        ],
        excludes: &["**/tests/**", "**/tests.rs", "**/*_tests.rs"],
        shared_inputs: false,
        trunk: TrunkPolicy::Never,
    },
    JobSpec {
        name: "rust_src",
        why: "`miri` and the arm64 core tests follow any Rust source, manifest or \
              build-script change",
        when_changed: &["**/*.rs", "**/Cargo.toml", "**/Cargo.lock", "**/build.rs"],
        // `fuzz/**` is its own workspace (see `SEPARATE_WORKSPACE_PATHS`): `miri`
        // and the arm64 core tests compile the root workspace, so a fuzz target
        // or the fuzz lockfile is not an input to either.
        excludes: &["fuzz/**"],
        shared_inputs: false,
        trunk: TrunkPolicy::ByPaths,
    },
];
