//! How the view is told of the server that the listener links.

use cxx_qt::CxxQtType;
use hearth_kit_ui::described::{Describe, Described};

use super::music::ffi::Music;
use crate::linking::{Question, Trouble};

fn trouble(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Unreachable => "unreachable",
        Trouble::Untrusted => "untrusted",
        Trouble::Starting => "starting",
        Trouble::NoServer => "no-server",
        Trouble::Refused => "refused",
        Trouble::Forbidden => "forbidden",
        Trouble::NoTokens => "no-tokens",
        Trouble::Failed => "failed",
    }
}

impl Music {
    /// Its `kind`, its `address`, the `name` of the listener there, and why it does
    /// not give its music (`trouble`); whether what plays comes from it (`plays`).
    /// Empty without any.
    pub fn server(&self) -> Described {
        let stage = &self.rust().stage;
        let Some(account) = stage.account() else {
            return Described::default();
        };
        Described::default()
            .text("kind", &account.server)
            .text("address", &account.address())
            .text("name", &account.name)
            .text_if("trouble", stage.trouble().map(trouble))
            .with("plays", &stage.needs_server())
    }

    /// The `question`: `address`, `name` or `password`; whether the server is to
    /// answer (`waiting`), why what was typed did not do (`trouble`), and the kind
    /// of the server once it is found (`server`).
    pub fn asking(&self) -> Described {
        let Some(linking) = self.rust().stage.linking() else {
            return Described::default();
        };
        let question = match linking.question() {
            Question::Address => "address",
            Question::Name => "name",
            Question::Password => "password",
        };
        Described::default()
            .text("question", question)
            .with("waiting", &linking.is_waiting())
            .text_if("trouble", linking.trouble().map(trouble))
            .text_if("server", linking.server())
    }
}
