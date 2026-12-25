//! What the view reads of the search.

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use super::number;
use crate::bridge::browser::ffi::{Browser, SearchPart};
use crate::search::{Idea, Part, Search};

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
