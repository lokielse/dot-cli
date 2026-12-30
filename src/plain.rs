//! The report as plain text, for pipes and files.

use std::io::{self, Write};

use crate::{
    format::{percent, thousands},
    model::{Counts, Report},
};

const HEADERS: [&str; 7] = [
    "Language", "%", "code", "files", "lines", "comments", "blanks",
];

pub fn write_table(report: &Report, out: &mut impl Write) -> io::Result<()> {
    if report.languages.is_empty() {
        return writeln!(out, "No code found");
    }

    let mut rows = vec![HEADERS.map(str::to_owned)];
    rows.extend(
        report
            .by_code()
            .iter()
            .map(|(language, counts)| row(language.name(), counts, report.total.code)),
    );
    rows.push(row("Total", &report.total, report.total.code));

    let widths: [usize; 7] =
        std::array::from_fn(|i| rows.iter().map(|row| row[i].len()).max().unwrap_or(0));
    for row in &rows {
        write!(out, "{:<1$}", row[0], widths[0])?;
        for (cell, width) in row.iter().zip(widths).skip(1) {
            write!(out, "  {cell:>width$}")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn row(name: &str, counts: &Counts, total_code: u64) -> [String; 7] {
    [
        name.to_owned(),
        percent(counts.code, total_code),
        thousands(counts.code),
        thousands(counts.files),
        thousands(counts.lines()),
        thousands(counts.comments),
        thousands(counts.blanks),
    ]
}
