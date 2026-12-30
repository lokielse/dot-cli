//! The report as JSON, for scripts.

use std::io::{self, Write};

use serde::Serialize;

use crate::model::{Counts, Report};

#[derive(Serialize)]
struct Document {
    total: Numbers,
    languages: Vec<Language>,
    /// Files and directories that could not be read.
    unreadable: u64,
}

#[derive(Serialize)]
struct Language {
    name: &'static str,
    /// Share of the total code, rounded to two decimals.
    percent: f64,
    #[serde(flatten)]
    numbers: Numbers,
}

#[derive(Serialize)]
struct Numbers {
    files: u64,
    lines: u64,
    code: u64,
    comments: u64,
    blanks: u64,
}

impl From<Counts> for Numbers {
    fn from(counts: Counts) -> Self {
        Self {
            files: counts.files,
            lines: counts.lines(),
            code: counts.code,
            comments: counts.comments,
            blanks: counts.blanks,
        }
    }
}

pub fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let whole = report.total.code.max(1) as f64;
    let languages = report
        .by_code()
        .into_iter()
        .map(|(language, counts)| Language {
            name: language.name(),
            percent: (counts.code as f64 / whole * 10_000.0).round() / 100.0,
            numbers: counts.into(),
        })
        .collect();
    let document = Document {
        total: report.total.into(),
        languages,
        unreadable: report.skipped,
    };
    serde_json::to_writer_pretty(&mut *out, &document)?;
    writeln!(out)
}
