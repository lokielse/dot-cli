use std::{
    fs,
    io::{self, ErrorKind, IsTerminal, Write},
    process::ExitCode,
};

use clap::Parser;
use dot_cli::{cli::Args, json, plain, scan, tui};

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

    let interactive = !args.json && args.output.is_none();
    if interactive && io::stdin().is_terminal() && io::stdout().is_terminal() {
        return tui::run(root, args.all).map_err(|error| describe(&error));
    }

    let previous_output = args
        .output
        .as_ref()
        .and_then(|path| path.canonicalize().ok());
    let report = scan::run(root, args.all, previous_output);
    if report.skipped > 0 {
        let noun = if report.skipped == 1 { "file" } else { "files" };
        eprintln!("dot: {} {noun} could not be read", report.skipped);
    }

    // Rendered in memory first, so that a failure leaves no partial file.
    let mut text = Vec::new();
    if args.wants_json() {
        json::write(&report, &mut text)
    } else {
        plain::write_table(&report, &mut text)
    }
    .map_err(|error| describe(&error))?;

    if let Some(path) = &args.output {
        return fs::write(path, text)
            .map_err(|error| format!("{}: {}", path.display(), describe(&error)));
    }
    let mut out = io::stdout().lock();
    match out.write_all(&text).and_then(|()| out.flush()) {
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
