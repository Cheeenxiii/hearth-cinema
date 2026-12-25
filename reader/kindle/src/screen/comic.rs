//! The pages of a comic, and what a touch in its middle shows over them.

use hearth_ink::canvas::{BLACK, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::gallery::Subject;
use hearth_reader_core::reading::{Control, Display, Reading};
use hearth_reader_core::spread::USUAL;

use super::Scene;
use super::parts::{
    end, height_of_pills, label, reading_head, row_of_pills, sheet, title_of, turns,
};
use crate::action::{Action, Side};
use crate::paint::{FADED, Painter, SIDE, Size};
use crate::pictures::{Fit, Seen, Wanted};

/// How much of the screen is new after a leap.
const LEAP: f64 = 0.86;

/// Where the reader is in pages that are one under the other.
#[derive(Debug, Clone, Default)]
pub struct Strip {
    /// The page at the top of the screen, and how much of it is over the screen.
    page: usize,
    above: i32,
}

fn height_of(reading: &Reading, page: usize) -> i32 {
    let size = reading
        .sizes()
        .get(page)
        .copied()
        .flatten()
        .unwrap_or(USUAL);
    let ratio = f64::from(size.height) / f64::from(size.width.max(1));
    (reading.strip_width() * ratio).round().max(1.0) as i32
}

impl Strip {
    pub fn go_to(&mut self, page: usize) {
        (self.page, self.above) = (page, 0);
    }

    /// The pages on a screen of this height, each with the place of its top.
    fn seen(&self, reading: &Reading, screen: i32) -> Vec<(usize, i32)> {
        let mut seen = Vec::new();
        let mut top = -self.above;
        for page in self.page..reading.page_count() {
            if top >= screen {
                break;
            }
            seen.push((page, top));
            top += height_of(reading, page);
        }
        seen
    }

    /// The top of the screen is on a page, and nothing is under the last one.
    fn settle(&mut self, reading: &Reading, screen: i32) {
        let last = reading.page_count().saturating_sub(1);
        let mut left = -self.above;
        for page in self.page..=last {
            left += height_of(reading, page);
            if left >= screen {
                break;
            }
        }
        self.above -= (screen - left).max(0);
        while self.above < 0 && self.page > 0 {
            self.page -= 1;
            self.above += height_of(reading, self.page);
        }
        self.above = self.above.max(0);
        while self.page < last && self.above >= height_of(reading, self.page) {
            self.above -= height_of(reading, self.page);
            self.page += 1;
        }
    }

    /// Goes down, or up, by most of a screen, and ends the book after its last page.
    pub fn leap(&mut self, reading: &mut Reading, down: bool, screen: i32) {
        let before = (self.page, self.above);
        let way = (f64::from(screen) * LEAP) as i32;
        self.above += if down { way } else { -way };
        self.settle(reading, screen);
        if before == (self.page, self.above) {
            if down {
                reading.end();
            }
            return;
        }
        let seen = self.seen(reading, screen);
        let is_over = |(_, top): &&(usize, i32)| *top <= screen / 2;
        let is_last = seen.last().is_some_and(|&(page, top)| {
            page + 1 == reading.page_count() && top + height_of(reading, page) <= screen
        });
        let middle = if is_last {
            seen.last()
        } else {
            seen.iter().rfind(is_over)
        };
        if let Some((page, _)) = middle {
            reading.see(*page);
        }
    }
}

/// False while a page is awaited.
pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) -> bool {
    let Some(reading) = scene.state.reading() else {
        return true;
    };
    if reading.has_ended() {
        end(paint, scene, &reading.book.name);
        scene.settle(paint, true);
        return true;
    }
    let is_whole = if reading.display() == Display::Strip {
        strip(paint, scene, reading)
    } else {
        spread(paint, scene, reading)
    };
    scene.settle(paint, is_whole);
    match reading.control() {
        None => turns(paint),
        Some(_) => controls(paint, scene, reading),
    }
    is_whole
}

fn spread(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, reading: &Reading) -> bool {
    let mut is_whole = true;
    let mut get = |spread| {
        let placed = reading.placed(spread).into_iter();
        let seen = placed.map(|placed| {
            let [x, y, width, height] =
                [placed.at.x, placed.at.y, placed.at.width, placed.at.height]
                    .map(|side| side.round() as i32);
            let rect = Rect::new(x, y, width.max(1), height.max(1));
            let seen = scene.pictures.get(Wanted {
                subject: Subject::Page(reading.book.key.clone(), placed.page),
                fit: Fit::Exact(rect.width as u32, rect.height as u32),
            });
            (rect, seen)
        });
        seen.collect::<Vec<_>>()
    };
    let seen = get(reading.spread());
    // The next one is ready when the reader is.
    get(reading.spread() + 1);
    for (rect, seen) in seen {
        is_whole &= page(paint, scene, rect, &seen);
    }
    is_whole
}

fn strip(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, reading: &Reading) -> bool {
    let screen = paint.canvas.bounds();
    scene.strip.settle(reading, screen.height);
    let width = reading.strip_width() as i32;
    let left = (screen.width - width) / 2;
    let mut is_whole = true;
    for (index, top) in scene.strip.seen(reading, screen.height) {
        let whole = Rect::new(left, top, width, height_of(reading, index));
        let rect = whole.within(screen);
        if rect.is_empty() {
            continue;
        }
        let fit = match reading.sizes().get(index).copied().flatten() {
            Some(own) => Fit::Rows {
                width: width as u32,
                rows: rows(own.width, width, (rect.y - top, rect.height)),
                size: (rect.width as u32, rect.height as u32),
            },
            // Its size comes with it.
            None => Fit::Within(width as u32, whole.height as u32),
        };
        let seen = scene.pictures.get(Wanted {
            subject: Subject::Page(reading.book.key.clone(), index),
            fit,
        });
        is_whole &= page(paint, scene, rect, &seen);
    }
    is_whole
}

/// The first row of a page and how many there are, from those of the screen: a page
/// that is narrower than the screen has fewer.
fn rows(own_width: u32, width: i32, (top, height): (i32, i32)) -> (u32, u32) {
    let ratio = (f64::from(own_width) / f64::from(width)).min(1.0);
    let first = (f64::from(top) * ratio).floor();
    let end = (f64::from(top + height) * ratio).ceil();
    (first as u32, (end - first) as u32)
}

fn page(paint: &mut Painter<'_, Action>, scene: &Scene<'_>, rect: Rect, seen: &Seen) -> bool {
    match seen {
        Seen::Awaited => return false,
        Seen::There(picture) => {
            let place = Rect::new(rect.x, rect.y, picture.width as i32, picture.height as i32);
            paint.canvas.picture(place, &picture.pixels);
        }
        Seen::Missing => {
            let line = paint.look(Size::Body, FADED).line;
            let row = Rect::new(rect.x, rect.y + (rect.height - line) / 2, rect.width, line);
            paint.line(
                scene.words.page_missing,
                Size::Body,
                FADED,
                row,
                Align::Middle,
            );
        }
    }
    true
}

fn controls(paint: &mut Painter<'_, Action>, scene: &Scene<'_>, reading: &Reading) {
    let words = scene.words;
    let screen = paint.canvas.bounds();
    // A touch on the page takes away what is over it.
    paint.answer(screen, Action::Controls);
    reading_head(paint, scene);
    let buttons: Vec<_> = reading
        .buttons()
        .into_iter()
        .enumerate()
        .map(|(column, control)| {
            let text = match control {
                Control::Previous => words.previous,
                Control::Next => words.next,
                Control::Shift => words.shift,
                Control::RightToLeft if reading.is_right_to_left() => words.right_to_left,
                Control::RightToLeft => words.left_to_right,
                Control::Display | Control::Position => match reading.display() {
                    Display::One => words.one_page,
                    Display::Two => words.two_pages,
                    Display::Strip => words.strip,
                },
            };
            (label(text, false), Action::Choose(0, column))
        })
        .collect();
    let (side, padding) = (paint.px(SIDE), paint.px(36));
    let line = paint.look(Size::Body, BLACK).line;
    let height =
        padding + 2 * line + paint.px(10 + 34 + 46 + 48) + height_of_pills(paint, &buttons);
    let rect = Rect::new(0, screen.height - height, screen.width, height);
    sheet(paint, rect);
    let width = screen.width - 2 * side;
    let mut top = rect.y + padding;
    let title = title_of(&reading.book, words);
    let place = Rect::new(side, top, width, line);
    paint.line(&title, Size::Body, BLACK, place, Align::Middle);
    top += line;
    let place = Rect::new(side, top, width, line);
    let text = words.place(reading.page() + 1, reading.page_count());
    paint.line(&text, Size::Body, FADED, place, Align::Middle);
    top += line + paint.px(34);
    let last = reading.spread_count().saturating_sub(1).max(1);
    let share = reading.spread() as f64 / last as f64;
    let from = if reading.goes_left() {
        Side::Right
    } else {
        Side::Left
    };
    paint.slider((side, top), width, (share, from), Action::Seek);
    top += paint.px(10 + 46);
    row_of_pills(paint, top, &buttons);
}

#[cfg(test)]
mod tests {
    use hearth_reader_core::naming::Name;
    use hearth_reader_core::reading::Habit;
    use hearth_reader_core::shelf::{Book, Flow, Key, Pages, Progress, Size};

    use super::*;

    const SCREEN: (f64, f64) = (1236.0, 1648.0);

    /// Pages that are each two screens high, or a half.
    fn webtoon(heights: &[u32]) -> Reading {
        let key = Key {
            shelf: 0,
            id: "book".to_owned(),
        };
        let book = Book {
            series: key.clone(),
            key,
            series_title: String::new(),
            name: Name::default(),
            is_novel: false,
            pages: heights.len(),
            progress: Progress::default(),
            mark: None,
            left_here: None,
        };
        let size = |height: &u32| {
            Some(Size {
                width: 1236,
                height: *height,
            })
        };
        let pages = Pages {
            sizes: heights.iter().map(size).collect(),
            flow: Some(Flow::Down),
            version: None,
        };
        Reading::new(book, pages, None, Habit::default(), false, SCREEN)
    }

    #[test]
    fn leaps_show_all_of_a_strip_and_end_with_its_last_row() {
        let mut reading = webtoon(&[3296, 824, 3296]);
        let mut strip = Strip::default();
        let mut reached = 1648;
        let mut leaps = 0;
        while !reading.has_ended() {
            strip.leap(&mut reading, true, 1648);
            let above: i32 = [3296, 824].iter().take(strip.page).sum();
            let bottom = above + strip.above + 1648;
            assert!(bottom - reached < 1648, "nothing is passed over");
            reached = bottom;
            leaps += 1;
            assert!(leaps < 10);
        }
        assert_eq!(reached, 3296 + 824 + 3296);
        assert_eq!(reading.page(), 2);
        assert!(reading.book.progress.finished);
    }

    #[test]
    fn a_narrow_page_has_fewer_rows_than_the_screen() {
        assert_eq!(rows(618, 1236, (1000, 501)), (500, 251));
        assert_eq!(rows(2472, 1236, (1000, 501)), (1000, 501));
    }

    #[test]
    fn a_strip_goes_back_to_its_start() {
        let mut reading = webtoon(&[3296, 824, 3296]);
        let mut strip = Strip::default();
        strip.go_to(2);
        for _ in 0..8 {
            strip.leap(&mut reading, false, 1648);
        }
        assert_eq!((strip.page, strip.above), (0, 0));
        assert_eq!(reading.page(), 0);
    }

    #[test]
    fn a_strip_that_is_shorter_than_the_screen_starts_at_its_top() {
        let mut reading = webtoon(&[1300, 100]);
        let mut strip = Strip::default();
        strip.settle(&reading, 1648);
        assert_eq!((strip.page, strip.above), (0, 0));
        strip.leap(&mut reading, true, 1648);
        assert!(reading.has_ended());
    }
}
