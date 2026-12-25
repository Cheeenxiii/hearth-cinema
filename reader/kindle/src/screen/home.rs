//! The home screen: the libraries, the book that was read last, and the rows.

use hearth_ink::canvas::{BLACK, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::shelf::{Book, CategoryKind, Cover};
use hearth_reader_core::state::{DRIVES, Notice, Row, Top};

use super::Scene;
use super::parts::{
    COLUMNS, Card, card, card_place, cover_of, foot, label, pages, place_in, read, trouble,
};
use crate::action::Action;
use crate::paint::{BUTTON, FADED, Painter, Pill, SIDE, Size};
use crate::status;

/// The top of the buttons, and that of what is under them.
const NAVIGATION: i32 = 130;
const START: i32 = 266;
/// The height of the book that was read last, with what is under it.
const LAST: i32 = 489 + 44;
/// From the title of a row to its covers.
const HEADING: i32 = 78;

/// Some cards of a row, that fit side by side.
struct Part {
    title: String,
    row: usize,
    columns: Vec<usize>,
}

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    status::button(paint, scene.now, scene.words);
    navigation(paint, scene);
    let state = scene.state;
    let rows = &state.home.rows;
    if let Some((row, notice)) = rows.iter().enumerate().find_map(|(at, row)| match row {
        Row::Notice(notice) => Some((at, *notice)),
        _ => None,
    }) && rows.len() == 1
    {
        return tell(paint, scene, paint.px(560), (row, notice));
    }
    let last = match rows.first() {
        Some(Row::Started(books)) => books.first(),
        _ => None,
    };
    let strips = strips(scene, last.is_some());
    // The first part has one row under the book, and the others two.
    let beside_last = usize::from(last.is_some());
    scene.list.cut(strips.len() + beside_last, 2);
    let at = scene.list.at;
    let mut top = paint.px(START);
    let first = if at == 0 { 0 } else { 2 * at - beside_last };
    if at == 0
        && let Some(book) = last
    {
        read_last(paint, scene, book, top);
        top += paint.px(LAST);
    }
    let seen = if at == 0 { 2 - beside_last } else { 2 };
    let height = (foot(paint) - paint.px(START)) / 2;
    let mut above = None;
    for strip in strips.iter().skip(first).take(seen) {
        // A row that goes on is told once.
        let title = (above != Some(strip.row)).then_some(&*strip.title);
        draw_strip(paint, scene, strip, title.unwrap_or_default(), top);
        above = Some(strip.row);
        top += height;
    }
    pages(paint, *scene.list, scene.words);
}

fn navigation(paint: &mut Painter<'_, Action>, scene: &Scene<'_>) {
    let words = scene.words;
    let (side, gap, top) = (paint.px(SIDE), paint.px(12), paint.px(NAVIGATION));
    let mut right = paint.canvas.bounds().width - side;
    let tops = || scene.state.home.tops.iter().enumerate();
    for (column, one) in tops().rev() {
        let icon = match one {
            Top::Search => "magnifying-glass",
            Top::Settings => "gear-six",
            Top::Quit => "power",
            Top::Category(..) => continue,
        };
        let pill = Pill {
            icon: Some(icon),
            ..Pill::default()
        };
        right -= paint.px(BUTTON);
        paint.pill((right, top), pill, Action::Choose(0, column));
        right -= gap;
    }
    let mut left = paint
        .pill((side, top), label(words.home, true), Action::Nothing)
        .right()
        + gap;
    for (column, one) in tops() {
        let name = match one {
            Top::Category(_, Some(category)) => &category.name,
            Top::Category(_, None) => words.on_kindle,
            _ => continue,
        };
        let pill = label(name, false);
        // Those that have no room have a row of their own.
        if left + paint.pill_width(pill) > right {
            continue;
        }
        let rect = paint.pill((left, top), pill, Action::Choose(0, column));
        left = rect.right() + gap;
    }
}

/// The rows, cut to the width of the screen.
fn strips(scene: &Scene<'_>, has_last: bool) -> Vec<Part> {
    let words = scene.words;
    let is_new = scene
        .state
        .server()
        .is_some_and(|it| it.kind.tells_what_is_new());
    let mut strips = Vec::new();
    for (at, row) in scene.state.home.rows.iter().enumerate() {
        let title = match row {
            Row::Started(_) => words.resume.to_owned(),
            Row::Copies(_) => words.downloaded.to_owned(),
            Row::Latest(shelf, None, _) if *shelf == DRIVES => words.on_kindle.to_owned(),
            Row::Latest(_, None, _) => String::new(),
            Row::Latest(_, Some(category), _) => match category.kind {
                CategoryKind::Library if is_new => words.recent(&category.name),
                CategoryKind::Library | CategoryKind::Genre => category.name.clone(),
            },
            Row::Notice(_) => String::new(),
        };
        let mut push = |columns: &[usize]| {
            strips.push(Part {
                title: title.clone(),
                row: at,
                columns: columns.to_vec(),
            });
        };
        let first = usize::from(at == 0 && has_last);
        let columns: Vec<usize> = (first..row.len()).collect();
        match row {
            // The last card, which opens them all, stands for those that do not fit.
            Row::Latest(.., part) if part.more && columns.len() > COLUMNS => {
                let mut columns = columns[..COLUMNS - 1].to_vec();
                columns.push(row.len() - 1);
                push(&columns);
            }
            _ => columns.chunks(COLUMNS).for_each(push),
        }
    }
    strips
}

fn draw_strip(
    paint: &mut Painter<'_, Action>,
    scene: &mut Scene<'_>,
    strip: &Part,
    title: &str,
    top: i32,
) {
    let state = scene.state;
    let Some(row) = state.home.rows.get(strip.row) else {
        return;
    };
    if let Row::Notice(notice) = row {
        return tell(paint, scene, top, (strip.row, *notice));
    }
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    let line = paint.look(Size::Heading, BLACK).line;
    let place = Rect::new(side, top, width, line);
    paint.line(title, Size::Heading, BLACK, place, Align::Left);
    for (at, &column) in strip.columns.iter().enumerate() {
        let one = match row {
            Row::Started(books) => books.get(column).map(Card::Book),
            Row::Copies(series) => series.get(column).map(Card::Series),
            Row::Latest(.., part) => part.series.get(column).map(Card::Series),
            Row::Notice(_) => None,
        };
        let place = card_place(paint, at, top + paint.px(HEADING));
        let action = Action::Choose(strip.row + 1, column);
        card(paint, scene, place, &one.unwrap_or(Card::More), 3, action);
    }
}

/// The book that was read last, in large.
fn read_last(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>, book: &Book, top: i32) {
    let words = scene.words;
    let side = paint.px(SIDE);
    let action = Action::Choose(1, 0);
    let place = Rect::new(side, top, paint.px(330), paint.px(489));
    let seen = cover_of(scene, &book.key, Cover::Book(book.key.id.clone()), place);
    paint.cover(place, &seen);
    paint.answer(place, action);
    let left = place.right() + paint.px(44);
    let width = paint.canvas.bounds().width - side - left;
    let button = place.bottom() - paint.px(BUTTON);
    let about = scene.state.home.about(&book.series);

    let title = paint.look(Size::Title, BLACK).line;
    let line = paint.look(Size::Body, BLACK).line;
    let mut row = Rect::new(left, top, width, 2 * title);
    row.y += paint.text(&book.series_title, Size::Title, BLACK, row) + paint.px(8);
    row.height = line;
    let volume = words.volume(&book.name);
    let authors = about.map(|about| about.authors.join(", "));
    let under = if volume == book.series_title {
        authors.unwrap_or_default()
    } else {
        volume
    };
    if !under.is_empty() {
        paint.line(&under, Size::Body, FADED, row, Align::Left);
        row.y += line;
    }
    if let Some(share) = read(book) {
        row.y += paint.px(22);
        paint.bar((left, row.y), width, share);
        row.y += paint.px(10 + 16);
    }
    if let Some(at) = place_in(book, words) {
        paint.line(&at, Size::Body, FADED, row, Align::Left);
        row.y += line + paint.px(12);
    }
    row.height = (button - paint.px(16) - row.y) / line * line;
    if let Some(about) = about.filter(|_| row.height > 0) {
        paint.text(&about.summary, Size::Body, BLACK, row);
    }
    let pill = Pill {
        icon: Some("book-open"),
        label: Some(if book.progress.is_started() {
            words.resume
        } else {
            words.read
        }),
        is_on: true,
    };
    paint.pill((left, button), pill, action);
}

/// Something for the reader to do.
fn tell(
    paint: &mut Painter<'_, Action>,
    scene: &Scene<'_>,
    top: i32,
    (row, notice): (usize, Notice),
) {
    let trouble = trouble(notice, scene.words);
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    let line = paint.look(Size::Heading, BLACK).line;
    let place = Rect::new(side, top, width, line);
    paint.line(trouble.title, Size::Heading, BLACK, place, Align::Left);
    let line = paint.look(Size::Body, FADED).line;
    let mut place = Rect::new(side, place.bottom() + paint.px(12), width, 4 * line);
    place.y += paint.text(trouble.detail, Size::Body, FADED, place);
    let button = (side, place.y + paint.px(28));
    paint.pill(
        button,
        label(trouble.answer, true),
        Action::Choose(row + 1, 0),
    );
}
