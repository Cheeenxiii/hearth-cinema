//! How the view is told what the listener looks for, and what is found.

use cxx_qt::CxxQtType;
use hearth_kit_ui::described::{Describe, Described, number};

use super::music::ffi::{self, Music};
use super::music::index_or_none;
use crate::search::{Hit, Kind, Row, Search};

impl Music {
    fn search(&self) -> &Search {
        self.rust().stage.browsing.search()
    }

    /// The `text` that is typed, and the `key` that has the focus, or gets it back;
    /// whether the focus is on what is `found`; how many `rows` that has, and the
    /// `row` that has the focus, or gets it back.
    pub fn looked_for(&self) -> Described {
        let search = self.search();
        Described::default()
            .text("text", search.pad().text())
            .number("key", search.pad().key())
            .with("found", &search.is_on_found())
            .number("rows", search.rows().len())
            .number("row", search.row())
    }

    fn row_found(&self, row: i32) -> Option<&Row> {
        self.search().rows().get(usize::try_from(row).ok()?)
    }

    /// What it is `about`: some cards, with their `count` and the `column` that has
    /// the focus, or gets it back; or a song, by the place of its `album` and its own
    /// there (`song`), which tells whether it is the `first`.
    pub fn found_at(&self, row: i32) -> Described {
        let describe = |kind: ffi::Kind| Described::default().with("about", &kind.repr);
        match self.row_found(row) {
            None => Described::default(),
            Some(Row::Cards {
                kind,
                places,
                column,
            }) => {
                let kind = match kind {
                    Kind::Played => ffi::Kind::Played,
                    Kind::Downloaded => ffi::Kind::Downloaded,
                    Kind::Added => ffi::Kind::Added,
                    Kind::Artists => ffi::Kind::Artists,
                    Kind::Albums => ffi::Kind::Albums,
                };
                describe(kind)
                    .number("count", places.len())
                    .number("column", *column)
            }
            Some(Row::Song { album, song }) => {
                let before = self.row_found(row - 1);
                describe(ffi::Kind::Songs)
                    .with("first", &!matches!(before, Some(Row::Song { .. })))
                    .number("album", *album)
                    .number("song", *song)
            }
        }
    }

    pub fn place_found(&self, row: i32, column: i32) -> i32 {
        let hit = || {
            let column = usize::try_from(column).ok()?;
            self.row_found(row)?.hit(column)
        };
        match hit() {
            Some(Hit::Artist(place) | Hit::Album(place) | Hit::Song(place, _)) => number(place),
            None => index_or_none(None),
        }
    }
}
