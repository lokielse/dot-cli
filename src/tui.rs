//! Runs the interactive view in the terminal.

use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::TryRecvError,
    thread,
    time::{Duration, Instant},
};

use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{
            self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
            KeyModifiers, MouseButton, MouseEventKind,
        },
        execute,
    },
    layout::Position,
};

use crate::{
    app::{Action, App},
    palette,
    scan::{self, Scan},
    ui::{self, Layout},
};

/// How long to wait for input between redraws while scanning.
const FRAME: Duration = Duration::from_millis(33);
/// How long one redraw may spend on scan results, so that keys stay responsive.
const INGEST: Duration = Duration::from_millis(8);

pub fn run(root: PathBuf, all: bool) -> io::Result<()> {
    let home = std::env::home_dir();
    let app = App::new(display_root(&root, home.as_deref()));
    let scan = scan::start(root, all, None);

    // A failure halfway through may leave the terminal in raw mode.
    let mut terminal = ratatui::try_init().inspect_err(|_| ratatui::restore())?;
    keep_background_panics_off_the_screen();
    let result = execute!(io::stdout(), EnableMouseCapture)
        .and_then(|()| event_loop(&mut terminal, app, &scan));
    // Do not wait for the walker threads: they end with the process.
    scan.cancel();
    let mouse = execute!(io::stdout(), DisableMouseCapture);
    let restored = ratatui::try_restore();
    result.and(mouse).and(restored)
}

fn event_loop(terminal: &mut DefaultTerminal, mut app: App, scan: &Scan) -> io::Result<()> {
    let depth = palette::detect_depth();
    while !app.should_quit {
        if app.finished.is_none() {
            receive(&mut app, scan);
            app.tick += 1;
        }

        let mut shown = None;
        terminal.draw(|frame| {
            let layout = ui::layout(&app, frame.area());
            ui::draw(frame, &app, &layout, depth);
            shown = Some(layout);
        })?;
        let Some(layout) = shown else { continue };

        // While scanning, redraw at a steady pace. Afterwards, sleep until
        // something changes.
        let deadline = Instant::now() + FRAME;
        loop {
            if app.finished.is_none() {
                let left = deadline.saturating_duration_since(Instant::now());
                if !event::poll(left)? {
                    break;
                }
            }
            let event = event::read()?;
            if let Some(action) = action_for(&event, &layout) {
                app.apply(action, &layout.columns, layout.page);
                break;
            }
            if matches!(event, Event::Resize(..)) {
                break;
            }
        }
    }
    Ok(())
}

/// Takes over the results that are ready.
fn receive(app: &mut App, scan: &Scan) {
    let deadline = Instant::now() + INGEST;
    let mut batch = Vec::new();
    let mut done = false;
    while Instant::now() < deadline {
        match scan.events.try_recv() {
            Ok(event) => batch.push(event),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                done = true;
                break;
            }
        }
    }
    app.ingest(batch);
    if done {
        app.finish(scan.elapsed().unwrap_or_default());
    }
}

/// Restores the terminal when this thread panics, and only then: the scan
/// survives a panic on one of its files, and so must the screen.
fn keep_background_panics_off_the_screen() {
    let interface = thread::current().id();
    let restore_and_report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if thread::current().id() == interface {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            restore_and_report(info);
        }
    }));
}

pub fn action_for(event: &Event, layout: &Layout) -> Option<Action> {
    match event {
        Event::Key(key) if key.kind != KeyEventKind::Release => {
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                return (key.code == KeyCode::Char('c')).then_some(Action::Quit);
            }
            Some(match key.code {
                KeyCode::Up | KeyCode::Char('k') => Action::Up,
                KeyCode::Down | KeyCode::Char('j') => Action::Down,
                KeyCode::Left => Action::SortLeft,
                KeyCode::Right => Action::SortRight,
                KeyCode::PageUp => Action::PageUp,
                KeyCode::PageDown => Action::PageDown,
                KeyCode::Home | KeyCode::Char('g') => Action::Top,
                KeyCode::End | KeyCode::Char('G') => Action::Bottom,
                KeyCode::Char('r') => Action::Reverse,
                KeyCode::Enter => Action::Open,
                KeyCode::Esc | KeyCode::Backspace => Action::Back,
                KeyCode::Char('q') => Action::Quit,
                _ => return None,
            })
        }
        Event::Mouse(mouse) => match mouse.kind {
            MouseEventKind::ScrollUp => Some(Action::Up),
            MouseEventKind::ScrollDown => Some(Action::Down),
            MouseEventKind::Down(MouseButton::Left) => {
                let position = Position::new(mouse.column, mouse.row);
                layout
                    .header_hits
                    .iter()
                    .find(|(area, _)| area.contains(position))
                    .map(|(_, column)| Action::SortBy(*column))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The path as people write it, with `~` for the home directory.
fn display_root(root: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| root.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => "~".to_owned(),
        Some(inside) => Path::new("~").join(inside).display().to_string(),
        None => root.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{
        crossterm::event::{KeyEvent, MouseEvent},
        layout::Rect,
    };

    use super::*;
    use crate::app::Column;

    fn layout() -> Layout {
        ui::layout(&App::new(String::new()), Rect::new(0, 0, 110, 30))
    }

    fn key(code: KeyCode, modifiers: KeyModifiers) -> Option<Action> {
        action_for(&Event::Key(KeyEvent::new(code, modifiers)), &layout())
    }

    fn mouse(kind: MouseEventKind, x: u16, y: u16) -> Option<Action> {
        let event = MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        };
        action_for(&Event::Mouse(event), &layout())
    }

    #[test]
    fn keys_map_to_actions() {
        use KeyCode::*;
        for (code, action) in [
            (Up, Action::Up),
            (Char('k'), Action::Up),
            (Down, Action::Down),
            (Char('j'), Action::Down),
            (Left, Action::SortLeft),
            (Right, Action::SortRight),
            (PageUp, Action::PageUp),
            (PageDown, Action::PageDown),
            (Home, Action::Top),
            (Char('g'), Action::Top),
            (End, Action::Bottom),
            (Char('G'), Action::Bottom),
            (Char('r'), Action::Reverse),
            (Enter, Action::Open),
            (Esc, Action::Back),
            (Backspace, Action::Back),
            (Char('q'), Action::Quit),
        ] {
            assert_eq!(key(code, KeyModifiers::NONE), Some(action), "{code:?}");
        }
        assert_eq!(key(Char('c'), KeyModifiers::CONTROL), Some(Action::Quit));
        assert_eq!(key(Char('c'), KeyModifiers::NONE), None);
        assert_eq!(key(Char('r'), KeyModifiers::CONTROL), None);
    }

    #[test]
    fn key_release_is_ignored() {
        let event = KeyEvent::new_with_kind(
            KeyCode::Char('q'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        assert_eq!(action_for(&Event::Key(event), &layout()), None);
    }

    #[test]
    fn wheel_moves_and_header_clicks_sort() {
        assert_eq!(mouse(MouseEventKind::ScrollUp, 5, 5), Some(Action::Up));
        assert_eq!(mouse(MouseEventKind::ScrollDown, 5, 5), Some(Action::Down));

        let layout = layout();
        let (area, column) = layout.header_hits[4];
        assert_eq!(column, Column::Lines);
        let click = MouseEventKind::Down(MouseButton::Left);
        assert_eq!(
            mouse(click, area.x, area.y),
            Some(Action::SortBy(Column::Lines))
        );
        assert_eq!(mouse(click, area.x, area.y + 1), None);
        assert_eq!(mouse(MouseEventKind::Moved, area.x, area.y), None);
    }

    #[test]
    fn home_is_abbreviated() {
        let home = Some(Path::new("/home/me"));
        assert_eq!(display_root(Path::new("/home/me/code/x"), home), "~/code/x");
        assert_eq!(display_root(Path::new("/home/me"), home), "~");
        assert_eq!(display_root(Path::new("/home/meg/x"), home), "/home/meg/x");
        assert_eq!(display_root(Path::new("/srv/x"), None), "/srv/x");
    }
}
