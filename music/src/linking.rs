//! What the listener types to link the server that has their music: its address,
//! then their name there, then their password.

use std::sync::atomic::{AtomicU64, Ordering};

use hearth_design::navigation::Direction;
use hearth_design::text_entry::{
    Arrangement, Button as Key, Charset, Input, Kind, Limit, Reply, Request, TextEntry,
};
use hearth_kit::http;

use crate::server::account::{Account, Found, Password};
use crate::server::{Error, Result};

/// Longer than any address, name or password, in characters.
const LONGEST: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Address,
    Name,
    Password,
}

/// Why what was typed did not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Unreachable,
    Untrusted,
    Starting,
    /// Something else answers at this address.
    NoServer,
    Refused,
    Forbidden,
    /// The server does not let applications in with this account.
    NoTokens,
    Failed,
}

impl Trouble {
    /// Whether the server answers, and does not let this account in.
    pub fn is_of_account(self) -> bool {
        matches!(self, Self::Refused | Self::Forbidden | Self::NoTokens)
    }
}

impl From<&http::Error> for Trouble {
    fn from(error: &http::Error) -> Self {
        match error {
            http::Error::Unreachable(_) => Self::Unreachable,
            http::Error::Untrusted(_) => Self::Untrusted,
            http::Error::Starting => Self::Starting,
            http::Error::AnotherServer => Self::NoServer,
            http::Error::Refused => Self::Refused,
            http::Error::Forbidden => Self::Forbidden,
            http::Error::Missing | http::Error::Failed(_) => Self::Failed,
        }
    }
}

impl From<&Error> for Trouble {
    fn from(error: &Error) -> Self {
        match error {
            Error::Http(error) => error.into(),
            Error::NoTokens => Self::NoTokens,
            Error::Failed { .. } => Self::Failed,
        }
    }
}

/// Tells what is asked of a server apart from all the rest, as long as the
/// application runs: the answer to what was given up can come much later.
pub type Number = u64;

/// What the listener asks for.
#[derive(Debug, Clone)]
pub enum Wish {
    Find {
        number: Number,
        address: String,
    },
    SignIn {
        number: Number,
        found: Found,
        name: String,
        password: Password,
    },
    /// Keep the letters of the keyboard as they now stand.
    Arrange(Arrangement),
    /// The press has nowhere to go; `None` when the text takes nothing more.
    Nudge(Option<Direction>),
    /// They give up.
    Leave,
}

pub struct Linking {
    question: Question,
    entry: TextEntry,
    arrangement: Arrangement,
    /// What the server is to answer.
    awaited: Option<Number>,
    trouble: Option<Trouble>,
    found: Option<Found>,
    address: String,
    name: String,
}

impl Linking {
    /// Starts from what is known of the server.
    pub fn new(arrangement: Arrangement, address: String, name: String) -> Self {
        Self {
            question: Question::Address,
            entry: entry(Question::Address, &address, arrangement),
            arrangement,
            awaited: None,
            trouble: None,
            found: None,
            address,
            name,
        }
    }

    pub fn question(&self) -> Question {
        self.question
    }

    pub fn entry(&self) -> &TextEntry {
        &self.entry
    }

    /// Whether the server is to answer.
    pub fn is_waiting(&self) -> bool {
        self.awaited.is_some()
    }

    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    /// The name of the server that was found.
    pub fn server(&self) -> Option<&str> {
        self.found.as_ref().map(Found::name)
    }

    /// Whether the server is still to give this answer.
    pub fn awaits(&self, number: Number) -> bool {
        self.awaited == Some(number)
    }

    /// Whether this answers what was asked last, and the listener did not give up.
    fn is_answered(&mut self, number: Number) -> bool {
        self.awaited.take_if(|awaited| *awaited == number).is_some()
    }

    pub fn learn_found(&mut self, number: Number, found: http::Result<Found>) {
        if !self.is_answered(number) {
            return;
        }
        match found {
            Ok(found) => {
                self.found = Some(found);
                self.ask(Question::Name);
            }
            Err(error) => self.trouble = Some((&error).into()),
        }
    }

    /// Gives the account once the listener is let in.
    pub fn learn_account(&mut self, number: Number, account: Result<Account>) -> Option<Account> {
        if !self.is_answered(number) {
            return None;
        }
        account
            .inspect_err(|error| self.trouble = Some(error.into()))
            .ok()
    }

    /// Gives the keyboard what happens.
    pub fn type_in(&mut self, now_ms: u64, input: Input) -> Option<Wish> {
        if self.is_waiting() && input != Input::Tick {
            if matches!(input, Input::Pressed(Key::Back) | Input::Cancel) {
                // Only the last choice is taken back.
                self.awaited = None;
            }
            return None;
        }
        let before = self.entry.given_back();
        let reply = self.entry.handle(now_ms, input);
        if self.entry.given_back() != before {
            self.trouble = None;
        }
        match reply {
            Reply::Nothing => None,
            Reply::Boundary(direction) => Some(Wish::Nudge(direction)),
            Reply::Arranged(arrangement) => {
                self.arrangement = arrangement;
                Some(Wish::Arrange(arrangement))
            }
            Reply::Cancelled => {
                match self.question {
                    Question::Password => self.ask(Question::Name),
                    Question::Name => self.ask(Question::Address),
                    Question::Address => return Some(Wish::Leave),
                }
                None
            }
            Reply::Done(text) => {
                // It stays open under the answer, which may ask to correct it.
                self.entry.handle(now_ms, Input::ReleaseAll);
                self.trouble = None;
                self.take(text)
            }
        }
    }

    /// When [`Input::Tick`] is due, if ever.
    pub fn deadline_ms(&self) -> Option<u64> {
        self.entry.next_deadline_ms()
    }

    fn take(&mut self, text: String) -> Option<Wish> {
        match self.question {
            Question::Address => {
                self.address.clone_from(&text);
                let number = self.wait();
                Some(Wish::Find {
                    number,
                    address: text,
                })
            }
            Question::Name => {
                self.name = text;
                self.ask(Question::Password);
                None
            }
            Question::Password => {
                let found = self.found.clone()?;
                Some(Wish::SignIn {
                    number: self.wait(),
                    found,
                    name: self.name.clone(),
                    password: Password(text),
                })
            }
        }
    }

    fn wait(&mut self) -> Number {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        self.awaited = Some(number);
        number
    }

    fn ask(&mut self, question: Question) {
        let text = match question {
            Question::Address => &self.address,
            Question::Name => &self.name,
            Question::Password => "",
        };
        self.entry = entry(question, text, self.arrangement);
        self.question = question;
        self.trouble = None;
    }
}

fn entry(question: Question, text: &str, arrangement: Arrangement) -> TextEntry {
    let (kind, charset) = match question {
        Question::Address => (Kind::Address, Charset::VisibleAscii),
        Question::Name => (Kind::Text, Charset::Any),
        Question::Password => (Kind::Password, Charset::Any),
    };
    let request = Request {
        text: text.to_owned(),
        kind,
        // An account of Jellyfin may have no password.
        min_chars: usize::from(question != Question::Password),
        max: Limit::Chars(LONGEST),
        charset,
    };
    TextEntry::new(request, arrangement)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::subsonic;

    fn say(linking: &mut Linking, text: &str) -> Option<Wish> {
        for letter in text.chars() {
            linking.type_in(0, Input::Typed(letter));
        }
        linking.type_in(0, Input::Done)
    }

    fn found() -> Found {
        Found::Subsonic(subsonic::Found {
            address: "http://nas:4533".to_owned(),
            name: "Navidrome".to_owned(),
        })
    }

    fn linking() -> Linking {
        Linking::new(Arrangement::Qwerty, String::new(), String::new())
    }

    /// Looks for a server, and gives what it is to answer.
    fn look_for(linking: &mut Linking, address: &str) -> Number {
        match say(linking, address) {
            Some(Wish::Find { number, .. }) => number,
            wish => panic!("no server is looked for, but {wish:?}"),
        }
    }

    /// Asked for the name, once the server is found.
    fn on_name() -> Linking {
        let mut linking = linking();
        let number = look_for(&mut linking, "nas");
        linking.learn_found(number, Ok(found()));
        assert_eq!(linking.question(), Question::Name);
        linking
    }

    #[test]
    fn what_was_wrong_is_told_until_it_is_corrected() {
        let mut linking = linking();
        let number = look_for(&mut linking, "nas");
        linking.learn_found(number, Err(http::Error::AnotherServer));
        assert_eq!(linking.trouble(), Some(Trouble::NoServer));
        assert_eq!(linking.entry().given_back(), "nas");
        linking.type_in(0, Input::Typed('2'));
        assert_eq!(linking.trouble(), None);
    }

    #[test]
    fn an_answer_that_nobody_waits_for_is_left_out() {
        let mut before = linking();
        let old = look_for(&mut before, "nas");
        before.type_in(0, Input::Pressed(Key::Back));
        before.learn_found(old, Ok(found()));
        assert_eq!(before.question(), Question::Address);
        let leaves = before.type_in(0, Input::Pressed(Key::Back));
        assert!(matches!(leaves, Some(Wish::Leave)));
        // Nor when it comes once another server is looked for.
        let mut linking = linking();
        look_for(&mut linking, "attic");
        linking.learn_found(old, Ok(found()));
        assert_eq!(linking.question(), Question::Address);
        assert!(linking.is_waiting());
    }

    #[test]
    fn the_password_can_be_empty_and_is_never_shown() {
        let mut linking = on_name();
        assert!(say(&mut linking, "Ada").is_none());
        assert_eq!(linking.question(), Question::Password);
        let Some(Wish::SignIn { number, name, .. }) = say(&mut linking, "") else {
            panic!("nobody signs in");
        };
        assert_eq!(name, "Ada");
        let refused = Err(http::Error::Refused.into());
        assert_eq!(linking.learn_account(number, refused), None);
        assert_eq!(linking.trouble(), Some(Trouble::Refused));
        let wish = format!("{:?}", say(&mut linking, "secret"));
        assert!(!wish.contains("secret"));
    }

    #[test]
    fn the_listener_goes_back_to_what_they_typed() {
        let mut linking = on_name();
        say(&mut linking, "Ada");
        linking.type_in(0, Input::Cancel);
        assert_eq!(linking.entry().given_back(), "Ada");
        linking.type_in(0, Input::Cancel);
        assert_eq!(linking.entry().given_back(), "nas");
    }
}
