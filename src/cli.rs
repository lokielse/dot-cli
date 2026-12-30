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

    /// Print JSON instead of opening the interactive view
    #[arg(long)]
    pub json: bool,

    /// Write the report to FILE; a name ending in .json selects JSON
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

impl Args {
    pub fn wants_json(&self) -> bool {
        let json_file = |path: &PathBuf| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        };
        self.json || self.output.as_ref().is_some_and(json_file)
    }
}
