//! Export command for writing memory state to JSON or binary snapshots.

use std::path::Path;

use tracing::instrument;

use crate::cli::args::{ExportArgs, ExportFormat, OutputFormat};
use crate::cli::error::{CliError, Result};

use super::{create_framework_with_namespace, print_success, print_warning};

const EMPTY_EXPORT_WARNING: &str = "exporting empty memory state";

#[instrument(name = "cli_export")]
pub async fn run_export(
    args: ExportArgs,
    db_path: Option<&Path>,
    format: OutputFormat,
) -> Result<()> {
    let framework: crate::framework::ChaoticSemanticFramework =
        create_framework_with_namespace(db_path, &args.namespace).await?;

    let path_str = args.output.to_string_lossy();
    let stats = framework
        .stats()
        .await
        .map_err(|e| CliError::Persistence(format!("failed to get stats: {e}")))?;

    let warnings = export_warnings(stats.concept_count);
    if matches!(format, OutputFormat::Table) {
        for warning in &warnings {
            print_warning(warning, format);
        }
        if warnings.is_empty() {
            eprintln!(
                "Exporting {} concepts to {}...",
                stats.concept_count,
                args.output.display()
            );
        }
    }

    let result = match args.format {
        ExportFormat::Json => framework.export_json(&path_str).await,
        ExportFormat::Binary => framework.export_binary(&path_str).await,
    };

    match result {
        Ok(()) => match format {
            OutputFormat::Json => println!(
                "{}",
                export_result(stats.concept_count, &args.output, &warnings)
            ),
            OutputFormat::Table => {
                print_success(&export_message(stats.concept_count, &args.output), format)
            }
            OutputFormat::Quiet => {}
        },
        Err(e) => {
            return Err(CliError::Output(format!("export failed: {e}")));
        }
    }

    Ok(())
}

fn export_message(concept_count: usize, path: &Path) -> String {
    format!("exported {concept_count} concepts to {}", path.display())
}

fn export_warnings(concept_count: usize) -> Vec<String> {
    match concept_count {
        0 => vec![EMPTY_EXPORT_WARNING.to_string()],
        _ => Vec::new(),
    }
}

/// The single object `--output-format json` prints for a successful export.
/// `warnings` is always present so a consumer can read the key unconditionally.
fn export_result(concept_count: usize, path: &Path, warnings: &[String]) -> serde_json::Value {
    serde_json::json!({
        "status": "success",
        "message": export_message(concept_count, path),
        "exported": concept_count,
        "path": path.display().to_string(),
        "warnings": warnings,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::{EMPTY_EXPORT_WARNING, export_result, export_warnings, run_export};
    use crate::cli::args::{ExportArgs, ExportFormat, OutputFormat};
    use std::path::{Path, PathBuf};

    fn args_for(output: PathBuf) -> ExportArgs {
        ExportArgs {
            namespace: "_default".to_string(),
            output,
            format: ExportFormat::Json,
        }
    }

    #[test]
    fn export_warnings_flag_only_an_empty_memory() {
        assert_eq!(
            export_warnings(0),
            vec![EMPTY_EXPORT_WARNING.to_string()],
            "an empty memory export must carry the empty-state warning"
        );
        assert!(
            export_warnings(1).is_empty(),
            "a populated export must not carry the empty-state warning"
        );
        assert!(
            export_warnings(7).is_empty(),
            "the warning must not reappear for larger counts"
        );
    }

    #[test]
    fn export_result_carries_the_count_path_and_warnings() {
        let path = Path::new("snapshot.json");
        let value = export_result(3, path, &[]);
        assert_eq!(value["status"], "success");
        assert_eq!(value["message"], "exported 3 concepts to snapshot.json");
        assert_eq!(value["exported"], 3);
        assert_eq!(value["path"], "snapshot.json");
        assert_eq!(value["warnings"], serde_json::json!([]));

        let warned = export_result(0, path, &[EMPTY_EXPORT_WARNING.to_string()]);
        assert_eq!(warned["exported"], 0);
        assert_eq!(
            warned["warnings"],
            serde_json::json!([EMPTY_EXPORT_WARNING]),
            "the empty-state warning must travel inside the result object"
        );
    }

    // `--lib` can only reach this entry point's rejection path: the whole body
    // is async database I/O reached from the binary's match arm. The invalid
    // namespace is refused before a database or an export file is created, so
    // this asserts the error the `-> Ok(())` mutant cannot produce.
    #[tokio::test]
    async fn export_refuses_an_invalid_namespace() {
        let dir = tempfile::tempdir().expect("tempdir");
        let output = dir.path().join("refused.json");
        let mut args = args_for(output.clone());
        args.namespace = "x".repeat(129);

        let result = run_export(args, None, OutputFormat::Quiet).await;
        assert!(result.is_err(), "an invalid namespace must be refused");
        assert!(
            !output.exists(),
            "the refused export must not create its output file"
        );
    }
}
