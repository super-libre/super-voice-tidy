// SPDX-License-Identifier: GPL-3.0-only
//! Tidy on the command line, for people and for other tools:
//!
//! ```text
//! cargo run --release --example tidy < transcripts.txt
//! ```
//!
//! One text per line in, one cleaned line out. `--help` lists the arguments;
//! `super_voice_backend_tidy::cli` is where they are read.

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let output = io::BufWriter::new(io::stdout().lock());
    match super_voice_backend_tidy::cli::run(&args, io::stdin().lock(), output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(io::stderr(), "tidy: {message}");
            ExitCode::from(2)
        }
    }
}
