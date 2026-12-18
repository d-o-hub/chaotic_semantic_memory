//! Thin shim: the dispatcher lives in `chaotic_semantic_memory::cli::entry` (ADR-0110).

#[cfg(feature = "cli")]
fn main() -> std::process::ExitCode {
    chaotic_semantic_memory::cli::entry::main()
}

#[cfg(not(feature = "cli"))]
fn main() {
    eprintln!("CLI is not available. Build with --features cli to enable.");
    std::process::exit(1);
}
