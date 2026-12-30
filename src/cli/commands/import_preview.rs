//! `import --dry-run`: preview an import and report it without applying it.

use crate::cli::args::{ImportArgs, ImportFormat, OutputFormat};
use crate::cli::error::{CliError, Result};

use super::import::is_binary_file;
use super::print_error;

/// Run a dry-run import preview and emit a single JSON object (or a human-
/// readable summary for table output). The preview shares validation and state
/// preparation with the real import but installs nothing; a later real import
/// revalidates against current state.
pub(super) async fn run_import_preview(
    framework: &crate::framework::ChaoticSemanticFramework,
    args: &ImportArgs,
    path_str: &str,
    detected_format: ImportFormat,
    format: OutputFormat,
) -> Result<()> {
    let resolved_format = match detected_format {
        ImportFormat::Auto => {
            if is_binary_file(&args.input)? {
                ImportFormat::Binary
            } else {
                ImportFormat::Json
            }
        }
        other => other,
    };

    let result = match resolved_format {
        ImportFormat::Json => framework.preview_import_json(path_str, args.merge).await,
        ImportFormat::Binary => framework.preview_import_binary(path_str, args.merge).await,
        ImportFormat::Auto => unreachable!("resolved above"),
    };

    match result {
        Ok(preview) => {
            let format_name = match resolved_format {
                ImportFormat::Json => "json",
                ImportFormat::Binary => "binary",
                ImportFormat::Auto => unreachable!("resolved above"),
            };
            match format {
                OutputFormat::Json => {
                    println!(
                        "{}",
                        serde_json::json!({
                            "dry_run": true,
                            "namespace": preview.namespace,
                            "mode": preview.mode,
                            "format": format_name,
                            "path": args.input.display().to_string(),
                            "concepts_before": preview.concepts_before,
                            "concepts_after": preview.concepts_after,
                            "new_concepts": preview.new_concepts,
                            "overlapping_concepts": preview.overlapping_concepts,
                            "removed_concepts": preview.removed_concepts,
                            "associations_before": preview.associations_before,
                            "associations_after": preview.associations_after,
                        })
                    );
                }
                OutputFormat::Table => {
                    eprintln!(
                        "Preview: {} mode import from {} (format: {})",
                        preview.mode,
                        args.input.display(),
                        format_name
                    );
                    eprintln!(
                        "  concepts: {} -> {} (+{} new, ~{} overlapping, -{} removed)",
                        preview.concepts_before,
                        preview.concepts_after,
                        preview.new_concepts,
                        preview.overlapping_concepts,
                        preview.removed_concepts
                    );
                    eprintln!(
                        "  associations: {} -> {}",
                        preview.associations_before, preview.associations_after
                    );
                    eprintln!("  no changes applied (dry run)");
                }
                OutputFormat::Quiet => {}
            }
            Ok(())
        }
        Err(e) => {
            let err_str = e.to_string();
            let msg = if err_str.contains("version") || err_str.contains("deserialize") {
                format!("preview failed: incompatible or corrupted file - {err_str}")
            } else if err_str.contains("permission") || err_str.contains("denied") {
                format!("permission denied: {}", args.input.display())
            } else {
                format!("preview failed: {err_str}")
            };
            print_error(&msg);
            Err(CliError::Input(msg))
        }
    }
}
