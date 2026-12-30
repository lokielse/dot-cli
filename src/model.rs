//! What a scan measures.

use std::{cmp::Reverse, collections::BTreeMap, ops::AddAssign};

use tokei::LanguageType;

use crate::scan::ScanEvent;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub files: u64,
    pub code: u64,
    pub comments: u64,
    pub blanks: u64,
}

impl Counts {
    pub fn lines(&self) -> u64 {
        self.code + self.comments + self.blanks
    }
}

impl AddAssign for Counts {
    fn add_assign(&mut self, other: Self) {
        self.files += other.files;
        self.code += other.code;
        self.comments += other.comments;
        self.blanks += other.blanks;
    }
}

/// One counted file. `counts.files` is always 1.
#[derive(Clone, Debug)]
pub struct FileStat {
    pub language: LanguageType,
    /// Path relative to the scanned root.
    pub path: String,
    pub counts: Counts,
}

#[derive(Default, Debug)]
pub struct LanguageStat {
    pub counts: Counts,
    pub files: Vec<FileStat>,
}

#[derive(Default, Debug)]
pub struct Report {
    pub total: Counts,
    pub languages: BTreeMap<LanguageType, LanguageStat>,
    /// Files and directories that could not be read.
    pub skipped: u64,
}

impl Report {
    pub fn add(&mut self, file: FileStat) {
        self.total += file.counts;
        let language = self.languages.entry(file.language).or_default();
        language.counts += file.counts;
        language.files.push(file);
    }

    /// Languages with the most code first.
    pub fn by_code(&self) -> Vec<(LanguageType, Counts)> {
        let mut languages: Vec<_> = self
            .languages
            .iter()
            .map(|(language, stat)| (*language, stat.counts))
            .collect();
        languages.sort_by_key(|(language, counts)| (Reverse(counts.code), language.name()));
        languages
    }

    pub fn ingest(&mut self, event: ScanEvent) {
        match event {
            ScanEvent::File(file) => self.add(file),
            ScanEvent::Skipped => self.skipped += 1,
        }
    }
}
