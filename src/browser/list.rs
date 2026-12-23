//! Keeps the list of the viewer, here and on the server.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use tracing::warn;

use crate::bridge::browser::ffi::Browser;
use crate::jellyfin::Session;
use crate::preferences::Listing;

impl Browser {
    /// The viewer has put a title in their list, or taken it off.
    pub(super) fn keep_in_list(mut self: Pin<&mut Self>, title: String, is_listed: bool) {
        let mut state = self.as_mut().rust_mut();
        let listing = state.kept.list(title.clone(), is_listed);
        state.write_preferences();
        self.as_mut().renew();
        self.keep();
        // Else it is told with the rest once the server answers.
        if !self.rust().offline && !self.rust().is_on_drive(&title) {
            self.tell_listing(title, listing);
        }
    }

    /// Tells the server what it does not know of the list.
    pub(super) fn tell_list(&self) {
        let state = self.rust();
        let library = state.browse.library();
        for (title, listing) in state.kept.untold_list() {
            if library.title(title).is_some_and(|title| !title.on_drive) {
                self.tell_listing(title.clone(), *listing);
            }
        }
    }

    fn tell_listing(&self, title: String, listing: Listing) {
        let Some(account) = self.rust().account.clone() else {
            return;
        };
        let viewer = self.qt_thread();
        self.rust().teller.run(move || {
            let told = account
                .server()
                .list(&account.session, &title, listing.is_listed);
            match told {
                Ok(()) => {
                    // Nothing to show once the window has closed.
                    let _ = viewer.queue(move |browser| {
                        browser.told_list(&account.session, &title, listing);
                    });
                }
                Err(error) => warn!(%error, "the server does not know the list"),
            }
        });
    }

    fn told_list(mut self: Pin<&mut Self>, viewer: &Session, title: &str, listing: Listing) {
        let mut state = self.as_mut().rust_mut();
        if state.account.as_ref().map(|account| &account.session) != Some(viewer) {
            return;
        }
        state.kept.told_list(title, listing);
        state.write_preferences();
        if state.reading {
            // What is being read may be from before.
            self.ask_once_told();
        }
    }
}
