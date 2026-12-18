//! The CLI entry point, shared by both `csm` binaries (ADR-0110).
//!
//! `src/bin/csm.rs` (the root facade, `required-features = ["cli"]`) and
//! `crates/csm-cli/src/main.rs` (the publishable CLI crate) were **247- and 250-line copies** of
//! this file: same imports, same 30 `Commands::*` arms, same tracing and colour setup, diffing
//! only by a file-level `allow` and one closure's formatting. A new subcommand had to be wired
//! twice, and nothing failed when the two drifted.
//!
//! The dispatcher lives in the library now, so there is one arm list and both bins are shims.
//! Everything the copy needed was already in the library; only the glue was duplicated.

mod native {
    pub use crate::cli::commands::watch::EventFilter;
    pub use crate::cli::{
        CliArgs, CliError, Commands, ExitCode, OutputFormat, ensure_git_local_dir,
        resolve_git_local_path, run_associate, run_associations, run_completions, run_delete,
        run_diff, run_disassociate, run_export, run_get, run_history, run_import, run_index_dir,
        run_index_jsonl, run_inject, run_metrics, run_path, run_probe, run_probe_filtered,
        run_probe_graph, run_query, run_rollback, run_stats, run_traverse, run_update, run_watch,
    };
    pub use colored::Colorize;
    pub use tracing::Level;

    /// Environment variable for target platform.
    const ENV_TARGET: &str = "TARGET";

    pub fn tracing_level(verbose: u8) -> Level {
        match verbose {
            0 => Level::ERROR,
            1 => Level::WARN,
            2 => Level::INFO,
            3 => Level::DEBUG,
            _ => Level::TRACE,
        }
    }

    pub fn format_error(err: &CliError, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => {
                serde_json::json!({"status": "error", "error": err.to_string()}).to_string()
            }
            _ => format!("{}: {}", "error".red().bold(), err),
        }
    }

    /// Resolve database path from CLI arguments.
    ///
    /// Priority order:
    /// 1. Explicit --database path (if provided)
    /// 2. Explicit --index-path (if provided with --git-local)
    /// 3. Git-local storage (.git/memory-index/csm.db) if in git repo and no --database
    /// 4. None (in-memory mode) if not in git repo and no --database
    pub fn resolve_database_path(
        database: Option<&std::path::Path>,
        git_local: bool,
        index_path: Option<&std::path::Path>,
    ) -> Result<Option<std::path::PathBuf>, CliError> {
        // Case 1: Explicit --database path provided
        if let Some(db_path) = database {
            return Ok(Some(db_path.to_path_buf()));
        }

        // Case 2: --index-path override with --git-local
        if let Some(custom_path) = index_path {
            if !git_local {
                return Err(CliError::Config(
                    "--index-path requires --git-local to be specified".to_string(),
                ));
            }
            return Ok(Some(custom_path.to_path_buf()));
        }

        // Case 3: --git-local explicitly requested
        if git_local {
            let path = resolve_git_local_path().ok_or_else(|| {
                CliError::Config(
                    "--git-local specified but not in a git repository. \
                     Run this command inside a git repo or use --database to specify a path."
                        .to_string(),
                )
            })?;
            ensure_git_local_dir(&path).map_err(|e| {
                CliError::Config(format!("Failed to create git-local directory: {e}"))
            })?;
            return Ok(Some(path));
        }

        // Case 4: Default - try git-local storage
        if let Some(path) = resolve_git_local_path() {
            // Found a git repo, use git-local storage by default
            ensure_git_local_dir(&path).map_err(|e| {
                CliError::Config(format!("Failed to create git-local directory: {e}"))
            })?;
            return Ok(Some(path));
        }

        // Case 5: Not in git repo and no database specified - use in-memory mode
        Ok(None)
    }

    #[cfg(feature = "mcp")]
    pub fn allowed_hosts(hosts: &[String]) -> Option<Vec<String>> {
        (!hosts.is_empty()).then(|| hosts.to_vec())
    }

    #[tokio::main]
    pub async fn run_async(args: CliArgs) -> Result<((), OutputFormat), CliError> {
        let fmt = args.output_format;

        // Resolve the database path with git-local support
        let db_path = resolve_database_path(
            args.database.as_deref(),
            args.git_local,
            args.index_path.as_deref(),
        )?;

        let result = match &args.command {
            Commands::Completions(cmd) => run_completions(cmd.clone()),
            Commands::Version(v) => {
                println!("csm {}", env!("CARGO_PKG_VERSION"));
                if v.detailed {
                    println!(
                        "target: {}",
                        std::env::var(ENV_TARGET).unwrap_or_else(|_| "unknown".into())
                    );
                }
                Ok(())
            }
            Commands::Inject(cmd) => run_inject(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Probe(cmd) => run_probe(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Query(cmd) => run_query(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Associate(cmd) => run_associate(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Export(cmd) => run_export(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Import(cmd) => run_import(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::IndexJsonl(cmd) => {
                run_index_jsonl(cmd.clone(), db_path.as_deref(), fmt).await
            }
            Commands::IndexDir(cmd) => {
                run_index_dir(cmd.clone(), db_path.as_deref(), fmt).await?;
                Ok(())
            }
            Commands::Delete(cmd) => run_delete(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Get(cmd) => run_get(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::History(cmd) => run_history(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Diff(cmd) => run_diff(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Rollback(cmd) => run_rollback(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Update(cmd) => run_update(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Disassociate(cmd) => {
                run_disassociate(cmd.clone(), db_path.as_deref(), fmt).await
            }
            Commands::Associations(cmd) => {
                run_associations(cmd.clone(), db_path.as_deref(), fmt).await
            }
            Commands::Traverse(cmd) => run_traverse(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::Path(cmd) => run_path(cmd.clone(), db_path.as_deref(), fmt).await,
            Commands::ProbeFiltered(cmd) => {
                run_probe_filtered(cmd.clone(), db_path.as_deref(), fmt).await
            }
            Commands::Stats(_cmd) => run_stats(db_path.as_deref(), fmt).await,
            Commands::Metrics(cmd) => run_metrics(db_path.as_deref(), fmt, cmd.reset).await,
            Commands::Watch(cmd) => {
                let filter = EventFilter::parse(&cmd.filter).ok_or_else(|| {
                    CliError::Validation(format!(
                        "invalid filter '{}': use all, injected, updated, deleted, associated, or disassociated",
                        cmd.filter
                    ))
                })?;
                run_watch(
                    db_path.as_deref(),
                    filter,
                    cmd.ttl_cleanup.ttl_cleanup_interval,
                )
                .await
            }
            Commands::ProbeGraph(cmd) => {
                run_probe_graph(cmd.clone(), db_path.as_deref(), fmt).await
            }
            #[cfg(feature = "mcp")]
            Commands::Mcp(cmd) => match cmd {
                crate::cli::McpCommands::Serve(args) => {
                    use crate::mcp::{Transport, TransportType};
                    let transport = match args.transport {
                        TransportType::Stdio => Transport::Stdio,
                        TransportType::StreamableHttp => {
                            let bind_str = args.bind.as_deref().unwrap_or("127.0.0.1:8080");
                            let bind = bind_str.parse::<std::net::SocketAddr>().map_err(|e| {
                                crate::cli::CliError::Config(format!("Invalid bind address: {e}"))
                            })?;
                            Transport::StreamableHttp { bind }
                        }
                    };
                    let config = crate::mcp::McpConfig {
                        transport,
                        bind: args.bind.clone(),
                        database: db_path,
                        auth_token: std::env::var("CSM_MCP_BEARER_TOKEN").ok(),
                        allowed_hosts: allowed_hosts(&args.allowed_hosts),
                        allowed_origins: args.allowed_origins.clone(),
                        ttl_cleanup_interval: args.ttl_cleanup.ttl_cleanup_interval,
                    };
                    crate::mcp::serve(config)
                        .await
                        .map_err(|e| crate::cli::CliError::Persistence(e.to_string()))
                }
            },
        };
        result.map(|_| ((), fmt))
    }
}

/// Parse arguments, initialise tracing, dispatch, and map the result to a process exit code.
///
/// Sync on purpose: `run_async` is a `#[tokio::main]` entry point, so the runtime is built and
/// torn down here rather than in each binary.
pub fn main() -> std::process::ExitCode {
    use clap::Parser;
    use native::{CliArgs, ExitCode, format_error, run_async, tracing_level};
    use tracing_subscriber::FmtSubscriber;

    let args = CliArgs::parse();
    let output_format = args.output_format;
    if std::env::var("NO_COLOR").is_ok() {
        colored::control::set_override(false);
    }
    let _ = tracing::subscriber::set_global_default(
        FmtSubscriber::builder()
            .with_max_level(tracing_level(args.verbose))
            .with_target(false)
            .with_writer(std::io::stderr)
            .finish(),
    );
    match run_async(args) {
        Ok(_) => std::process::ExitCode::from(ExitCode::Success as u8),
        Err(ref e) => {
            eprintln!("{}", format_error(e, output_format));
            std::process::ExitCode::from(ExitCode::from(e) as u8)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::native::*;
    use std::path::Path;

    #[test]
    fn verbosity_saturates_at_trace() {
        assert_eq!(tracing_level(0), Level::ERROR);
        assert_eq!(tracing_level(1), Level::WARN);
        assert_eq!(tracing_level(2), Level::INFO);
        assert_eq!(tracing_level(3), Level::DEBUG);
        assert_eq!(tracing_level(4), Level::TRACE);
        assert_eq!(tracing_level(u8::MAX), Level::TRACE);
    }

    #[test]
    fn errors_preserve_the_message_and_json_envelope() -> Result<(), serde_json::Error> {
        let err = CliError::Config("bad \"path\"".into());
        let json = format_error(&err, OutputFormat::Json);
        let value: serde_json::Value = serde_json::from_str(&json)?;
        assert_eq!(
            value,
            serde_json::json!({"status": "error", "error": err.to_string()})
        );
        let table = format_error(&err, OutputFormat::Table);
        assert!(table.ends_with(&format!(": {err}")));
        Ok(())
    }

    #[test]
    fn explicit_database_precedes_index_validation() -> Result<(), CliError> {
        let db = Path::new("explicit.db");
        let index = Path::new("index.db");
        let resolved = resolve_database_path(Some(db), false, Some(index))?;
        assert_eq!(resolved.as_deref(), Some(db));
        Ok(())
    }

    #[test]
    fn custom_index_requires_git_local() -> Result<(), CliError> {
        let index = Path::new("custom.db");
        assert!(matches!(
            resolve_database_path(None, false, Some(index)),
            Err(CliError::Config(message)) if message.contains("--git-local")
        ));
        let resolved = resolve_database_path(None, true, Some(index))?;
        assert_eq!(resolved.as_deref(), Some(index));
        Ok(())
    }

    #[cfg(feature = "mcp")]
    #[test]
    fn empty_hosts_keep_transport_defaults() {
        assert_eq!(allowed_hosts(&[]), None);
        let hosts = vec!["memory.example".to_string(), "localhost".to_string()];
        assert_eq!(allowed_hosts(&hosts), Some(hosts));
    }
}
