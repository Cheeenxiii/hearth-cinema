//! What the view reads of the search.

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use super::{Described, number, put, put_text};
use crate::bridge::browser::ffi::{Browser, SearchPart};
use crate::search::{COLUMNS, KEY_COLUMNS, Key, KeyPlace, Part, Search};

impl Browser {
    pub fn search_part(&self) -> SearchPart {
        match self.search().part() {
            Part::Keys => SearchPart::Keys,
            Part::Ideas => SearchPart::Ideas,
            Part::Found => SearchPart::Found,
        }
    }

    pub fn key(&self) -> i32 {
        number(self.search().key())
    }

    pub fn idea(&self) -> i32 {
        number(self.search().idea())
    }

    pub fn found(&self) -> i32 {
        number(self.search().place())
    }

    pub fn key_columns(&self) -> i32 {
        number(KEY_COLUMNS)
    }

    pub fn key_count(&self) -> i32 {
        number(Search::keys().count())
    }

    pub fn key_at(&self, key: i32) -> Described {
        let mut described = Described::default();
        let Ok(index) = usize::try_from(key) else {
            return described;
        };
        match Search::keys().nth(index) {
            Some(Key::Letter(letter)) => {
                put_text(&mut described, "letter", Some(&letter.to_string()));
            }
            Some(Key::Erase) => put(&mut described, "erases", &true),
            Some(Key::Space) | None => {}
        }
        let KeyPlace { column, line, span } = Search::place_of(index);
        put(&mut described, "column", &number(column));
        put(&mut described, "line", &number(line));
        put(&mut described, "span", &number(span));
        described
    }

    pub fn search_text(&self) -> QString {
        self.search().text().into()
    }

    pub fn ideas(&self) -> QStringList {
        list(self.search().ideas())
    }

    pub fn found_count(&self) -> i32 {
        number(self.search().found().len())
    }

    pub fn found_at(&self, place: i32) -> Described {
        let state = self.rust();
        usize::try_from(place)
            .ok()
            .and_then(|place| self.search().found().get(place))
            .and_then(|&item| state.browse.library().titles.get(item))
            .map_or_else(Described::default, |title| state.describe(title))
    }

    pub fn found_columns(&self) -> i32 {
        number(COLUMNS)
    }

    fn search(&self) -> &Search {
        self.rust().browse.search()
    }
}

fn list<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> QStringList {
    let mut list = QStringList::default();
    for text in texts {
        list.append(text.as_ref().into());
    }
    list
}
