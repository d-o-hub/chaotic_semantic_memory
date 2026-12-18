//! Thin shim: the dispatcher lives in `chaotic_semantic_memory::cli::entry` (ADR-0110).

fn main() -> std::process::ExitCode {
    chaotic_semantic_memory::cli::entry::main()
}
