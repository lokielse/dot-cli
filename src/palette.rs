//! The colour that stands for a language.

use ratatui::style::Color;
use tokei::LanguageType;

use crate::palette_data::COLORS;

/// How many colours the terminal can show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Depth {
    TrueColor,
    Ansi256,
}

/// Lightness range in which a colour reads on dark and light backgrounds.
const LIGHTNESS: std::ops::RangeInclusive<f64> = 0.35..=0.70;

/// Used for languages GitHub has no colour for.
const FALLBACK: [u32; 8] = [
    0x5b8def, 0x3fb27f, 0xd98e3f, 0xb07cd8, 0xd9657b, 0x3fa9b5, 0x9aa04a, 0x8a8fa3,
];

/// Reads the terminal's announced colour support.
pub fn detect_depth() -> Depth {
    match std::env::var("COLORTERM").as_deref() {
        Ok("truecolor" | "24bit") => Depth::TrueColor,
        _ => Depth::Ansi256,
    }
}

pub fn color(language: LanguageType, depth: Depth) -> Color {
    let name = language.name();
    let rgb = match COLORS.binary_search_by(|(known, _)| (*known).cmp(name)) {
        Ok(index) => COLORS[index].1,
        Err(_) => {
            let sum: usize = name.bytes().map(usize::from).sum();
            FALLBACK[sum % FALLBACK.len()]
        }
    };
    let (r, g, b) = legible(rgb);
    match depth {
        Depth::TrueColor => Color::Rgb(r, g, b),
        Depth::Ansi256 => Color::Indexed(nearest_ansi((r, g, b))),
    }
}

/// Mixes in white or black until the lightness is within `LIGHTNESS`.
fn legible(rgb: u32) -> (u8, u8, u8) {
    let [_, r, g, b] = rgb.to_be_bytes().map(|byte| f64::from(byte) / 255.0);
    let lightness = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
    let target = lightness.clamp(*LIGHTNESS.start(), *LIGHTNESS.end());
    let adjust = |channel: f64| {
        let adjusted = if target > lightness {
            channel + (1.0 - channel) * (target - lightness) / (1.0 - lightness)
        } else if target < lightness {
            channel * target / lightness
        } else {
            channel
        };
        (adjusted * 255.0).round() as u8
    };
    (adjust(r), adjust(g), adjust(b))
}

/// The closest of the 216 cube colours and 24 greys of a 256-colour terminal.
fn nearest_ansi((r, g, b): (u8, u8, u8)) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let distance = |(x, y, z): (u8, u8, u8)| {
        let square = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
        square(r, x) + square(g, y) + square(b, z)
    };
    let cube = (0..216u8).map(|i| {
        let level = |n: u8| LEVELS[usize::from(n % 6)];
        (16 + i, (level(i / 36), level(i / 6), level(i)))
    });
    let greys = (0..24u8).map(|i| (232 + i, (8 + 10 * i, 8 + 10 * i, 8 + 10 * i)));
    cube.chain(greys)
        .min_by_key(|(_, rgb)| distance(*rgb))
        .map_or(7, |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted_for_binary_search() {
        assert!(COLORS.is_sorted_by(|a, b| a.0 < b.0));
    }

    #[test]
    fn known_languages_use_the_github_colour() {
        assert_eq!(
            color(LanguageType::Rust, Depth::TrueColor),
            Color::Rgb(0xde, 0xa5, 0x84)
        );
        // #292929 is too dark for a dark terminal; it stays a neutral grey.
        let Color::Rgb(r, g, b) = color(LanguageType::Json, Depth::TrueColor) else {
            panic!("expected RGB");
        };
        assert!(r == g && g == b && r > 0x50, "{r:x}{g:x}{b:x}");
    }

    #[test]
    fn unknown_languages_have_a_stable_colour() {
        assert!(!COLORS.iter().any(|(name, _)| *name == "Hex0"));
        let first = color(LanguageType::Hex0, Depth::TrueColor);
        assert!(matches!(first, Color::Rgb(..)));
        assert_eq!(first, color(LanguageType::Hex0, Depth::TrueColor));
    }

    #[test]
    fn colours_stay_legible() {
        for (name, rgb) in COLORS {
            let (r, g, b) = legible(*rgb);
            let max = r.max(g).max(b) as f64 / 255.0;
            let min = r.min(g).min(b) as f64 / 255.0;
            let lightness = (max + min) / 2.0;
            // Rounding to 8 bits may move a value by half a step.
            assert!((0.347..=0.703).contains(&lightness), "{name}: {lightness}");
        }
    }

    #[test]
    fn ansi_uses_the_nearest_palette_entry() {
        assert_eq!(nearest_ansi((0xff, 0, 0)), 196);
        assert_eq!(nearest_ansi((0x80, 0x80, 0x80)), 244);
        assert!(matches!(
            color(LanguageType::Rust, Depth::Ansi256),
            Color::Indexed(_)
        ));
    }
}
