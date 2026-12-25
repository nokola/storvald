//! Rinko as a program of its own (`rinko::program`).

use std::process::ExitCode;

use rinko::program;

/// Reading a project takes a fifth less time than with the system's own.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    program::skip_checks().unwrap_or_else(|| program::start(&std::env::args().skip(1).collect::<Vec<String>>()))
}
