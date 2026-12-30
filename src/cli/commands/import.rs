use std::path::Path;

use tracing::instrument;

use crate::cli::args::{ImportArgs, ImportFormat, OutputFormat};
use crate::cli::error::{CliError, Result};

use super::{
    create_framework_for_preview, create_framework_with_namespace, print_error, print_success,
    print_warning,
};

#[instrument(name = "cli_import")]
pub async fn run_import(
    args: ImportArgs,
    db_path: Option<&Path>,
    format: OutputFormat,
) -> Result<()> {
    if !args.input.exists() {
        print_error(&format!("file not found: {}", args.input.display()));
        return Err(CliError::Input(format!(
            "import file does not exist: {}",
            args.input.display()
        )));
    }

    let framework: crate::framework::ChaoticSemanticFramework = if args.dry_run {
        create_framework_for_preview(db_path, &args.namespace).await?
    } else {
        create_framework_with_namespace(db_path, &args.namespace).await?
    };

    let path_str = args.input.to_string_lossy();
    let detected_format = detect_format(&args);

    if args.dry_run {
        return run_import_preview(&framework, &args, &path_str, detected_format, format).await;
    }

    if matches!(format, OutputFormat::Table) {
        let mode = if args.merge { "merge" } else { "replace" };
        eprintln!(
            "Importing from {} (format: {:?}, mode: {})...",
            args.input.display(),
            detected_format,
            mode
        );
    }

    let result = match detected_format {
        ImportFormat::Json => framework.import_json(&path_str, args.merge).await,
        ImportFormat::Binary => framework.import_binary(&path_str, args.merge).await,
        ImportFormat::Auto => {
            if is_binary_file(&args.input)? {
                framework.import_binary(&path_str, args.merge).await
            } else {
                framework.import_json(&path_str, args.merge).await
            }
        }
    };

    match result {
        Ok(count) => {
            if !args.merge {
                print_warning("existing state cleared before import", format);
            }
            print_success(
                &format!("imported {} concepts from {}", count, args.input.display()),
                format,
            );
            if matches!(format, OutputFormat::Json) {
                println!(
                    "{}",
                    serde_json::json!({
                        "imported": count,
                        "path": args.input.display().to_string(),
                        "merge": args.merge
                    })
                );
            }
        }
        Err(e) => {
            let err_str = e.to_string();
            let msg = if err_str.contains("version") || err_str.contains("deserialize") {
                format!("import failed: incompatible or corrupted file - {err_str}")
            } else if err_str.contains("permission") || err_str.contains("denied") {
                format!("permission denied: {}", args.input.display())
            } else {
                format!("import failed: {err_str}")
            };
            print_error(&msg);
            return Err(CliError::Input(msg));
        }
    }

    Ok(())
}

/// Run a dry-run import preview and emit a single JSON object (or a human-
/// readable summary for table output). The preview shares validation and state
/// preparation with the real import but installs nothing; a later real import
/// revalidates against current state.
async fn run_import_preview(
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

fn detect_format(args: &ImportArgs) -> ImportFormat {
    match args.format {
        ImportFormat::Auto => {
            let ext = args
                .input
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            match ext.to_lowercase().as_str() {
                "bin" | "binary" | "dat" => ImportFormat::Binary,
                _ => ImportFormat::Json,
            }
        }
        other => other,
    }
}

fn is_binary_file(path: &Path) -> Result<bool> {
    let metadata = std::fs::metadata(path).map_err(|e| {
        CliError::Io(std::io::Error::new(
            e.kind(),
            "failed to read file metadata",
        ))
    })?;
    if metadata.len() < 4 {
        return Ok(false);
    }
    let mut file = std::fs::File::open(path)
        .map_err(|e| CliError::Io(std::io::Error::new(e.kind(), "failed to open file")))?;
    let mut header = [0u8; 4];
    use std::io::Read;
    file.read_exact(&mut header)
        .map_err(|e| CliError::Io(std::io::Error::new(e.kind(), "failed to read file header")))?;
    let is_text = header
        .iter()
        .all(|b| b.is_ascii_graphic() || b.is_ascii_whitespace() || *b == b'{');
    Ok(!is_text)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use csm_core_lib::hyperdim::HVec10240;
    use tempfile::{TempDir, tempdir};

    fn args(input: std::path::PathBuf, dry_run: bool) -> ImportArgs {
        ImportArgs {
            namespace: "_default".to_string(),
            input,
            format: ImportFormat::Auto,
            merge: false,
            dry_run,
        }
    }

    /// Export a one-concept store to `dir` and return the export path.
    async fn export_one(dir: &TempDir) -> std::path::PathBuf {
        let db = dir.path().join("seed.db");
        let out = dir.path().join("seed.json");
        let fw = create_framework_with_namespace(Some(&db), "_default")
            .await
            .unwrap();
        fw.inject_concept("seeded", HVec10240::zero())
            .await
            .unwrap();
        fw.export_json(&out.to_string_lossy()).await.unwrap();
        out
    }

    async fn concept_count(db: &Path) -> usize {
        let fw = create_framework_for_preview(Some(db), "_default")
            .await
            .unwrap();
        fw.ensure_namespace_loaded("_default").await.unwrap();
        fw.stats().await.unwrap().concept_count
    }

    #[tokio::test]
    async fn preview_leaves_missing_database_absent_and_real_import_writes_it() {
        let dir = tempdir().unwrap();
        let input = export_one(&dir).await;
        let db = dir.path().join("target.db");

        run_import(args(input.clone(), true), Some(&db), OutputFormat::Quiet)
            .await
            .unwrap();
        assert!(!db.exists(), "dry run must not create the database");

        run_import(args(input, false), Some(&db), OutputFormat::Quiet)
            .await
            .unwrap();
        assert_eq!(concept_count(&db).await, 1);
    }

    #[tokio::test]
    async fn preview_framework_opens_an_existing_database() {
        let dir = tempdir().unwrap();
        export_one(&dir).await;
        assert_eq!(concept_count(&dir.path().join("seed.db")).await, 1);
    }

    #[tokio::test]
    async fn preview_reports_unsupported_binary_version_as_incompatible() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("future.bin");
        let fw = create_framework_for_preview(None, "_default")
            .await
            .unwrap();
        fw.export_binary(&input.to_string_lossy()).await.unwrap();
        let mut bytes = std::fs::read(&input).unwrap();
        bytes[8] = u8::MAX;
        std::fs::write(&input, bytes).unwrap();

        let err = run_import(args(input, true), None, OutputFormat::Quiet)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("incompatible or corrupted"),
            "{err}"
        );
    }
}
