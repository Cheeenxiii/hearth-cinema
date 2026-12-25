//! A page of a novel, and what a touch in its middle shows over it.

use hearth_ink::canvas::{BLACK, Rect, WHITE};
use hearth_ink::text::Align;
use hearth_reader_core::gallery::Subject;
use hearth_reader_core::novel::reading::{Control, Novel, Over};
use hearth_reader_core::novel::text::{Step, Text, Theme, Typeface};

use super::Scene;
use super::parts::{
    self, end, foot, height_of_pills, label, read, reading_head, row_of_pills, sheet, title_of,
    turns,
};
use crate::action::{Action, Side, TextAction};
use crate::paint::{BUTTON, FADED, Painter, Pill, SIDE, Size};
use crate::pictures::{Fit, Seen, Wanted};
use crate::words::Words;

/// The height of a line of the contents.
const ENTRY: i32 = 116;
/// That of a line of the settings of the text.
const SETTING: i32 = 112;
/// Under the buttons at the top.
const HEAD: i32 = 158;

/// How many lines of the contents are seen at once.
fn entries_seen(paint: &Painter<'_, Action>) -> usize {
    let room = foot(paint) - paint.px(HEAD);
    (room / paint.px(ENTRY)).max(1) as usize
}

/// The number of the page, or how much of the book is read until it is counted.
fn place(novel: &Novel, words: &Words) -> String {
    match novel.numbers() {
        Some((page, _, count)) => words.place(page, count),
        None => {
            let share = read(&novel.book).unwrap_or_default();
            words.percent((share * 100.0) as u8)
        }
    }
}

/// False while the page is awaited.
pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) -> bool {
    let words = scene.words;
    let Some(novel) = scene.state.novel() else {
        return true;
    };
    let over = novel.over();
    match over {
        Some(Over::End) => {
            end(paint, scene, &novel.book.name);
            scene.settle(paint, true);
            return true;
        }
        Some(Over::Contents(chapter)) => {
            contents(paint, scene, novel, chapter);
            scene.settle(paint, true);
            return true;
        }
        _ => {}
    }
    let is_whole = pages(paint, scene, novel);
    let is_dark = novel.text().theme == Theme::Dark;
    if over.is_none() && novel.text().is_counted {
        let screen = paint.canvas.bounds();
        let line = paint.look(Size::Caption, FADED).line;
        let top = screen.bottom() - paint.px(34) - line;
        let row = Rect::new(0, top, screen.width, line);
        paint.line(
            &place(novel, words),
            Size::Caption,
            FADED,
            row,
            Align::Middle,
        );
    }
    if is_dark {
        paint.canvas.invert(paint.canvas.bounds());
    }
    scene.settle(paint, is_whole);
    if over.is_none() {
        turns(paint);
        return is_whole;
    }
    // A touch on the page takes away what is over it.
    paint.answer(paint.canvas.bounds(), Action::Controls);
    if let Some(Over::Text(_)) = over {
        text(paint, novel.text(), words);
    } else {
        controls(paint, scene, novel);
    }
    is_whole
}

fn pages(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, novel: &Novel) -> bool {
    let mut get = |turned| {
        let seen = novel.seen(turned).into_iter();
        let seen = seen.map(|page| {
            let picture = scene.pictures.get(Wanted {
                subject: Subject::Text(novel.book.key.clone(), page.sight),
                fit: Fit::Own,
            });
            (page.x.round() as i32, picture)
        });
        seen.collect::<Vec<_>>()
    };
    let seen = get(novel.turned());
    // The next one is ready when the reader is.
    get(novel.turned() + 1);
    let mut is_whole = !seen.is_empty();
    for (left, picture) in seen {
        match picture {
            Seen::Awaited => is_whole = false,
            Seen::Missing => {}
            Seen::There(picture) => {
                let place = Rect::new(left, 0, picture.width as i32, picture.height as i32);
                paint.canvas.picture(place, &picture.pixels);
            }
        }
    }
    is_whole
}

fn controls(paint: &mut Painter<'_, Action>, scene: &Scene<'_>, novel: &Novel) {
    let words = scene.words;
    let screen = paint.canvas.bounds();
    let side = paint.px(SIDE);
    reading_head(paint, scene);
    let buttons: Vec<_> = novel
        .buttons()
        .into_iter()
        .enumerate()
        .filter_map(|(column, control)| {
            let (text, action) = match control {
                Control::Previous => (words.previous, Action::Choose(0, column)),
                Control::Next => (words.next, Action::Choose(0, column)),
                Control::Contents => (words.contents, Action::Contents),
                Control::Text => (words.text, Action::Text),
                Control::Position => return None,
            };
            Some((label(text, false), action))
        })
        .collect();
    let line = paint.look(Size::Body, BLACK).line;
    let height = 3 * line + paint.px(36 + 40 + 44 + 30 + 48) + height_of_pills(paint, &buttons);
    let rect = Rect::new(0, screen.height - height, screen.width, height);
    sheet(paint, rect);
    let mut row = Rect::new(side, rect.y + paint.px(36), screen.width - 2 * side, line);
    let chapter = novel
        .chapter()
        .and_then(|index| novel.contents().get(index));
    let title = chapter.map_or_else(|| title_of(&novel.book, words), |it| it.title.clone());
    paint.line(&title, Size::Body, BLACK, row, Align::Middle);
    row.y += line;
    if let Some(left) = novel.pages_left() {
        let text = words.left_in_chapter(left);
        paint.line(&text, Size::Body, FADED, row, Align::Middle);
    }
    row.y += line + paint.px(40);
    match novel.spreads() {
        Some((spread, count)) => {
            let share = spread as f64 / count.saturating_sub(1).max(1) as f64;
            paint.slider((side, row.y), row.width, (share, Side::Left), Action::Seek);
        }
        None => {
            let share = read(&novel.book).unwrap_or_default();
            paint.bar((side, row.y), row.width, share);
        }
    }
    row.y += paint.px(44);
    paint.line(&place(novel, words), Size::Body, BLACK, row, Align::Middle);
    row_of_pills(paint, row.bottom() + paint.px(30), &buttons);
}

/// The way back, and what leads from one of these to the other.
fn head(paint: &mut Painter<'_, Action>, is_text: bool, words: &Words) {
    let screen = paint.canvas.bounds();
    let (side, top) = (paint.px(SIDE), paint.px(32));
    sheet(paint, Rect::new(0, 0, screen.width, paint.px(HEAD)));
    let back = Pill {
        icon: Some("caret-left"),
        label: Some(words.back),
        is_on: false,
    };
    paint.pill((side, top), back, Action::Back);
    let mut right = screen.width - side;
    for (text, is_on, action) in [
        (words.text, is_text, Action::Text),
        (words.contents, !is_text, Action::Contents),
    ] {
        let pill = label(text, is_on);
        right -= paint.pill_width(pill);
        paint.pill((right, top), pill, action);
        right -= paint.px(16);
    }
}

/// The list of the chapters, at the one that is read.
fn contents(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, novel: &Novel, chapter: usize) {
    let words = scene.words;
    let screen = paint.canvas.bounds();
    paint.answer(screen, Action::Nothing);
    head(paint, false, words);
    let seen = entries_seen(paint);
    scene.list.open_at(chapter / seen);
    scene.list.cut(novel.contents().len(), seen);
    let first = scene.list.at * seen;
    let side = paint.px(SIDE);
    let height = paint.px(ENTRY);
    let mut top = paint.px(HEAD);
    let entries = novel.contents().iter().enumerate();
    for (index, entry) in entries.skip(first).take(seen) {
        let row = Rect::new(0, top, screen.width, height);
        let is_here = index == chapter;
        let (shade, faded) = if is_here {
            paint.canvas.fill(row, BLACK);
            (WHITE, WHITE)
        } else {
            paint.rule(Rect::new(0, row.bottom(), row.width, 0));
            (BLACK, FADED)
        };
        let number = novel.page_of_entry(index).map(|page| words.number(page));
        let number = number.unwrap_or_default();
        let width = paint.width(&number, Size::Body);
        let right = screen.width - side - width;
        let place = Rect::new(right, top, width, height);
        paint.middle_line(&number, Size::Body, faded, place);
        let depth = i32::try_from(entry.depth.min(4)).unwrap_or(0);
        let left = side + paint.px(48) * depth;
        let place = Rect::new(left, top, right - left - paint.px(30), height);
        paint.middle_line(&entry.title, Size::Body, shade, place);
        paint.answer(row, Action::Choose(0, index));
        top = row.bottom();
    }
    parts::pages(paint, *scene.list, words);
}

/// A choice of the settings, and whether it is the one that was made.
type Choice<'a> = (&'a str, bool, TextAction);

fn text(paint: &mut Painter<'_, Action>, text: &Text, words: &Words) {
    head(paint, true, words);
    let screen = paint.canvas.bounds();
    let typefaces = [
        ("Literata", Typeface::Literata),
        ("Manrope", Typeface::Manrope),
    ]
    .map(|(label, it)| (label, text.typeface == it, TextAction::Typeface(it)));
    let margins = [
        (words.narrow, Step::Less),
        (words.medium, Step::Usual),
        (words.wide, Step::More),
    ]
    .map(|(label, it)| (label, text.margins == it, TextAction::Margins(it)));
    let spacings = [
        (words.tight, Step::Less),
        (words.normal, Step::Usual),
        (words.loose, Step::More),
    ]
    .map(|(label, it)| (label, text.spacing == it, TextAction::Spacing(it)));
    let is_dark = text.theme == Theme::Dark;
    let themes = [
        (words.light, !is_dark, TextAction::Theme(Theme::Light)),
        (words.dark, is_dark, TextAction::Theme(Theme::Dark)),
    ];
    let numbers = [(words.shown, true), (words.hidden, false)]
        .map(|(label, it)| (label, text.is_counted == it, TextAction::Count(it)));
    let settings: [(&str, &[Choice<'_>]); 5] = [
        (words.typeface, &typefaces),
        (words.margins, &margins),
        (words.spacing, &spacings),
        (words.theme, &themes),
        (words.page_number, &numbers),
    ];
    let height = paint.px(SETTING) * 6 + paint.px(60);
    let rect = Rect::new(0, screen.height - height, screen.width, height);
    sheet(paint, rect);
    let mut row = Rect::new(
        paint.px(SIDE),
        rect.y + paint.px(26),
        screen.width - 2 * paint.px(SIDE),
        paint.px(SETTING),
    );
    letters(paint, row, text, words);
    for (name, choices) in settings {
        row.y += row.height;
        paint.middle_line(name, Size::Body, BLACK, row);
        let mut right = row.right();
        for &(text, is_on, action) in choices.iter().rev() {
            let pill = label(text, is_on);
            right -= paint.pill_width(pill);
            let top = row.y + (row.height - paint.px(BUTTON)) / 2;
            paint.pill((right, top), pill, Action::Set(action));
            right -= paint.px(14);
        }
    }
}

/// The size of the letters.
fn letters(paint: &mut Painter<'_, Action>, row: Rect, text: &Text, words: &Words) {
    paint.middle_line(words.size, Size::Body, BLACK, row);
    let (side, gap) = (paint.px(BUTTON), paint.px(24));
    let bar = paint.px(360);
    let top = row.y + (row.height - side) / 2;
    let smaller = Rect::new(row.right() - bar - 2 * (side + gap), top, side, side);
    let larger = Rect::new(row.right() - side, top, side, side);
    for (rect, size, action) in [
        (smaller, Size::Caption, TextAction::Smaller),
        (larger, Size::Title, TextAction::Larger),
    ] {
        paint.frame(rect, false);
        let line = paint.look(size, BLACK).line;
        let place = Rect::new(rect.x, rect.y + (side - line) / 2, side, line);
        paint.line("A", size, BLACK, place, Align::Middle);
        paint.answer(rect, Action::Set(action));
    }
    let place = (
        smaller.right() + gap,
        row.y + (row.height - paint.px(10)) / 2,
    );
    paint.bar(place, bar, text.size());
}
