#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod cli;
mod compare;
mod compare_diff;
#[cfg(test)]
mod compare_diff_tests;
#[cfg(test)]
mod compare_tests;
mod dataset;
mod digest;
mod generator;
mod memory_adapter;
mod metrics;
mod reader;
mod report;
mod runner;
mod scorer;
mod types;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Generate {
            out_dir,
            count,
            seed,
            min_turns,
            max_turns,
        }) => {
            println!(
                "Generating dataset to {} with {} sessions (seed: {}, turns: {}-{})...",
                out_dir.display(),
                count,
                seed,
                min_turns,
                max_turns
            );
            std::fs::create_dir_all(&out_dir)?;

            let sessions =
                generator::generate_sessions_with_range(seed, count, min_turns, max_turns);
            let queries = generator::generate_queries(&sessions);

            let sessions_path = out_dir.join("sessions.jsonl");
            let mut sessions_content = String::new();
            for s in sessions {
                sessions_content.push_str(&serde_json::to_string(&s)?);
                sessions_content.push('\n');
            }
            std::fs::write(sessions_path, sessions_content)?;

            let queries_path = out_dir.join("queries.jsonl");
            let mut queries_content = String::new();
            for q in queries {
                queries_content.push_str(&serde_json::to_string(&q)?);
                queries_content.push('\n');
            }
            std::fs::write(queries_path, queries_content)?;

            let manifest_path = out_dir.join("manifest.json");
            let manifest = serde_json::json!({
                "version": "v1",
                "seed": seed,
                "session_count": count,
            });
            std::fs::write(manifest_path, serde_json::to_string_pretty(&manifest)?)?;

            println!("Generation complete.");
        }
        Some(Commands::Compare {
            baseline,
            candidate,
            out_dir,
            fail_on_recall_at_5_drop,
        }) => {
            // An unreadable input is exit 2 (could not run), never a verdict: the three-code
            // rule this repository applies to its gates (ADR-0108).
            let load = |dir: &std::path::Path| match compare::Run::load(dir) {
                Ok(run) => run,
                Err(err) => {
                    eprintln!("error: {err:#}");
                    std::process::exit(2);
                }
            };
            let base = load(&baseline);
            let cand = load(&candidate);
            let comparison = compare::compare(&base, &cand, fail_on_recall_at_5_drop);
            let out = out_dir.unwrap_or_else(|| candidate.clone());
            match compare::write_artifacts(&out, &comparison) {
                Ok((json, md)) => {
                    println!("wrote {}", json.display());
                    println!("wrote {}", md.display());
                }
                Err(err) => {
                    eprintln!("error: {err:#}");
                    std::process::exit(2);
                }
            }
            println!("verdict: {:?}", comparison.verdict);
            for reason in &comparison.reasons {
                println!("  - {reason}");
            }
            std::process::exit(compare::exit_code(&comparison));
        }
        None => {
            runner::run(cli).await?;
        }
    }

    Ok(())
}
