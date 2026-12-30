//! Draws the application state. Never changes it.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    app::{App, Column, Row, View},
    format::{duration, percent, thousands},
    palette::{self, Depth},
};

use donut::Donut;

mod donut;

const MAX_WIDTH: u16 = 120;
/// Below this width the donut is hidden.
const DONUT_MIN_WIDTH: u16 = 96;
/// Below this height the totals are hidden, so that the table keeps some rows.
const TOTALS_MIN_HEIGHT: u16 = 14;
/// Languages with a slice of their own; the others share a grey one.
const DONUT_SLICES: usize = 8;
/// Space for the selection marker.
const GUTTER: u16 = 2;
const COLUMN_GAP: u16 = 2;
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Columns in the order in which they make room on narrow screens.
const DROP_ORDER: [Column; 5] = [
    Column::Blanks,
    Column::Comments,
    Column::Lines,
    Column::Files,
    Column::Percent,
];

/// What fits on the screen, and where.
pub struct Layout {
    pub columns: Vec<Column>,
    pub donut: bool,
    /// Where each column header is, for mouse clicks.
    pub header_hits: Vec<(Rect, Column)>,
    /// Table rows that fit.
    pub page: usize,
    header: Rect,
    totals: Option<Rect>,
    body: Rect,
    hints: Rect,
}

pub fn layout(app: &App, area: Rect) -> Layout {
    let margin = if area.width >= 60 { 2 } else { 0 };
    let content = Rect {
        x: area.x + margin,
        width: (area.width - 2 * margin).min(MAX_WIDTH),
        ..area
    };
    let line = |y: u16, height: u16| {
        Rect {
            y: content.y.saturating_add(y),
            height,
            ..content
        }
        .intersection(content)
    };

    let roomy = area.height >= TOTALS_MIN_HEIGHT;
    let (top, bottom) = match (roomy, area.height) {
        (true, _) => (5, 2),
        (false, 6..) => (1, 1),
        (false, _) => (1, 0),
    };
    let mut body = line(top, area.height.saturating_sub(top + bottom));

    let donut = app.view == View::Languages
        && !app.rows().is_empty()
        && area.width >= DONUT_MIN_WIDTH
        && body.height >= donut::HEIGHT;
    let full_body = body;
    if donut {
        let used = donut::WIDTH + 4;
        body.x += used;
        body.width -= used;
    }

    let (columns, header_hits) = place_columns(app, body);
    Layout {
        columns,
        donut,
        header_hits,
        page: usize::from(body.height.saturating_sub(1)),
        header: line(0, 1),
        totals: roomy.then(|| line(2, 2)),
        body: full_body,
        hints: line(area.height.saturating_sub(1), bottom.min(1)),
    }
}

/// Chooses the columns that fit into `table` and places them.
fn place_columns(app: &App, table: Rect) -> (Vec<Column>, Vec<(Rect, Column)>) {
    let mut columns = vec![
        Column::Name,
        Column::Percent,
        Column::Code,
        Column::Files,
        Column::Lines,
        Column::Comments,
        Column::Blanks,
    ];
    let name_width = match app.view {
        View::Languages => 18,
        View::Files(_) => {
            columns.retain(|column| *column != Column::Files);
            26
        }
    };

    let width_of = |column: Column| -> u16 {
        // One extra cell for the sort arrow.
        let title = title(column, app.view).width() + 1;
        let largest = |value: fn(&Row) -> u64| {
            let max = app.rows().iter().map(value).max().unwrap_or(0);
            thousands(max).len()
        };
        let content = match column {
            Column::Name => 0,
            Column::Percent => "100.0%".len(),
            Column::Code => largest(|row| row.counts.code),
            Column::Files => largest(|row| row.counts.files),
            Column::Lines => largest(|row| row.counts.lines()),
            Column::Comments => largest(|row| row.counts.comments),
            Column::Blanks => largest(|row| row.counts.blanks),
        };
        title.max(content) as u16
    };
    let mut widths: Vec<(Column, u16)> = columns
        .iter()
        .filter(|column| **column != Column::Name)
        .map(|column| (*column, width_of(*column)))
        .collect();
    let needed = |widths: &[(Column, u16)]| -> u16 {
        widths.iter().map(|(_, width)| width + COLUMN_GAP).sum()
    };
    for column in DROP_ORDER {
        if GUTTER + name_width + needed(&widths) <= table.width {
            break;
        }
        if column != app.sort {
            widths.retain(|(kept, _)| *kept != column);
        }
    }
    columns
        .retain(|column| *column == Column::Name || widths.iter().any(|(kept, _)| kept == column));

    let name = Rect {
        x: table.x.saturating_add(GUTTER),
        width: table.width.saturating_sub(GUTTER + needed(&widths)),
        height: 1,
        ..table
    };
    let mut hits = vec![(name.intersection(table), Column::Name)];
    let mut x = name.right();
    for (column, width) in widths {
        x += COLUMN_GAP;
        let cell = Rect {
            x,
            width,
            height: 1,
            ..table
        };
        hits.push((cell.intersection(table), column));
        x += width;
    }
    (columns, hits)
}

pub fn draw(frame: &mut Frame, app: &App, layout: &Layout, depth: Depth) {
    draw_header(frame, app, layout.header);
    if let Some(area) = layout.totals {
        draw_totals(frame, app, area);
    }
    if app.rows().is_empty() {
        let message = match app.finished {
            Some(_) => "No code found",
            None => "Scanning…",
        };
        let middle = Rect {
            y: layout.body.y + layout.body.height / 2,
            height: layout.body.height.min(1),
            ..layout.body
        };
        put(frame, middle, Line::from(message.dim()).centered());
    } else {
        if layout.donut {
            draw_donut(frame, app, layout.body, depth);
        }
        draw_table(frame, app, layout, depth);
    }
    draw_hints(frame, app, layout);
}

/// Draws one line, clipped to the screen.
fn put(frame: &mut Frame, area: Rect, line: Line) {
    let area = area.intersection(frame.area());
    if !area.is_empty() {
        frame.render_widget(Paragraph::new(line), area);
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let files = app.report.total.files;
    let noun = if files == 1 { "file" } else { "files" };
    let mut status = vec![format!("{} {noun} · ", thousands(files)).dim()];
    status.push(match app.finished {
        Some(elapsed) => duration(elapsed).dim(),
        None => SPINNER[app.tick % SPINNER.len()].green(),
    });
    if app.report.skipped > 0 {
        let skipped = format!(" · {} unreadable", thousands(app.report.skipped));
        status.push(skipped.yellow());
    }
    let status = Line::from(status);

    let name = "dot";
    let mut place = app.root.clone();
    if let View::Files(language) = app.view {
        place = format!("{place} › {}", language.name());
    }
    let wide_enough = usize::from(area.width) >= status.width() + name.len() + 16;
    let reserved = if wide_enough { status.width() + 2 } else { 0 };
    let room = usize::from(area.width).saturating_sub(name.len() + 2 + reserved);
    let left = Line::from(vec![
        name.green().bold(),
        Span::raw("  "),
        Span::raw(keep_tail(&place, room)),
    ]);
    put(frame, area, left);
    if wide_enough {
        let status_area = Rect {
            x: area.right() - status.width() as u16,
            width: status.width() as u16,
            ..area
        };
        put(frame, status_area, status);
    }
}

fn draw_totals(frame: &mut Frame, app: &App, area: Rect) {
    let total = &app.report.total;
    let tiles = [
        (total.code, "code"),
        (total.files, "files"),
        (total.lines(), "lines"),
        (total.comments, "comments"),
        (total.blanks, "blanks"),
    ];
    let widest = thousands(total.lines()).len().max("comments".len()) as u16;
    let step = (area.width / tiles.len() as u16).clamp(widest + 2, 20);
    for (i, (value, caption)) in tiles.into_iter().enumerate() {
        let tile = Rect {
            x: area.x + i as u16 * step,
            width: widest,
            height: 1,
            ..area
        };
        // A clipped number would be a wrong number.
        if tile.right() > area.right() {
            break;
        }
        let number = thousands(value).bold();
        let number = if i == 0 { number.green() } else { number };
        put(frame, tile, Line::from(number));
        let below = Rect {
            y: tile.y + 1,
            ..tile
        };
        put(frame, below, Line::from(caption.dim()));
    }
}

fn draw_donut(frame: &mut Frame, app: &App, body: Rect, depth: Depth) {
    let mut languages: Vec<_> = app
        .report
        .languages
        .iter()
        .map(|(language, stat)| (stat.counts.code, *language))
        .collect();
    languages.sort_unstable_by_key(|(code, language)| (std::cmp::Reverse(*code), language.name()));
    let rest = languages.split_off(DONUT_SLICES.min(languages.len()));
    let mut slices: Vec<(u64, Color)> = languages
        .into_iter()
        .map(|(code, language)| (code, palette::color(language, depth)))
        .collect();
    slices.push((rest.iter().map(|(code, _)| code).sum(), Color::DarkGray));

    let area = Rect {
        width: donut::WIDTH,
        height: donut::HEIGHT,
        ..body
    };
    let donut = Donut {
        slices: &slices,
        label: &thousands(app.report.total.code),
        caption: "code",
    };
    frame.render_widget(donut, area.intersection(frame.area()));
}

fn draw_table(frame: &mut Frame, app: &App, layout: &Layout, depth: Depth) {
    for (area, column) in &layout.header_hits {
        let active = *column == app.sort;
        let arrow = match (active, app.descending) {
            (false, _) => " ",
            (true, true) => "▾",
            (true, false) => "▴",
        };
        let title = title(*column, app.view);
        let line = match column {
            Column::Name => Line::from(format!("{arrow} {title}")),
            _ => Line::from(format!("{arrow}{title}")).right_aligned(),
        };
        let line = if active { line.bold() } else { line.dim() };
        put(frame, *area, line);
    }

    let rows = app.rows();
    let whole = app.whole();
    let last_start = rows.len().saturating_sub(layout.page);
    let start = app.selected.saturating_sub(layout.page / 2).min(last_start);
    for (i, row) in rows.iter().enumerate().skip(start).take(layout.page) {
        let below = 1 + (i - start) as u16;
        let selected = i == app.selected;
        for (header, column) in &layout.header_hits {
            let area = Rect {
                y: header.y + below,
                ..*header
            };
            let line = match column {
                Column::Name => {
                    if selected {
                        let marker = Rect {
                            x: area.x.saturating_sub(GUTTER),
                            width: 1,
                            ..area
                        };
                        put(frame, marker, Line::from("▌".green()));
                    }
                    let room = usize::from(area.width).saturating_sub(2);
                    let name = match app.view {
                        View::Languages => row.name.clone(),
                        View::Files(_) => keep_tail(&row.name, room),
                    };
                    Line::from(vec![
                        Span::styled("● ", Style::new().fg(palette::color(row.language, depth))),
                        Span::raw(name),
                    ])
                }
                _ => {
                    let text = value(*column, row, whole);
                    let text = match column {
                        Column::Percent => text.dim(),
                        _ => Span::raw(text),
                    };
                    Line::from(text).right_aligned()
                }
            };
            let line = if selected {
                line.patch_style(Modifier::BOLD)
            } else {
                line
            };
            put(frame, area, line);
        }
    }
}

fn draw_hints(frame: &mut Frame, app: &App, layout: &Layout) {
    let mut hints = vec![("↑↓", "move"), ("←→", "sort column"), ("r", "reverse")];
    hints.push(match app.view {
        View::Languages => ("⏎", "files"),
        View::Files(_) => ("esc", "back"),
    });
    hints.push(("q", "quit"));

    let position = (app.rows().len() > layout.page).then(|| {
        let total = thousands(app.rows().len() as u64);
        format!("{} / {total}", thousands(app.selected as u64 + 1))
    });
    let reserved = position.as_ref().map_or(0, |text| text.len() + 2);
    let room = usize::from(layout.hints.width).saturating_sub(reserved);

    let width = |hints: &[(&str, &str)]| -> usize {
        let each = |(key, text): &(&str, &str)| key.width() + 1 + text.width();
        hints.iter().map(each).sum::<usize>() + 3 * hints.len().saturating_sub(1)
    };
    // How to quit is the last hint to go.
    while hints.len() > 1 && width(&hints) > room {
        hints.remove(hints.len() - 2);
    }
    let mut spans = Vec::new();
    for (i, (key, text)) in hints.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(key.bold());
        spans.push(format!(" {text}").dim());
    }
    put(frame, layout.hints, Line::from(spans));
    if let Some(position) = position.filter(|_| room > 0) {
        put(
            frame,
            layout.hints,
            Line::from(position.dim()).right_aligned(),
        );
    }
}

fn title(column: Column, view: View) -> &'static str {
    match (column, view) {
        (Column::Name, View::Languages) => "Language",
        (Column::Name, View::Files(_)) => "File",
        (Column::Percent, _) => "%",
        (Column::Code, _) => "code",
        (Column::Files, _) => "files",
        (Column::Lines, _) => "lines",
        (Column::Comments, _) => "comments",
        (Column::Blanks, _) => "blanks",
    }
}

fn value(column: Column, row: &Row, whole: u64) -> String {
    match column {
        Column::Name => row.name.clone(),
        Column::Percent => percent(row.counts.code, whole),
        Column::Code => thousands(row.counts.code),
        Column::Files => thousands(row.counts.files),
        Column::Lines => thousands(row.counts.lines()),
        Column::Comments => thousands(row.counts.comments),
        Column::Blanks => thousands(row.counts.blanks),
    }
}

/// Shortens `text` to `width` cells from the front: the end of a path says
/// more than its beginning.
fn keep_tail(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut used = 1;
    let mut start = text.len();
    for (index, character) in text.char_indices().rev() {
        used += character.width().unwrap_or(0);
        if used > width {
            break;
        }
        start = index;
    }
    format!("…{}", &text[start..])
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::{Terminal, backend::TestBackend};
    use tokei::LanguageType;

    use super::*;
    use crate::{
        app::Action,
        model::{Counts, FileStat},
        scan::ScanEvent,
    };

    fn file(language: LanguageType, path: &str, code: u64) -> ScanEvent {
        ScanEvent::File(FileStat {
            language,
            path: path.to_owned(),
            counts: Counts {
                files: 1,
                code,
                comments: 790,
                blanks: 3105,
            },
        })
    }

    fn app() -> App {
        let mut app = App::new("~/project".to_owned());
        app.ingest([
            file(LanguageType::Rust, "src/main.rs", 28_959),
            file(LanguageType::Swift, "a.swift", 1_916),
            file(LanguageType::CHeader, "a.h", 0),
        ]);
        app.finish(Duration::from_millis(48));
        app
    }

    fn empty() -> App {
        App::new("~/project".to_owned())
    }

    fn screen(app: &App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let layout = layout(app, Rect::new(0, 0, width, height));
        terminal
            .draw(|frame| draw(frame, app, &layout, Depth::TrueColor))
            .unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
            .collect()
    }

    fn columns(app: &App, width: u16) -> Vec<Column> {
        layout(app, Rect::new(0, 0, width, 30)).columns
    }

    fn has(screen: &[String], text: &str) -> bool {
        screen.iter().any(|line| line.contains(text))
    }

    #[test]
    fn wide_screen_shows_everything() {
        let app = app();
        let screen = screen(&app, 110, 30);
        let text = screen.join("\n");
        assert!(screen[0].contains("dot") && screen[0].contains("~/project"));
        assert!(screen[0].contains("3 files · 48ms"), "{text}");
        assert!(has(&screen, "30,875"), "{text}");
        assert!(has(&screen, "▾code"), "{text}");
        assert!(has(&screen, "▀"), "{text}");
        let rust = screen.iter().find(|line| line.contains("● Rust")).unwrap();
        let cells: Vec<_> = rust
            .split("● Rust")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .collect();
        assert_eq!(cells, ["93.8%", "28,959", "1", "32,854", "790", "3,105"]);
        assert!(has(&screen, "q quit"), "{text}");
        assert_eq!(columns(&app, 110).len(), 7);
    }

    #[test]
    fn narrow_screens_drop_the_donut_then_columns() {
        let app = app();
        assert!(layout(&app, Rect::new(0, 0, 96, 30)).donut);
        assert!(!layout(&app, Rect::new(0, 0, 95, 30)).donut);
        assert_eq!(columns(&app, 95).len(), 7);

        let order = [
            Column::Blanks,
            Column::Comments,
            Column::Lines,
            Column::Files,
            Column::Percent,
        ];
        let mut dropped = Vec::new();
        for width in (1..95).rev() {
            let shown = columns(&app, width);
            for column in order {
                if !shown.contains(&column) && !dropped.contains(&column) {
                    dropped.push(column);
                }
            }
            assert!(shown.contains(&Column::Name) && shown.contains(&Column::Code));
        }
        assert_eq!(dropped, order);
    }

    #[test]
    fn sorted_column_is_never_dropped() {
        let mut app = app();
        app.apply(Action::SortBy(Column::Blanks), &[], 1);
        for width in 1..95 {
            assert!(columns(&app, width).contains(&Column::Blanks));
        }
    }

    #[test]
    fn header_hits_match_the_drawn_headers() {
        let app = app();
        let screen = screen(&app, 110, 30);
        let layout = layout(&app, Rect::new(0, 0, 110, 30));
        assert_eq!(layout.header_hits.len(), 7);
        for (area, column) in &layout.header_hits {
            let drawn: String = screen[area.y as usize]
                .chars()
                .skip(area.x as usize)
                .take(area.width as usize)
                .collect();
            assert!(drawn.contains(title(*column, View::Languages)), "{drawn}");
        }
    }

    #[test]
    fn never_panics() {
        let mut files = app();
        files.apply(Action::Open, &[], 1);
        for app in [empty(), app(), files] {
            for width in 0..=40 {
                for height in 0..=12 {
                    screen(&app, width, height);
                }
            }
        }
    }

    #[test]
    fn a_layout_from_before_a_resize_does_not_panic() {
        let app = app();
        let stale = layout(&app, Rect::new(0, 0, 200, 60));
        let mut terminal = Terminal::new(TestBackend::new(20, 5)).unwrap();
        terminal
            .draw(|frame| draw(frame, &app, &stale, Depth::Ansi256))
            .unwrap();
    }

    #[test]
    fn empty_report_says_so_only_when_finished() {
        let mut app = empty();
        assert!(has(&screen(&app, 80, 24), "Scanning"));
        app.finish(Duration::from_millis(1));
        assert!(has(&screen(&app, 80, 24), "No code found"));
        assert!(!has(&screen(&app, 80, 24), "Scanning"));
    }

    #[test]
    fn unreadable_files_are_mentioned() {
        let mut app = app();
        assert!(!has(&screen(&app, 80, 24), "unreadable"));
        app.ingest([ScanEvent::Skipped]);
        assert!(has(&screen(&app, 80, 24), "1 unreadable"));
    }

    #[test]
    fn file_view_lists_files() {
        let mut app = app();
        app.apply(Action::Open, &[], 1);
        let screen = screen(&app, 110, 30);
        assert!(has(&screen, "~/project › Rust"));
        let line = screen.iter().find(|l| l.contains("src/main.rs")).unwrap();
        assert!(line.contains("100.0%"));
        assert!(!columns(&app, 110).contains(&Column::Files));
        assert!(has(&screen, "esc back"));
    }

    #[test]
    fn selection_stays_on_screen_in_long_lists() {
        let mut app = empty();
        app.ingest((0..200).map(|i| file(LanguageType::Rust, &format!("f{i:03}.rs"), 1)));
        app.apply(Action::Open, &[], 1);
        for _ in 0..200 {
            let name = app.rows()[app.selected].name.clone();
            assert!(has(&screen(&app, 80, 24), &name), "{name}");
            app.apply(Action::Down, &[], 1);
        }
        // The last row sits at the bottom, without empty rows after it.
        let page = layout(&app, Rect::new(0, 0, 80, 24)).page;
        assert!(has(
            &screen(&app, 80, 24),
            &format!("f{:03}.rs", 200 - page)
        ));
    }

    #[test]
    fn long_language_names_keep_their_start() {
        let mut app = empty();
        app.ingest([file(LanguageType::AssemblyGAS, "a.S", 1_000_000)]);
        assert!(has(&screen(&app, 26, 12), "● GNU St"));
    }

    #[test]
    fn long_names_keep_their_tail() {
        assert_eq!(keep_tail("src/main.rs", 11), "src/main.rs");
        assert_eq!(keep_tail("src/main.rs", 8), "…main.rs");
        // Wide characters take two cells.
        assert_eq!(keep_tail("目录/文件.rs", 8), "…文件.rs");
        assert_eq!(keep_tail("目录/文件.rs", 7), "…件.rs");
        assert_eq!(keep_tail("abc", 0), "");
    }
}
