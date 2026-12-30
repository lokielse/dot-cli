use std::{
    io::{self, BufWriter, ErrorKind, IsTerminal, Write},
    process::ExitCode,
};

use clap::Parser;
use dot_cli::{cli::Args, plain, scan, tui};

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dot: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), String> {
    let root = args
        .path
        .canonicalize()
        .map_err(|error| format!("{}: {}", args.path.display(), describe(&error)))?;

    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        return tui::run(root, args.all).map_err(|error| describe(&error));
    }

    let report = scan::run(root, args.all);
    if report.skipped > 0 {
        let noun = if report.skipped == 1 { "file" } else { "files" };
        eprintln!("dot: {} {noun} could not be read", report.skipped);
    }

    let mut out = BufWriter::new(io::stdout().lock());
    match plain::write_table(&report, &mut out).and_then(|()| out.flush()) {
        // The reader has seen enough, as in `dot | head -1`.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result.map_err(|error| describe(&error)),
    }
}

/// The system's message without Rust's "(os error N)" suffix.
fn describe(error: &io::Error) -> String {
    let text = error.to_string();
    match text.find(" (os error") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}
