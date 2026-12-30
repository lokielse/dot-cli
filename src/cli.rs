//! Command-line arguments.

use std::path::PathBuf;

use clap::Parser;

/// Count code by language.
#[derive(Parser, Debug)]
#[command(name = "dot", version, about)]
pub struct Args {
    /// Directory or file to count
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Also count ignored, hidden, dependency and build files
    #[arg(short, long)]
    pub all: bool,
}
