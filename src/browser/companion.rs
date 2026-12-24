//! Who watches with the viewer.

use std::pin::Pin;
use std::thread;

use cxx_qt::CxxQtType;
use hearth_kit::jellyfin::account::Account;
use tracing::warn;

use super::BrowserRust;
use crate::bridge::browser::ffi::Browser;
use crate::jellyfin::{self, Error};
use crate::library::Companion;

impl BrowserRust {
    pub(super) fn companion(&self) -> Option<Account> {
        self.companions.as_ref()?.of(self.viewer())
    }

    /// Follows who watches with the viewer.
    pub(super) fn renew_companion(&mut self) {
        let companion = self.companion().map(|companion| companion.session.name);
        let has_others = self.account.is_some() && self.companions.is_some();
        self.browse.settings.has_others = has_others;
        self.browse.settings.companion = companion;
    }
}

impl Browser {
    /// Asks someone to share what they have watched.
    pub(super) fn invite(self: Pin<&mut Self>) {
        if let Some(account) = self.rust().account.clone() {
            self.link_with(move |linker, browser| linker.invite(browser, &account));
        }
    }

    /// What the companion shares is read, unless the library was asked for
    /// again since. What was known of it stays while their server is away.
    pub(super) fn hear_companion(
        mut self: Pin<&mut Self>,
        asked: u64,
        shared: jellyfin::Result<Companion>,
    ) {
        if self.rust().asked != asked {
            return;
        }
        let shared = match shared {
            Ok(shared) => Some(shared),
            Err(Error::Refused) => {
                warn!("the companion was signed out");
                if let Some(companions) = &self.rust().companions {
                    companions.forget(self.rust().viewer());
                }
                None
            }
            Err(error) => {
                warn!(%error, "what the companion shares is not read");
                return;
            }
        };
        self.as_mut().rust_mut().on_server.companion = shared;
        self.as_mut().show();
        self.keep();
    }

    /// Someone has agreed to it.
    pub fn accompany(mut self: Pin<&mut Self>, companion: Account) {
        self.as_mut().rust_mut().linking = false;
        self.as_mut().changed();
        self.keep_companion(Some(companion));
    }

    /// The viewer watches with this companion from now on, or with nobody.
    pub(super) fn keep_companion(mut self: Pin<&mut Self>, companion: Option<Account>) {
        let mut state = self.as_mut().rust_mut();
        if let Some(companions) = state.companions.clone() {
            companions.keep(state.viewer(), companion);
            thread::spawn(move || companions.end_sessions());
        }
        state.on_server.companion = None;
        self.as_mut().show();
        self.keep();
        self.ask();
    }
}
