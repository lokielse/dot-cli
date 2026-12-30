//! State of the interactive view: what is shown, in which order, and what is
//! selected. Knows nothing about the terminal.

use std::{cmp::Ordering, time::Duration};

use tokei::LanguageType;

use crate::{
    model::{Counts, Report},
    scan::ScanEvent,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Name,
    Percent,
    Code,
    Files,
    Lines,
    Comments,
    Blanks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Languages,
    Files(LanguageType),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub language: LanguageType,
    pub counts: Counts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Up,
    Down,
    PageUp,
    PageDown,
    Top,
    Bottom,
    SortLeft,
    SortRight,
    SortBy(Column),
    Reverse,
    Open,
    Back,
    Quit,
}

pub struct App {
    pub root: String,
    pub report: Report,
    pub view: View,
    pub sort: Column,
    pub descending: bool,
    pub selected: usize,
    /// How long the scan took, once it is done.
    pub finished: Option<Duration>,
    pub should_quit: bool,
    /// Counts redraws, to animate the spinner.
    pub tick: usize,
    rows: Vec<Row>,
    /// Until the user moves, the selection stays on the first row.
    moved: bool,
    /// Where to return to from the files of a language.
    saved: Option<Saved>,
}

struct Saved {
    language: String,
    sort: Column,
    descending: bool,
    moved: bool,
}

impl App {
    pub fn new(root: String) -> Self {
        Self {
            root,
            report: Report::default(),
            view: View::Languages,
            sort: Column::Code,
            descending: true,
            selected: 0,
            finished: None,
            should_quit: false,
            tick: 0,
            rows: Vec::new(),
            moved: false,
            saved: None,
        }
    }

    pub fn ingest(&mut self, events: impl IntoIterator<Item = ScanEvent>) {
        let files = self.report.total.files;
        for event in events {
            self.report.ingest(event);
        }
        if self.report.total.files != files {
            self.rebuild();
        }
    }

    /// `visible` are the columns on screen, `page` the number of rows that fit.
    pub fn apply(&mut self, action: Action, visible: &[Column], page: usize) {
        match action {
            Action::Up => self.select(self.selected.saturating_sub(1)),
            Action::Down => self.select(self.selected + 1),
            Action::PageUp => self.select(self.selected.saturating_sub(page.max(1))),
            Action::PageDown => self.select(self.selected + page.max(1)),
            Action::Top => self.select(0),
            Action::Bottom => self.select(usize::MAX),
            Action::SortLeft => self.cycle_sort(visible, visible.len().saturating_sub(1)),
            Action::SortRight => self.cycle_sort(visible, 1),
            Action::SortBy(column) if column == self.sort => self.reverse(),
            Action::SortBy(column) => self.sort_by(column),
            Action::Reverse => self.reverse(),
            Action::Open => self.open(),
            Action::Back => self.back(),
            Action::Quit => self.should_quit = true,
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.rows.len().saturating_sub(1));
        self.moved = true;
    }

    fn cycle_sort(&mut self, visible: &[Column], step: usize) {
        if visible.is_empty() {
            return;
        }
        let current = visible.iter().position(|column| *column == self.sort);
        self.sort_by(visible[(current.unwrap_or(0) + step) % visible.len()]);
    }

    fn sort_by(&mut self, column: Column) {
        self.sort = column;
        self.descending = column != Column::Name;
        self.resort();
    }

    fn reverse(&mut self) {
        self.descending = !self.descending;
        self.resort();
    }

    fn open(&mut self) {
        let (View::Languages, Some(row)) = (self.view, self.rows.get(self.selected)) else {
            return;
        };
        self.saved = Some(Saved {
            language: row.name.clone(),
            sort: self.sort,
            descending: self.descending,
            moved: self.moved,
        });
        self.view = View::Files(row.language);
        self.sort = Column::Code;
        self.descending = true;
        self.selected = 0;
        self.moved = false;
        self.rebuild();
    }

    fn back(&mut self) {
        let Some(saved) = self.saved.take() else {
            return;
        };
        self.view = View::Languages;
        self.sort = saved.sort;
        self.descending = saved.descending;
        self.moved = saved.moved;
        self.rows = self.collect_rows();
        self.order_rows(Some(&saved.language));
    }

    /// Reads the rows from the report again, keeping the selection.
    fn rebuild(&mut self) {
        let selected = self.selected_name();
        self.rows = self.collect_rows();
        self.order_rows(selected.as_deref());
    }

    fn resort(&mut self) {
        let selected = self.selected_name();
        self.order_rows(selected.as_deref());
    }

    fn selected_name(&self) -> Option<String> {
        self.rows.get(self.selected).map(|row| row.name.clone())
    }

    fn collect_rows(&self) -> Vec<Row> {
        match self.view {
            View::Languages => self
                .report
                .languages
                .iter()
                .map(|(language, stat)| Row {
                    name: language.name().to_owned(),
                    language: *language,
                    counts: stat.counts,
                })
                .collect(),
            View::Files(language) => self
                .report
                .languages
                .get(&language)
                .into_iter()
                .flat_map(|stat| &stat.files)
                .map(|file| Row {
                    name: file.path.clone(),
                    language,
                    counts: file.counts,
                })
                .collect(),
        }
    }

    fn order_rows(&mut self, selected: Option<&str>) {
        let (sort, descending) = (self.sort, self.descending);
        self.rows.sort_unstable_by(|a, b| {
            let order = compare(sort, a, b);
            let order = if descending { order.reverse() } else { order };
            order.then_with(|| a.name.cmp(&b.name))
        });
        self.selected = selected
            .filter(|_| self.moved)
            .and_then(|name| self.rows.iter().position(|row| row.name == name))
            .unwrap_or(0);
    }

    pub fn finish(&mut self, elapsed: Duration) {
        self.finished = Some(elapsed);
    }

    /// Rows of the current view, in display order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The code count that percentages in the current view refer to.
    pub fn whole(&self) -> u64 {
        match self.view {
            View::Languages => self.report.total.code,
            View::Files(language) => self
                .report
                .languages
                .get(&language)
                .map_or(0, |stat| stat.counts.code),
        }
    }
}

fn compare(column: Column, a: &Row, b: &Row) -> Ordering {
    let key = |row: &Row| match column {
        Column::Name => 0,
        Column::Percent | Column::Code => row.counts.code,
        Column::Files => row.counts.files,
        Column::Lines => row.counts.lines(),
        Column::Comments => row.counts.comments,
        Column::Blanks => row.counts.blanks,
    };
    match column {
        Column::Name => a.name.cmp(&b.name),
        _ => key(a).cmp(&key(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FileStat;

    const ALL: &[Column] = &[
        Column::Name,
        Column::Percent,
        Column::Code,
        Column::Files,
        Column::Lines,
        Column::Comments,
        Column::Blanks,
    ];

    fn file(language: LanguageType, path: &str, code: u64, comments: u64) -> ScanEvent {
        ScanEvent::File(FileStat {
            language,
            path: path.to_owned(),
            counts: Counts {
                files: 1,
                code,
                comments,
                blanks: 0,
            },
        })
    }

    /// Code: Rust 30, C 10, Go 10. Comments: Go 9, C 5, Rust 3.
    fn app() -> App {
        let mut app = App::new("~/project".to_owned());
        app.ingest([
            file(LanguageType::Go, "a.go", 10, 9),
            file(LanguageType::C, "a.c", 10, 5),
            file(LanguageType::Rust, "a.rs", 10, 2),
            file(LanguageType::Rust, "b.rs", 20, 1),
        ]);
        app
    }

    fn names(app: &App) -> Vec<&str> {
        app.rows().iter().map(|row| row.name.as_str()).collect()
    }

    fn act(app: &mut App, action: Action) {
        app.apply(action, ALL, 2);
    }

    #[test]
    fn default_sort_is_code_descending() {
        assert_eq!(names(&app()), ["Rust", "C", "Go"]);
    }

    #[test]
    fn ties_break_by_name_in_both_directions() {
        let mut app = app();
        act(&mut app, Action::Reverse);
        assert_eq!(names(&app), ["C", "Go", "Rust"]);
    }

    #[test]
    fn sort_left_right_cycles_visible_columns() {
        let mut app = app();
        let visible = [Column::Name, Column::Code, Column::Comments];
        let mut seen = Vec::new();
        for _ in 0..3 {
            app.apply(Action::SortRight, &visible, 2);
            seen.push(app.sort);
        }
        assert_eq!(seen, [Column::Comments, Column::Name, Column::Code]);
        app.apply(Action::SortLeft, &visible, 2);
        app.apply(Action::SortLeft, &visible, 2);
        assert_eq!(app.sort, Column::Comments);
        assert_eq!(names(&app), ["Go", "C", "Rust"]);
    }

    #[test]
    fn sorting_by_name_starts_ascending() {
        let mut app = app();
        act(&mut app, Action::SortBy(Column::Name));
        assert_eq!(names(&app), ["C", "Go", "Rust"]);
        act(&mut app, Action::SortBy(Column::Name));
        assert_eq!(names(&app), ["Rust", "Go", "C"]);
        act(&mut app, Action::SortBy(Column::Comments));
        assert_eq!(names(&app), ["Go", "C", "Rust"]);
    }

    #[test]
    fn selection_follows_the_row() {
        let mut app = app();
        act(&mut app, Action::Down);
        assert_eq!(app.rows()[app.selected].name, "C");
        act(&mut app, Action::Reverse);
        assert_eq!(app.rows()[app.selected].name, "C");
        app.ingest([file(LanguageType::C, "b.c", 100, 0)]);
        act(&mut app, Action::Reverse);
        assert_eq!(app.selected, 0);
        assert_eq!(app.rows()[app.selected].name, "C");
    }

    #[test]
    fn until_moved_selection_stays_on_top() {
        let mut app = app();
        app.ingest([file(LanguageType::Go, "b.go", 100, 0)]);
        assert_eq!(app.selected, 0);
        assert_eq!(app.rows()[0].name, "Go");
    }

    #[test]
    fn open_and_back() {
        let mut app = app();
        act(&mut app, Action::SortBy(Column::Files));
        act(&mut app, Action::Bottom);
        act(&mut app, Action::Top);
        assert_eq!(app.rows()[app.selected].name, "Rust");
        act(&mut app, Action::Down);
        act(&mut app, Action::Up);
        act(&mut app, Action::Open);
        assert_eq!(app.view, View::Files(LanguageType::Rust));
        assert_eq!(names(&app), ["b.rs", "a.rs"]);
        assert_eq!(app.whole(), 30);
        assert_eq!((app.selected, app.sort), (0, Column::Code));

        // Opening a file does nothing.
        act(&mut app, Action::Open);
        assert_eq!(names(&app), ["b.rs", "a.rs"]);

        act(&mut app, Action::Down);
        act(&mut app, Action::Back);
        assert_eq!(app.view, View::Languages);
        assert_eq!(app.sort, Column::Files);
        assert_eq!(app.rows()[app.selected].name, "Rust");

        act(&mut app, Action::Back);
        assert_eq!(app.view, View::Languages);
        assert!(!app.should_quit);
    }

    #[test]
    fn back_returns_to_a_lower_row() {
        let mut app = app();
        act(&mut app, Action::Bottom);
        act(&mut app, Action::Open);
        assert_eq!(names(&app), ["a.go"]);
        act(&mut app, Action::Back);
        assert_eq!(app.rows()[app.selected].name, "Go");
    }

    #[test]
    fn movement_clamps() {
        let mut app = app();
        act(&mut app, Action::Up);
        assert_eq!(app.selected, 0);
        act(&mut app, Action::PageDown);
        assert_eq!(app.selected, 2);
        act(&mut app, Action::Down);
        act(&mut app, Action::PageDown);
        assert_eq!(app.selected, 2);
        act(&mut app, Action::PageUp);
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn empty_app_accepts_every_action() {
        let mut app = App::new(String::new());
        for action in [
            Action::Up,
            Action::Down,
            Action::PageUp,
            Action::PageDown,
            Action::Top,
            Action::Bottom,
            Action::SortLeft,
            Action::SortRight,
            Action::Reverse,
            Action::Open,
            Action::Back,
        ] {
            act(&mut app, action);
        }
        assert_eq!((app.selected, app.rows().len()), (0, 0));
        assert_eq!(app.view, View::Languages);
    }

    #[test]
    fn quit_and_finish_are_recorded() {
        let mut app = app();
        act(&mut app, Action::Quit);
        assert!(app.should_quit);
        app.finish(Duration::from_millis(5));
        assert_eq!(app.finished, Some(Duration::from_millis(5)));
    }
}
