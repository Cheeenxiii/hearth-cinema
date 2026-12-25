//! What the view reads of the search.

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use super::{Describe, Described, number};
use crate::bridge::browser::ffi::{Browser, SearchPart};
use crate::search::{Idea, KEY_COLUMNS, Key, KeyPlace, Part, Search};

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
                described.put_text_if("letter", Some(&letter.to_string()));
            }
            Some(Key::Erase) => described.put("erases", &true),
            Some(Key::Space) | None => {}
        }
        let KeyPlace { column, line, span } = Search::place_of(index);
        described.put("column", &number(column));
        described.put("line", &number(line));
        described.put("span", &number(span));
        described
    }

    pub fn search_text(&self) -> QString {
        self.search().text().into()
    }

    pub fn ideas(&self) -> QStringList {
        list(self.search().ideas().iter().map(Idea::name))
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
