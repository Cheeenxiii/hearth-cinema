//! Keeps the list of the viewer, here and on the server.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use tracing::warn;

use crate::bridge::browser::ffi::Browser;
use crate::jellyfin::Session;

impl Browser {
    /// The viewer has put a title in their list, or taken it off.
    pub(super) fn keep_in_list(mut self: Pin<&mut Self>, title: String, is_listed: bool) {
        let mut state = self.as_mut().rust_mut();
        state.kept.list(title, is_listed);
        state.write_preferences();
        self.as_mut().renew();
        self.keep();
        self.tell_list();
    }

    /// Tells the server what it does not know of the list.
    pub(super) fn tell_list(&self) {
        let state = self.rust();
        let Some(account) = &state.account else {
            return;
        };
        let library = state.browse.library();
        for (title, &is_listed) in state.kept.untold_list() {
            if library.title(title).is_none() {
                continue;
            }
            let (account, title) = (account.clone(), title.clone());
            let viewer = self.qt_thread();
            state.teller.run(move || {
                let server = account.server();
                match server.list(&account.session, &title, is_listed) {
                    Ok(()) => {
                        // Nothing to show once the window has closed.
                        let _ = viewer.queue(move |browser| {
                            browser.told_list(&account.session, &title, is_listed);
                        });
                    }
                    Err(error) => warn!(%error, "the server does not know the list"),
                }
            });
        }
    }

    fn told_list(mut self: Pin<&mut Self>, viewer: &Session, title: &str, is_listed: bool) {
        let mut state = self.as_mut().rust_mut();
        if state.account.as_ref().map(|account| &account.session) != Some(viewer) {
            return;
        }
        state.kept.told_list(title, is_listed);
        state.write_preferences();
        if state.reading {
            // What is being read may be from before.
            self.ask();
        }
    }
}
