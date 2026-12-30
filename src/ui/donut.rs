//! A ring chart drawn with half-block characters.

use std::f64::consts::TAU;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::Widget,
};
use unicode_width::UnicodeWidthStr;

/// Cells taken by the ring. A cell is two square pixels tall.
pub const WIDTH: u16 = 24;
pub const HEIGHT: u16 = 12;

const OUTER: f64 = WIDTH as f64 / 2.0;
const INNER: f64 = OUTER * 0.62;
/// Smallest share a non-empty slice is drawn with, so that it stays visible.
const MIN_SHARE: f64 = 0.015;

pub struct Donut<'a> {
    pub slices: &'a [(u64, Color)],
    pub label: &'a str,
    pub caption: &'a str,
}

/// Direction from the centre as a share of a full turn, clockwise from twelve
/// o'clock. `dy` grows downwards.
pub fn angle_fraction(dx: f64, dy: f64) -> f64 {
    (dx.atan2(-dy) / TAU).rem_euclid(1.0)
}

/// Where each slice ends, as a share of a full turn.
fn boundaries(slices: &[(u64, Color)]) -> Vec<(f64, Color)> {
    let total: u64 = slices.iter().map(|(value, _)| value).sum();
    if total == 0 {
        return Vec::new();
    }
    let shares: Vec<_> = slices
        .iter()
        .filter(|(value, _)| *value > 0)
        .map(|(value, color)| ((*value as f64 / total as f64).max(MIN_SHARE), *color))
        .collect();
    // Raising small slices to the minimum makes the sum exceed 1.
    let sum: f64 = shares.iter().map(|(share, _)| share).sum();
    let mut end = 0.0;
    shares
        .into_iter()
        .map(|(share, color)| {
            end += share / sum;
            (end, color)
        })
        .collect()
}

impl Widget for Donut<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        if area.width < WIDTH || area.height < HEIGHT {
            return;
        }

        let boundaries = boundaries(self.slices);
        let empty = boundaries.is_empty();
        let pixel = |x: u16, y: u16| -> Option<Color> {
            let dx = f64::from(x) + 0.5 - OUTER;
            let dy = f64::from(y) + 0.5 - OUTER;
            if !(INNER..=OUTER).contains(&dx.hypot(dy)) {
                return None;
            }
            let angle = angle_fraction(dx, dy);
            let slice = boundaries.iter().find(|(end, _)| angle < *end);
            // Rounding may leave the last boundary just short of a full turn.
            Some(
                slice
                    .or(boundaries.last())
                    .map_or(Color::Reset, |(_, color)| *color),
            )
        };

        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (symbol, style) = match (pixel(x, 2 * y), pixel(x, 2 * y + 1)) {
                    (None, None) => continue,
                    (Some(top), None) => ("▀", Style::new().fg(top)),
                    (None, Some(bottom)) => ("▄", Style::new().fg(bottom)),
                    (Some(top), Some(bottom)) if top == bottom => ("█", Style::new().fg(top)),
                    (Some(top), Some(bottom)) => ("▀", Style::new().fg(top).bg(bottom)),
                };
                let style = if empty {
                    style.add_modifier(Modifier::DIM)
                } else {
                    style
                };
                buffer[(area.x + x, area.y + y)]
                    .set_symbol(symbol)
                    .set_style(style);
            }
        }

        let mut centred = |text: &str, y: u16, modifier: Modifier| {
            let width = text.width() as u16;
            if width <= (2.0 * INNER) as u16 {
                let x = area.x + (WIDTH - width) / 2;
                buffer.set_string(x, area.y + y, text, Style::new().add_modifier(modifier));
            }
        };
        centred(self.label, HEIGHT / 2 - 1, Modifier::BOLD);
        centred(self.caption, HEIGHT / 2, Modifier::DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, WIDTH, HEIGHT);

    fn render(slices: &[(u64, Color)]) -> Buffer {
        let mut buffer = Buffer::empty(AREA);
        Donut {
            slices,
            label: "32,261",
            caption: "code",
        }
        .render(AREA, &mut buffer);
        buffer
    }

    /// Pixels of a colour, two per cell.
    fn pixels(buffer: &Buffer, color: Color) -> usize {
        buffer
            .content()
            .iter()
            .map(|cell| match cell.symbol() {
                "█" => 2 * usize::from(cell.fg == color),
                "▀" | "▄" => usize::from(cell.fg == color) + usize::from(cell.bg == color),
                _ => 0,
            })
            .sum()
    }

    fn row(buffer: &Buffer, y: u16) -> String {
        (0..WIDTH).map(|x| buffer[(x, y)].symbol()).collect()
    }

    #[test]
    fn angle_starts_at_twelve_and_runs_clockwise() {
        for (dx, dy, fraction) in [
            (0.0, -1.0, 0.0),
            (1.0, 0.0, 0.25),
            (0.0, 1.0, 0.5),
            (-1.0, 0.0, 0.75),
        ] {
            assert!((angle_fraction(dx, dy) - fraction).abs() < 1e-9);
        }
    }

    #[test]
    fn slices_are_proportional() {
        let buffer = render(&[(3, Color::Red), (1, Color::Blue)]);
        let red = pixels(&buffer, Color::Red) as f64;
        let blue = pixels(&buffer, Color::Blue) as f64;
        assert!((red / (red + blue) - 0.75).abs() < 0.03, "{red} {blue}");
        // Clockwise from the top: the last quarter is the upper left.
        assert_eq!(buffer[(1, 4)].fg, Color::Blue);
        assert_eq!(buffer[(WIDTH - 2, 4)].fg, Color::Red);
    }

    #[test]
    fn label_sits_in_the_centre() {
        let buffer = render(&[(1, Color::Red)]);
        assert!(row(&buffer, 5).contains(" 32,261 "));
        assert!(row(&buffer, 6).contains(" code "));
    }

    #[test]
    fn tiny_slices_stay_visible_wherever_they_fall() {
        for before in (0..100_000).step_by(2_500) {
            let buffer = render(&[
                (before, Color::Red),
                (1, Color::Blue),
                (100_000 - before, Color::Green),
            ]);
            assert!(pixels(&buffer, Color::Blue) > 0, "after {before}");
        }
    }

    #[test]
    fn nothing_to_show_is_a_dim_ring() {
        let buffer = render(&[]);
        let ring: Vec<_> = buffer
            .content()
            .iter()
            .filter(|cell| "█▀▄".contains(cell.symbol()))
            .collect();
        assert!(!ring.is_empty());
        assert!(ring.iter().all(|c| c.modifier.contains(Modifier::DIM)));
    }

    #[test]
    fn small_areas_are_left_empty() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 5));
        let donut = Donut {
            slices: &[(1, Color::Red)],
            label: "1",
            caption: "code",
        };
        donut.render(Rect::new(0, 0, 10, 5), &mut buffer);
        assert_eq!(buffer, Buffer::empty(Rect::new(0, 0, 10, 5)));
    }
}
