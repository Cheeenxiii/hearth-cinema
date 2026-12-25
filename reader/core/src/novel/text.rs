//! What the reader chose for the text of novels, and the sheets that it gives.

use hearth_novel::layout::{Settings, Sheet};
use serde::{Deserialize, Serialize};

use super::Layout;

/// How large the text can be, as a share of the usual size.
const SIZES: [f64; 9] = [0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0];
/// The usual size, as a share of the shorter side of the screen.
const USUAL: f64 = 1.0 / 30.0;
/// The space between two pages, as a share of the width of the screen.
const GAP: f64 = 0.07;
/// Above and below the text, as shares of the shorter side of the screen. The number
/// of the page is below.
const TOP: f64 = 0.08;
const BOTTOM: f64 = 0.12;
/// Longer lines are hard to follow, and in shorter ones the spaces are too wide; as
/// many times the size of the text.
const LONGEST_LINE: f64 = 38.0;
const SHORTEST_LINE: f64 = 15.0;

/// One of three, from the least to the most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    Less,
    #[default]
    Usual,
    More,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    Dark,
    Sepia,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Typeface {
    #[default]
    Literata,
    /// That of the interface.
    Manrope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    /// Which of the sizes.
    size: usize,
    pub typeface: Typeface,
    pub margins: Step,
    pub spacing: Step,
    pub theme: Theme,
    /// Whether the number of the page is on it.
    pub is_counted: bool,
}

impl Default for Text {
    fn default() -> Self {
        Self::USUAL
    }
}

/// What the reader can change, from the first to the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Size,
    Margins,
    Spacing,
    Theme,
    Count,
}

impl Setting {
    pub const ALL: [Self; 5] = [
        Self::Size,
        Self::Margins,
        Self::Spacing,
        Self::Theme,
        Self::Count,
    ];
}

/// The one after, or before; around from an end to the other when it `turns`.
fn beside<T: Copy + PartialEq>(all: &[T], one: T, forward: bool, turns: bool) -> T {
    let count = all.len();
    let at = all.iter().position(|it| *it == one).unwrap_or_default();
    let next = if forward { at + 1 } else { at + count - 1 };
    let is_past = if forward { at + 1 == count } else { at == 0 };
    if is_past && !turns {
        return one;
    }
    all.get(next % count).copied().unwrap_or(one)
}

impl Text {
    pub const USUAL: Self = Self {
        size: 3,
        typeface: Typeface::Literata,
        margins: Step::Usual,
        spacing: Step::Usual,
        theme: Theme::Dark,
        is_counted: true,
    };

    /// How large the text is, from 0 to 1.
    pub fn size(&self) -> f64 {
        self.size.min(SIZES.len() - 1) as f64 / (SIZES.len() - 1) as f64
    }

    /// Changes a setting to the one after, or before.
    pub fn change(&mut self, setting: Setting, forward: bool, turns: bool) {
        let steps = [Step::Less, Step::Usual, Step::More];
        match setting {
            Setting::Size => {
                let sizes: Vec<usize> = (0..SIZES.len()).collect();
                self.size = beside(&sizes, self.size, forward, false);
            }
            Setting::Margins => self.margins = beside(&steps, self.margins, forward, turns),
            Setting::Spacing => self.spacing = beside(&steps, self.spacing, forward, turns),
            Setting::Theme => {
                let themes = [Theme::Dark, Theme::Sepia, Theme::Light];
                self.theme = beside(&themes, self.theme, forward, turns);
            }
            Setting::Count => self.is_counted = !self.is_counted,
        }
    }
}

/// How the pages stand on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sheets {
    /// How many are side by side.
    pub columns: usize,
    density: f64,
    typeface: Typeface,
    /// Of each, in the pixels of the view: it is as high as the screen.
    pub width: f64,
    pub height: f64,
    /// Where the first is.
    pub x: f64,
    /// The size of the text, its lines, and what is around it.
    size: f64,
    line: f64,
    sides: f64,
    top: f64,
    bottom: f64,
}

impl Sheets {
    /// Those of a view of this size, with so many pixels of the screen in each of its
    /// own; two of them when they are to be in `pairs` and
    /// there is room.
    pub fn new(text: &Text, (width, height): (f64, f64), density: f64, pairs: bool) -> Self {
        let shorter = width.min(height);
        let size = (shorter * USUAL * SIZES[text.size.min(SIZES.len() - 1)]).max(8.0);
        let margins = |less, usual, more| match text.margins {
            Step::Less => less,
            Step::Usual => usual,
            Step::More => more,
        };
        let half = width * margins(0.42, 0.37, 0.31);
        let has_two = pairs && width > 1.2 * height && half >= SHORTEST_LINE * size;
        let (columns, line) = if has_two {
            (2, half)
        } else {
            (1, width * margins(0.86, 0.78, 0.68))
        };
        let sides = width * GAP / 2.0;
        let page = (line.min(LONGEST_LINE * size) + 2.0 * sides).min(width);
        // Whole pixels, for the letters to be as they were drawn.
        let page = page.round().max(1.0);
        Self {
            columns,
            density,
            typeface: text.typeface,
            width: page,
            height: height.round().max(1.0),
            x: ((width - page * columns as f64) / 2.0).round(),
            size,
            line: match text.spacing {
                Step::Less => 1.3,
                Step::Usual => 1.5,
                Step::More => 1.75,
            },
            sides,
            top: shorter * TOP,
            bottom: shorter * BOTTOM,
        }
    }

    /// In the pixels of the screen.
    pub fn layout(&self) -> Layout {
        let density = self.density;
        let pixels = |length: f64| (length * density) as f32;
        Layout {
            typeface: self.typeface,
            settings: Settings {
                size: pixels(self.size),
                line: self.line as f32,
                is_justified: true,
                cuts_words: true,
                weight: 400.0,
            },
            sheet: Sheet {
                width: (self.width * density).round() as u32,
                height: (self.height * density).round() as u32,
                sides: pixels(self.sides),
                top: pixels(self.top),
                bottom: pixels(self.bottom),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_that_were_kept_before_there_was_another_typeface_are_read() -> serde_json::Result<()>
    {
        let text: Text = serde_json::from_str(r#"{ "size": 5 }"#)?;
        assert_eq!((text.size, text.typeface), (5, Typeface::Literata));
        Ok(())
    }

    #[test]
    fn two_pages_are_side_by_side_where_there_is_room() {
        let text = Text::default();
        let columns = |text: &Text, screen, pairs| Sheets::new(text, screen, 1.0, pairs).columns;
        assert_eq!(columns(&text, (1920.0, 1080.0), true), 2);
        assert_eq!(columns(&text, (1920.0, 1080.0), false), 1);
        assert_eq!(columns(&text, (1080.0, 1920.0), true), 1);
        let large = Text { size: 8, ..text };
        assert_eq!(columns(&large, (1366.0, 768.0), true), 1);
        // What was kept by another version may be anything.
        let odd = Text { size: 99, ..text };
        for screen in [(1920.0, 1080.0), (320.0, 240.0), (1.0, 1.0)] {
            let sheets = Sheets::new(&odd, screen, 1.0, true);
            assert!(sheets.x >= 0.0 && sheets.width >= 1.0);
        }
    }

    #[test]
    fn a_setting_goes_from_an_end_to_the_other_only_when_it_turns() {
        let mut text = Text::default();
        text.change(Setting::Theme, false, false);
        assert_eq!(text.theme, Theme::Dark);
        text.change(Setting::Theme, false, true);
        assert_eq!(text.theme, Theme::Light);
        text.change(Setting::Size, true, true);
        assert_eq!(text.size, 4);
    }
}
