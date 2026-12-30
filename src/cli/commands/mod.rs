pub mod associate;
pub mod associations;
pub mod completions;
pub mod delete;
pub mod diff;
pub mod disassociate;
pub mod export;
pub mod get;
pub mod history;
pub mod import;
mod import_preview;
pub mod index_dir;
pub mod index_jsonl;
pub mod inject;
pub mod metrics;
pub mod path;
pub mod probe;
pub mod probe_filtered;
pub mod probe_graph;
pub mod query;
pub mod query_confidence;
pub mod rollback;
pub mod stats;
pub mod traverse;
pub mod update;
pub mod watch;

pub use associate::run_associate;
pub use associations::run_associations;
pub use completions::run_completions;
pub use delete::run_delete;
pub use diff::run_diff;
pub use disassociate::run_disassociate;
pub use export::run_export;
pub use get::run_get;
pub use history::run_history;
pub use import::run_import;
pub use index_dir::run_index_dir;
pub use index_jsonl::run_index_jsonl;
pub use inject::run_inject;
pub use metrics::run_metrics;
pub use path::run_path;
pub use probe::run_probe;
pub use probe_filtered::run_probe_filtered;
pub use probe_graph::run_probe_graph;
pub use query::run_query;
pub use rollback::run_rollback;
pub use stats::run_stats;
pub use traverse::run_traverse;
pub use update::run_update;
pub use watch::run_watch;

use crate::cli::args::OutputFormat;
use crate::cli::error::{CliError, Result};
use crate::framework::ChaoticSemanticFramework;
use colored::Colorize;

pub fn print_success(msg: &str, format: OutputFormat) {
    if matches!(format, OutputFormat::Quiet) {
        return;
    }
    if matches!(format, OutputFormat::Json) {
        println!(
            "{}",
            serde_json::json!({"status": "success", "message": msg})
        );
    } else {
        eprintln!("{} {}", "✓".green(), msg);
    }
}

pub fn print_error(msg: &str) {
    eprintln!("{} {}", "✗".red(), msg);
}

pub fn print_warning(msg: &str, format: OutputFormat) {
    if matches!(format, OutputFormat::Quiet) {
        return;
    }
    if matches!(format, OutputFormat::Json) {
        println!(
            "{}",
            serde_json::json!({"status": "warning", "message": msg})
        );
    } else {
        eprintln!("{} {}", "⚠".yellow(), msg);
    }
}

/// Truncate a string to `max_chars` characters, appending "..." if truncated.
///
/// Uses `char_indices` to avoid panicking on multi-byte UTF-8 boundaries.
pub fn truncate_preview(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}...", &s[..idx]),
        None => s.to_string(),
    }
}

pub async fn create_framework(
    db_path: Option<&std::path::Path>,
) -> Result<ChaoticSemanticFramework> {
    create_framework_advanced(db_path, None, false, "_default", 0).await
}

/// Build a framework for a long-running command with a background TTL reaper.
///
/// `ttl_cleanup_interval_seconds == 0` leaves the reaper off (the framework
/// default), so every ordinary one-shot command keeps using
/// [`create_framework`]; only `csm watch` and `csm mcp serve` route through here
/// with a value from `--ttl-cleanup-interval`.
pub async fn create_framework_with_ttl(
    db_path: Option<&std::path::Path>,
    ttl_cleanup_interval_seconds: u64,
) -> Result<ChaoticSemanticFramework> {
    create_framework_advanced(
        db_path,
        None,
        false,
        "_default",
        ttl_cleanup_interval_seconds,
    )
    .await
}

pub async fn create_framework_with_namespace(
    db_path: Option<&std::path::Path>,
    ns: &str,
) -> Result<ChaoticSemanticFramework> {
    create_framework_advanced(db_path, None, false, ns, 0).await
}

/// Build a framework for a read-only preview. When the database path does not
/// exist yet, persistence is disabled so the preview never creates the file;
/// the preview then reports against an empty store, which is the true "before"
/// state of a missing database.
pub async fn create_framework_for_preview(
    db_path: Option<&std::path::Path>,
    ns: &str,
) -> Result<ChaoticSemanticFramework> {
    match db_path {
        Some(path) if !path.exists() => create_framework_advanced(None, None, false, ns, 0).await,
        other => create_framework_advanced(other, None, false, ns, 0).await,
    }
}

pub async fn create_framework_with_provider(
    db_path: Option<&std::path::Path>,
    provider_name: Option<&str>,
) -> Result<ChaoticSemanticFramework> {
    create_framework_advanced(db_path, provider_name, false, "_default", 0).await
}

/// Build a framework through the single CLI funnel.
///
/// `ttl_cleanup_interval_seconds` is the one place the background TTL reaper can
/// be raised from its default `0` (disabled) for a long-running process; it is
/// fed to the existing `with_ttl_config` builder method and gates
/// `framework_cleanup::spawn_cleanup_task` (ADR-0099).
pub async fn create_framework_advanced(
    db_path: Option<&std::path::Path>,
    provider_name: Option<&str>,
    code_aware: bool,
    ns: &str,
    ttl_cleanup_interval_seconds: u64,
) -> Result<ChaoticSemanticFramework> {
    // Refuse an invalid namespace before storage is opened. The builder stores
    // the value verbatim and `build()` validates it too, but every command here
    // would otherwise reach the database first (#1147).
    ChaoticSemanticFramework::validate_namespace(ns).map_err(|e| {
        CliError::Validation(format!("invalid namespace '{}': {e}", ns.escape_debug()))
    })?;
    let mut builder = ChaoticSemanticFramework::builder();
    // `TtlConfig::default()` is what the builder would use anyway, so writing
    // the interval here is a no-op for every command that passes 0.
    builder = builder.with_ttl_config(crate::framework_ttl_advanced::TtlConfig {
        cleanup_interval_seconds: ttl_cleanup_interval_seconds,
        ..Default::default()
    });
    if let Some(path) = db_path {
        builder = builder.with_local_db(path.to_string_lossy());
    } else {
        builder = builder.without_persistence();
    }
    builder = builder.with_namespace(ns);

    if let Some(name) = provider_name {
        let provider = crate::embedding::get_provider(name)
            .map_err(|e| CliError::Config(format!("failed to load embedding provider: {e}")))?;

        // If provider is HDC and code-aware is requested, apply config
        if provider.name() == "hdc-text" && code_aware {
            builder =
                builder.with_embedding_provider(crate::embedding::HdcTextProvider::with_config(
                    csm_core_lib::encoder::TextEncoderConfig {
                        ngram_size: Some(3),
                        code_aware: true,
                        ..Default::default()
                    },
                ));
        } else {
            builder = builder.with_embedding_provider_arc(provider);
        }
    } else if code_aware {
        // Default HDC provider with code-aware config
        builder = builder.with_embedding_provider(crate::embedding::HdcTextProvider::with_config(
            csm_core_lib::encoder::TextEncoderConfig {
                ngram_size: Some(3),
                code_aware: true,
                ..Default::default()
            },
        ));
    }

    builder
        .build()
        .await
        .map_err(|e| CliError::Persistence(format!("failed to initialize framework: {e}")))
}

fn validate_concept_id(id: &str) -> Result<()> {
    ChaoticSemanticFramework::validate_concept_id(id)
        .map_err(|e| CliError::Validation(e.to_string()))
}

fn validate_top_k(top_k: usize) -> Result<()> {
    if top_k == 0 {
        return Err(CliError::Validation("top_k must be at least 1".into()));
    }
    if top_k > 10_000 {
        return Err(CliError::Validation(format!(
            "top_k exceeds limit (max 10000, got {top_k})"
        )));
    }
    Ok(())
}

fn validate_strength(strength: f64) -> Result<()> {
    if !strength.is_finite() {
        return Err(CliError::Validation(format!(
            "strength must be finite (got {strength})"
        )));
    }
    if !(0.0..=1.0).contains(&strength) {
        return Err(CliError::Validation(format!(
            "strength must be in [0.0, 1.0] (got {strength})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_create_framework_advanced_config() {
        let tmp = tempdir().unwrap();

        // 1. Test HDC with code_aware = true
        let db_path1 = tmp.path().join("test1.db");
        let fw_true = create_framework_advanced(Some(&db_path1), Some("hdc-text"), true, "ns", 0)
            .await
            .expect("should create framework");

        // 2. Test HDC with code_aware = false
        let db_path2 = tmp.path().join("test2.db");
        let fw_false = create_framework_advanced(Some(&db_path2), Some("hdc-text"), false, "ns", 0)
            .await
            .expect("should create framework");

        let text = "my_function_name";

        // Use the providers directly from the framework
        let v_true = fw_true.embedding_provider.embed(text).await.unwrap();
        let v_false = fw_false.embedding_provider.embed(text).await.unwrap();

        // They should be different because tokenization differs
        // "my_function_name" (code_aware: false) -> ["my_function_name"]
        // "my_function_name" (code_aware: true) -> ["my", "function", "name"] + trigrams
        assert_ne!(
            v_true, v_false,
            "Vectors should differ based on code_aware config"
        );

        // Verify code-aware behavior: "my_function_name" should be similar to "my function name"
        let v_split = fw_true
            .embedding_provider
            .embed("my function name")
            .await
            .unwrap();
        let dot: f32 = v_true.iter().zip(v_split.iter()).map(|(a, b)| a * b).sum();
        let mag_a: f32 = v_true.iter().map(|x| x * x).sum::<f32>().sqrt();
        let mag_b: f32 = v_split.iter().map(|x| x * x).sum::<f32>().sqrt();
        let sim = dot / (mag_a * mag_b);
        assert!(
            sim > 0.5,
            "Code-aware encoding should preserve similarity after splitting, got {sim}"
        );
    }

    #[tokio::test]
    async fn create_framework_advanced_applies_ngram_size() {
        let tmp = tempdir().unwrap();

        // code_aware=true sets ngram_size=3, code_aware=false uses default (no ngrams)
        let db_path1 = tmp.path().join("ngram1.db");
        let fw1 = create_framework_advanced(Some(&db_path1), Some("hdc-text"), false, "ns", 0)
            .await
            .unwrap();
        let db_path2 = tmp.path().join("ngram2.db");
        let fw2 = create_framework_advanced(Some(&db_path2), Some("hdc-text"), true, "ns", 0)
            .await
            .unwrap();

        let v1 = fw1.embedding_provider.embed("hello world").await.unwrap();
        let v2 = fw2.embedding_provider.embed("hello world").await.unwrap();
        assert_ne!(
            v1, v2,
            "Different ngram_size must produce different encodings"
        );
    }

    /// Rows physically present in the concept store, expired or not.
    ///
    /// `Singularity::len` counts raw rows, so unlike a probe (which filters
    /// expired concepts at read time) it can only drop when something actually
    /// deleted them — which is what distinguishes the reaper from filtering.
    async fn stored_rows(fw: &ChaoticSemanticFramework) -> usize {
        fw.singularity().read().await.len("_default")
    }

    /// Inject one concept that is already on the way to expiring.
    async fn inject_expiring_concept(fw: &ChaoticSemanticFramework, id: &str) {
        fw.inject_concept_with_ttl(id, csm_core_lib::hyperdim::HVec10240::random(), 1)
            .await
            .unwrap();
        assert_eq!(stored_rows(fw).await, 1, "{id} must be stored first");
    }

    /// Wait long enough for at least one 1s cleanup tick to land strictly after
    /// the deadline.
    ///
    /// Expiry is UNIX-second granular, so a `ttl_seconds: 1` concept can have a
    /// wall-clock deadline anywhere in (1.00s, 1.99s] after injection while the
    /// task ticks at 0s/1s/2s/3s — the tick at 2s is only a few milliseconds
    /// clear of the worst case. Three seconds guarantees the 3s tick is past
    /// every possible deadline; `tests/test_advanced_ttl.rs` uses a tighter
    /// 2.6s budget against the same math.
    const REAPER_WAIT: std::time::Duration = std::time::Duration::from_millis(3100);

    /// The wiring is not a no-op: a nonzero interval through the CLI funnel must
    /// start the reaper, and the reaper must delete the expired row by itself.
    #[tokio::test]
    async fn create_framework_with_ttl_starts_a_reaper_that_deletes_rows() {
        let fw = create_framework_with_ttl(None, 1).await.expect("framework");
        assert!(
            fw.cleanup.is_some(),
            "a nonzero interval through the CLI funnel must spawn the cleanup task"
        );

        inject_expiring_concept(&fw, "reaped-by-task").await;

        tokio::time::sleep(REAPER_WAIT).await;
        assert_eq!(
            stored_rows(&fw).await,
            0,
            "the background task must have deleted the expired row with no purge call"
        );

        fw.shutdown().await.unwrap();
    }

    /// `0` keeps the reaper off: the row stays in the store even after it has
    /// expired, which is exactly the pre-flag behaviour of every one-shot command.
    #[tokio::test]
    async fn create_framework_with_ttl_zero_leaves_the_reaper_off() {
        let fw = create_framework_with_ttl(None, 0).await.expect("framework");
        assert!(
            fw.cleanup.is_none(),
            "interval 0 must not spawn a cleanup task"
        );

        inject_expiring_concept(&fw, "unreaped-expired").await;

        tokio::time::sleep(REAPER_WAIT).await;
        assert_eq!(
            stored_rows(&fw).await,
            1,
            "nothing may delete rows while the reaper is disabled"
        );
        // The concept is expired yet still a stored row: probe-time filtering
        // cannot account for its disappearance in the test above.
        assert!(
            fw.singularity()
                .read()
                .await
                .is_expired("_default", "unreaped-expired"),
            "the row should be expired by now, so only the reaper could remove it"
        );
        fw.shutdown().await.unwrap();
    }

    /// The three wrapper entry points used by ordinary commands stay disabled.
    #[tokio::test]
    async fn ordinary_framework_wrappers_never_start_the_reaper() {
        for (name, fw) in [
            ("create_framework", create_framework(None).await.unwrap()),
            (
                "create_framework_with_namespace",
                create_framework_with_namespace(None, "_default")
                    .await
                    .unwrap(),
            ),
            (
                "create_framework_with_provider",
                create_framework_with_provider(None, Some("hdc-text"))
                    .await
                    .unwrap(),
            ),
        ] {
            assert!(
                fw.cleanup.is_none(),
                "{name} must build with the reaper off (interval 0)"
            );
        }
    }
}
