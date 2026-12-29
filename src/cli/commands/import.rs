//! Import command for restoring memory state from JSON or binary snapshots.

use std::path::Path;

use tracing::instrument;

use crate::cli::args::{ImportArgs, ImportFormat, OutputFormat};
use crate::cli::error::{CliError, Result};

use super::{create_framework_with_namespace, print_error, print_success, print_warning};

const REPLACE_IMPORT_WARNING: &str = "existing state cleared before import";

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

    let framework: crate::framework::ChaoticSemanticFramework =
        create_framework_with_namespace(db_path, &args.namespace).await?;

    let path_str = args.input.to_string_lossy();
    let detected_format = detect_format(&args);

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
            let warnings = import_warnings(args.merge);
            match format {
                OutputFormat::Json => println!(
                    "{}",
                    import_result(count, &args.input, args.merge, &warnings)
                ),
                OutputFormat::Table => {
                    for warning in &warnings {
                        print_warning(warning, format);
                    }
                    print_success(&import_message(count, &args.input), format);
                }
                OutputFormat::Quiet => {}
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

fn import_message(count: usize, path: &Path) -> String {
    format!("imported {count} concepts from {}", path.display())
}

fn import_warnings(merge: bool) -> Vec<String> {
    if merge {
        Vec::new()
    } else {
        vec![REPLACE_IMPORT_WARNING.to_string()]
    }
}

/// The single object `--output-format json` prints for a successful import.
/// `warnings` is always present so a consumer can read the key unconditionally.
fn import_result(count: usize, path: &Path, merge: bool, warnings: &[String]) -> serde_json::Value {
    serde_json::json!({
        "status": "success",
        "message": import_message(count, path),
        "imported": count,
        "path": path.display().to_string(),
        "merge": merge,
        "warnings": warnings,
    })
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

    use super::{
        REPLACE_IMPORT_WARNING, detect_format, import_result, import_warnings, is_binary_file,
        run_import,
    };
    use crate::cli::args::{ImportArgs, ImportFormat, OutputFormat};
    use std::path::{Path, PathBuf};

    fn args_for(input: PathBuf) -> ImportArgs {
        ImportArgs {
            namespace: "_default".to_string(),
            input,
            format: ImportFormat::Auto,
            merge: false,
        }
    }

    #[test]
    fn import_warnings_flag_only_the_replacing_mode() {
        assert_eq!(
            import_warnings(false),
            vec![REPLACE_IMPORT_WARNING.to_string()],
            "a replacing import must carry the cleared-state warning"
        );
        assert!(
            import_warnings(true).is_empty(),
            "a merging import must not carry the cleared-state warning"
        );
    }

    #[test]
    fn import_result_carries_the_count_path_merge_flag_and_warnings() {
        let path = Path::new("backup.json");
        let value = import_result(4, path, true, &[]);
        assert_eq!(value["status"], "success");
        assert_eq!(value["message"], "imported 4 concepts from backup.json");
        assert_eq!(value["imported"], 4);
        assert_eq!(value["path"], "backup.json");
        assert_eq!(value["merge"], true);
        assert_eq!(value["warnings"], serde_json::json!([]));

        let replacing = import_result(0, path, false, &[REPLACE_IMPORT_WARNING.to_string()]);
        assert_eq!(replacing["imported"], 0);
        assert_eq!(replacing["merge"], false);
        assert_eq!(
            replacing["warnings"],
            serde_json::json!([REPLACE_IMPORT_WARNING]),
            "the cleared-state warning must travel inside the result object"
        );
    }

    #[test]
    fn detect_format_reads_the_binary_extensions() {
        let mut args = args_for(PathBuf::from("snapshot.bin"));
        assert_eq!(detect_format(&args), ImportFormat::Binary);
        args.input = PathBuf::from("snapshot.binary");
        assert_eq!(detect_format(&args), ImportFormat::Binary);
        args.input = PathBuf::from("snapshot.dat");
        assert_eq!(detect_format(&args), ImportFormat::Binary);
        args.input = PathBuf::from("snapshot.JSON");
        assert_eq!(detect_format(&args), ImportFormat::Json);
        args.format = ImportFormat::Binary;
        assert_eq!(detect_format(&args), ImportFormat::Binary);
    }

    // The missing-file guard runs before any database is opened, so this is the
    // one rejection path `--lib` can drive: it asserts the error the
    // `run_import -> Ok(())` mutant cannot produce.
    #[tokio::test]
    async fn import_rejects_a_file_that_does_not_exist() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("absent.json");
        let db = dir.path().join("memory.db");

        let result = run_import(args_for(missing.clone()), Some(&db), OutputFormat::Quiet).await;
        assert!(result.is_err(), "importing a nonexistent file must fail");
        assert!(
            !db.exists(),
            "the guard must not open a database it never imported into"
        );
    }

    #[test]
    fn is_binary_file_classifies_headers() {
        let dir = tempfile::tempdir().expect("tempdir");
        let json = dir.path().join("snapshot.json");
        std::fs::write(&json, b"{\"concepts\":[]}").expect("write json");
        assert!(!is_binary_file(&json).unwrap(), "a JSON header is text");

        let binary = dir.path().join("snapshot.bin");
        std::fs::write(&binary, [0u8, 159, 146, 150]).expect("write binary");
        assert!(
            is_binary_file(&binary).unwrap(),
            "a non-textual header is binary"
        );

        let tiny = dir.path().join("tiny.dat");
        std::fs::write(&tiny, b"\x00\x01").expect("write tiny");
        assert!(
            !is_binary_file(&tiny).unwrap(),
            "a header shorter than four bytes is treated as text"
        );
    }
}
