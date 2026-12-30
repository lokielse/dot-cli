//! The report as plain text, for pipes and files.

use std::{
    cmp::Reverse,
    io::{self, Write},
};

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

    let mut languages: Vec<_> = report.languages.iter().collect();
    languages.sort_by_key(|(language, stat)| (Reverse(stat.counts.code), language.name()));

    let mut rows = vec![HEADERS.map(str::to_owned)];
    rows.extend(
        languages
            .iter()
            .map(|(language, stat)| row(language.name(), &stat.counts, report.total.code)),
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
