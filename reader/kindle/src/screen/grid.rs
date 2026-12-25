//! All the series of a library, or those that a search found.

use hearth_reader_core::state::Subject;

use super::Scene;
use super::parts::{COLUMNS, Card, alone, card, card_place, foot, head, pages, trouble};
use crate::action::Action;
use crate::paint::Painter;

/// How many rows are on the screen.
const ROWS: usize = 3;

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let (state, words) = (scene.state, scene.words);
    let Some(grid) = state.grid() else {
        return;
    };
    let title = match &grid.subject {
        Subject::Category(_, Some(category)) => category.name.clone(),
        Subject::Category(_, None) => words.on_kindle.to_owned(),
        Subject::Search(text) => words.quoted(text),
    };
    let start = head(paint, scene, &title);
    if grid.series.is_empty() {
        let is_search = matches!(grid.subject, Subject::Search(_));
        let text = match grid.trouble {
            Some(notice) => trouble(notice, words).title,
            None if grid.waiting => words.loading,
            None if is_search => words.nothing_matches,
            None => words.nothing_here,
        };
        return alone(paint, text);
    }
    let seen = ROWS * COLUMNS;
    scene.list.cut(grid.series.len(), seen);
    let first = scene.list.at * seen;
    let height = (foot(paint) - start) / ROWS as i32;
    let cards = grid.series.iter().enumerate().skip(first).take(seen);
    for (place, (index, series)) in cards.enumerate() {
        let top = start + height * (place / COLUMNS) as i32;
        let mut place = card_place(paint, place % COLUMNS, top);
        // What is left of the row is for the title.
        place.height = height - paint.px(12 + 44 + 18);
        let one = Card::Series(series);
        card(paint, scene, place, &one, 1, Action::Choose(0, index));
    }
    pages(paint, *scene.list, words);
}
