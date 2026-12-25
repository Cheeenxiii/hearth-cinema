//! Reads who is in the titles, which the search and their pages tell.

use std::collections::{BTreeMap, HashSet};
use std::pin::Pin;
use std::sync::{Arc, Weak};

use cxx_qt::{CxxQtType, Threading};
use tracing::warn;

use crate::bridge::browser::ffi::Browser;
use crate::jellyfin::{Server, TITLES_PER_REQUEST};
use crate::library::People;

/// How far the reading is, for one viewer.
#[derive(Default)]
pub(super) struct PeopleRead {
    /// The titles read since the start: what was kept before may have changed.
    done: HashSet<String>,
    /// Held while a thread reads, which stops once it is gone.
    under_way: Option<Arc<()>>,
    is_news: bool,
}

impl PeopleRead {
    fn is(&self, reading: &Weak<()>) -> bool {
        let under_way = self.under_way.as_ref();
        under_way.is_some_and(|it| Weak::ptr_eq(&Arc::downgrade(it), reading))
    }
}

impl Browser {
    /// Reads who is in the titles that were not read yet, some at a time.
    pub(super) fn ask_people(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        if state.people.under_way.is_some() {
            return;
        }
        let library = &state.on_server;
        // A title that was gone for a while has lost its people.
        let is_read =
            |id: &String| state.people.done.contains(id) && library.people.contains_key(id);
        let titles = library.titles.iter().map(|title| &title.id);
        let left: Vec<_> = titles.filter(|id| !is_read(id)).cloned().collect();
        let Some(account) = state.account.clone().filter(|_| !left.is_empty()) else {
            return;
        };
        let under_way = Arc::new(());
        let reading = Arc::downgrade(&under_way);
        state.people.under_way = Some(under_way);
        let viewer = self.qt_thread();
        self.once_told(account, move |account| {
            let server = Server::of(account);
            for titles in left.chunks(TITLES_PER_REQUEST) {
                if reading.strong_count() == 0 {
                    return;
                }
                match server.people(&account.session, titles) {
                    Ok(people) => {
                        let reading = Weak::clone(&reading);
                        // Nothing to show once the window has closed.
                        let _ = viewer.queue(move |browser| {
                            browser.receive_people(&reading, people);
                        });
                    }
                    Err(error) => {
                        warn!(%error, "it is not known who is in some titles");
                        // Another failure can be that of these titles alone.
                        if error.is_absence() {
                            break;
                        }
                    }
                }
            }
            let _ = viewer.queue(move |browser| browser.show_people(&reading));
        });
    }

    fn receive_people(
        mut self: Pin<&mut Self>,
        reading: &Weak<()>,
        people: BTreeMap<String, People>,
    ) {
        let mut state = self.as_mut().rust_mut();
        if !state.people.is(reading) {
            return;
        }
        for (title, people) in people {
            state.people.is_news |= state.on_server.people.get(&title) != Some(&people);
            state.people.done.insert(title.clone());
            state.on_server.people.insert(title, people);
        }
    }

    /// All that could be read is there.
    fn show_people(mut self: Pin<&mut Self>, reading: &Weak<()>) {
        let mut state = self.as_mut().rust_mut();
        if !state.people.is(reading) {
            return;
        }
        state.people.under_way = None;
        if std::mem::take(&mut state.people.is_news) {
            self.as_mut().show();
            self.keep();
        }
    }
}
