//! Where the viewer is while they link the application to the server that has
//! their films: the server, the account, then a code to type on a phone. What a
//! phone cannot do for them, they type here.

use std::fmt;
use std::time::Duration;

use hearth_controller::buttons::{Button, Buttons, Device};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{
    Arrangement, Button as Key, Charset, Input, Kind, Limit, Reply, Request, TextEntry,
};
use hearth_kit::jellyfin::{Error, Found, ListedAccount};
use hearth_kit_ui::keyboard;

use crate::BUTTONS;

/// Longer than any address, name or password, in characters.
const LONGEST: usize = 256;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Servers,
    /// The viewer types that of a server which is not found on the network.
    Address,
    Accounts,
    Code,
    /// They type that of an account which the server does not show.
    Name,
    Password,
}

/// What the viewer can do beside typing the code elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instead {
    Password,
    /// Ask for another code, once something went wrong.
    Again,
}

/// Why the last thing asked of the server did not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    Unreachable,
    Untrusted,
    Starting,
    /// The account may not be used from here.
    Forbidden,
    /// The server lets nobody in with a code.
    NoCodes,
    WrongPassword,
    /// Something else answers at this address, or nothing can.
    NoServer,
    /// The one who is invited is the viewer.
    SameAccount,
    Failed,
}

impl From<&Error> for Trouble {
    fn from(error: &Error) -> Self {
        match error {
            Error::Unreachable(_) => Self::Unreachable,
            Error::Untrusted(_) => Self::Untrusted,
            Error::Starting => Self::Starting,
            Error::Forbidden => Self::Forbidden,
            Error::AnotherServer => Self::NoServer,
            Error::Refused | Error::Missing | Error::Failed(_) => Self::Failed,
        }
    }
}

/// A name and a password, as they were typed.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub name: String,
    pub password: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials").finish_non_exhaustive()
    }
}

/// What the viewer asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// Read the accounts of this server.
    Open(Found),
    /// Read those of the server at the address that they typed.
    Reach(String),
    /// Enter with an account that may have no password, or else with a code.
    Enter(ListedAccount),
    SignIn(Credentials),
    /// Show a code, and wait until it is typed.
    Code,
    /// Nothing of the above any more.
    Stop,
    /// The viewer keeps the account they have, or has none.
    Leave,
    /// Keep the letters of the keyboard as they now stand.
    Arrange(Arrangement),
    /// Show that the press does nothing: the focus of the keyboard cannot go
    /// this way, or the text takes nothing more.
    Nudge(Option<Direction>),
}

#[derive(Debug)]
pub struct Link {
    step: Step,
    /// In the order they were found.
    servers: Vec<Found>,
    /// The network had the time to answer.
    looked: bool,
    accounts: Vec<ListedAccount>,
    /// Those that have a password. Some servers close an account after a few
    /// tries without it.
    locked: Vec<ListedAccount>,
    /// Where the focus is on each list, or comes back to.
    server: usize,
    account: usize,
    /// In [`Self::instead`].
    choice: usize,
    code: Option<String>,
    /// As [`Self::whose`].
    whose: Option<ListedAccount>,
    /// What was typed is found again.
    address: String,
    name: String,
    /// The keyboard, while the viewer types.
    entry: Option<TextEntry>,
    arrangement: Arrangement,
    /// The server is to answer the last choice.
    waiting: bool,
    trouble: Option<Trouble>,
    /// There is something to come back to.
    returns: bool,
    /// As [`Self::host`].
    host: Option<String>,
    buttons: Buttons,
}

impl Link {
    /// Starts at the servers. `returns` as [`Self::returns`], and `arrangement`
    /// is that of the keyboard.
    pub fn new(returns: bool, arrangement: Arrangement) -> Self {
        Self {
            step: Step::Servers,
            servers: Vec::new(),
            looked: false,
            accounts: Vec::new(),
            locked: Vec::new(),
            server: 0,
            account: 0,
            choice: 0,
            code: None,
            whose: None,
            address: String::new(),
            name: String::new(),
            entry: None,
            arrangement,
            waiting: false,
            trouble: None,
            returns,
            host: None,
            buttons: Buttons::default(),
        }
    }

    /// Waits for the accounts of the server that the viewer `host` has: someone
    /// else is to sign in there.
    pub fn invitation(host: &str, arrangement: Arrangement) -> Self {
        Self {
            step: Step::Accounts,
            waiting: true,
            host: Some(host.to_owned()),
            ..Self::new(true, arrangement)
        }
    }

    /// The viewer who asks someone else to sign in.
    pub fn host(&self) -> Option<&String> {
        self.host.as_ref()
    }

    /// Whether the viewer can leave without an account, to those they have or
    /// to a drive.
    pub fn returns(&self) -> bool {
        self.returns
    }

    pub fn let_return(&mut self) {
        self.returns = true;
    }

    /// Starts at the accounts of the server that is already known, once it has
    /// given them.
    pub fn again(returns: bool, arrangement: Arrangement) -> Self {
        Self {
            waiting: true,
            ..Self::new(returns, arrangement)
        }
    }

    pub fn step(&self) -> Step {
        self.step
    }

    /// Those found on the network. A last line stands for any other.
    pub fn servers(&self) -> &[Found] {
        &self.servers
    }

    pub fn looked(&self) -> bool {
        self.looked
    }

    /// Those that the server shows. A last line stands for any other.
    pub fn accounts(&self) -> &[ListedAccount] {
        &self.accounts
    }

    pub fn row(&self) -> usize {
        match self.step {
            Step::Servers => self.server,
            Step::Accounts => self.account,
            Step::Code => self.choice,
            Step::Address | Step::Name | Step::Password => 0,
        }
    }

    fn row_count(&self) -> usize {
        match self.step {
            Step::Servers => self.servers.len() + 1,
            Step::Accounts => self.accounts.len() + 1,
            Step::Code => self.instead().len(),
            Step::Address | Step::Name | Step::Password => 0,
        }
    }

    /// The lines under the code.
    pub fn instead(&self) -> &'static [Instead] {
        const ALL: &[Instead] = &[Instead::Password, Instead::Again];
        if self.trouble.is_some() {
            ALL
        } else {
            &ALL[..1]
        }
    }

    /// The name of the account whose code or password is asked for; `None` for
    /// one that the server does not show.
    pub fn whose(&self) -> Option<&str> {
        self.whose.as_ref().map(|account| account.name.as_str())
    }

    pub fn entry(&self) -> Option<&TextEntry> {
        self.entry.as_ref()
    }

    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    pub fn waiting(&self) -> bool {
        self.waiting
    }

    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    /// Adds the servers that were not known. The focus stays on its own, but
    /// goes to the first one found.
    pub fn show_servers(&mut self, found: Vec<Found>) {
        let was_on_last = self.server > 0 && self.server == self.servers.len();
        for server in found {
            match self.servers.iter_mut().find(|it| it.id == server.id) {
                Some(known) => *known = server,
                None => self.servers.push(server),
            }
        }
        if was_on_last {
            self.server = self.servers.len();
        }
        self.looked = true;
    }

    /// The server gave its accounts. One that shows none asks for a code.
    pub fn show_accounts(&mut self, accounts: Vec<ListedAccount>) -> Option<Wish> {
        self.accounts = accounts;
        self.accounts
            .retain(|account| Some(&account.id) != self.host.as_ref());
        self.account = 0;
        if self.accounts.is_empty() {
            return Some(self.ask_code(None));
        }
        self.go(Step::Accounts);
        None
    }

    /// The account cannot be entered without its password.
    pub fn refuse(&mut self, account: ListedAccount) -> Wish {
        self.locked.push(account.clone());
        self.ask_code(Some(account))
    }

    fn ask_code(&mut self, whose: Option<ListedAccount>) -> Wish {
        self.go(Step::Code);
        self.whose = whose;
        self.choice = 0;
        self.code = None;
        Wish::Code
    }

    /// Opens the keyboard for this step, on what was typed before.
    fn ask_text(&mut self, step: Step) {
        self.go(step);
        let (text, kind, min_chars, charset) = match step {
            Step::Address => (&*self.address, Kind::Address, 1, Charset::VisibleAscii),
            // An account that is known has refused an empty one.
            Step::Password => {
                let min_chars = usize::from(self.whose.is_some());
                ("", Kind::Password, min_chars, Charset::Any)
            }
            _ => (&*self.name, Kind::Text, 1, Charset::Any),
        };
        let request = Request {
            text: text.to_owned(),
            kind,
            min_chars,
            max: Limit::Chars(LONGEST),
            charset,
        };
        self.entry = Some(TextEntry::new(request, self.arrangement));
    }

    /// The viewer is linked: what they typed is not kept any longer.
    pub fn end(&mut self) {
        self.entry = None;
    }

    pub fn show_code(&mut self, code: String) {
        self.code = Some(code);
    }

    pub fn fail(&mut self, trouble: Trouble) {
        self.waiting = false;
        self.trouble = Some(trouble);
        if trouble != Trouble::NoCodes {
            let again = |line: &Instead| *line == Instead::Again;
            self.choice = self.instead().iter().position(again).unwrap_or_default();
        }
    }

    pub fn press(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        if self.entry.is_some() {
            // Several buttons may be down at once while the viewer types.
            self.type_in(Input::Pressed(keyboard::key(button)), now)
        } else if BUTTONS.contains(&button) && self.buttons.press(device, button, now) {
            self.act(button)
        } else {
            None
        }
    }

    pub fn release(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        // It may have been pressed before the keyboard opened.
        let acting = self.buttons.release(device, button, now);
        if self.entry.is_some() {
            return self.type_in(Input::Released(keyboard::key(button)), now);
        }
        self.act(acting?)
    }

    /// Gives the keyboard what happens while it is open.
    pub fn type_in(&mut self, input: Input, now: Duration) -> Option<Wish> {
        if self.waiting && input != Input::Tick {
            let is_back = matches!(input, Input::Pressed(Key::Back) | Input::Cancel);
            return is_back.then(|| self.back());
        }
        let entry = self.entry.as_mut()?;
        let before = entry.given_back();
        let reply = entry.handle(milliseconds(now), input);
        if entry.given_back() != before {
            self.trouble = None;
        }
        match reply {
            Reply::Nothing => None,
            Reply::Boundary(direction) => Some(Wish::Nudge(direction)),
            Reply::Arranged(arrangement) => {
                self.arrangement = arrangement;
                Some(Wish::Arrange(arrangement))
            }
            Reply::Cancelled => Some(self.back()),
            Reply::Done(text) => self.typed(text, now),
        }
    }

    /// When [`Input::Tick`] is due, if ever.
    pub fn next_tick(&self) -> Option<Duration> {
        let entry = self.entry.as_ref()?;
        entry.next_deadline_ms().map(Duration::from_millis)
    }

    fn typed(&mut self, text: String, now: Duration) -> Option<Wish> {
        let wish = match self.step {
            Step::Address => {
                self.address.clone_from(&text);
                Wish::Reach(text)
            }
            Step::Name => {
                self.name = text;
                self.ask_text(Step::Password);
                return None;
            }
            _ => Wish::SignIn(Credentials {
                name: self.whose().unwrap_or(&self.name).to_owned(),
                password: text,
            }),
        };
        // It stays open under the answer, which may ask to correct it.
        if let Some(entry) = &mut self.entry {
            entry.handle(milliseconds(now), Input::ReleaseAll);
        }
        self.trouble = None;
        self.waiting = true;
        Some(wish)
    }

    /// A finger touched this row.
    pub fn touch(&mut self, row: usize) -> Option<Wish> {
        if self.waiting || row >= self.row_count() {
            return None;
        }
        self.focus(row);
        self.confirm()
    }

    /// A finger asks to go back.
    pub fn touch_back(&mut self) -> Wish {
        self.back()
    }

    fn act(&mut self, button: Button) -> Option<Wish> {
        match button {
            Button::Up if !self.waiting => self.focus(self.row().saturating_sub(1)),
            Button::Down if !self.waiting => self.focus(self.row() + 1),
            Button::Confirm if !self.waiting => return self.confirm(),
            Button::Back => return Some(self.back()),
            _ => {}
        }
        None
    }

    fn focus(&mut self, row: usize) {
        let row = row.min(self.row_count().saturating_sub(1));
        match self.step {
            Step::Servers => self.server = row,
            Step::Accounts => self.account = row,
            Step::Code => self.choice = row,
            Step::Address | Step::Name | Step::Password => {}
        }
    }

    fn confirm(&mut self) -> Option<Wish> {
        let wish = match self.step {
            Step::Servers => match self.servers.get(self.server) {
                Some(server) => Wish::Open(server.clone()),
                None => {
                    self.ask_text(Step::Address);
                    return None;
                }
            },
            Step::Accounts => match self.accounts.get(self.account).cloned() {
                Some(account) if !self.locked.contains(&account) => Wish::Enter(account),
                whose => return Some(self.ask_code(whose)),
            },
            Step::Code => {
                return Some(match self.instead().get(self.choice)? {
                    Instead::Again => self.ask_code(self.whose.clone()),
                    Instead::Password => {
                        self.ask_text(match self.whose {
                            Some(_) => Step::Password,
                            None => Step::Name,
                        });
                        Wish::Stop
                    }
                });
            }
            Step::Address | Step::Name | Step::Password => return None,
        };
        self.trouble = None;
        self.waiting = true;
        Some(wish)
    }

    fn back(&mut self) -> Wish {
        match self.step {
            Step::Accounts | Step::Code if self.host.is_some() && self.accounts.is_empty() => {
                return Wish::Leave;
            }
            // Only the last choice is taken back.
            _ if self.waiting => self.waiting = false,
            Step::Servers => return Wish::Leave,
            Step::Accounts if self.host.is_some() => return Wish::Leave,
            Step::Code if !self.accounts.is_empty() => self.go(Step::Accounts),
            Step::Address => {
                self.address = self.left_typed();
                self.go(Step::Servers);
            }
            Step::Accounts | Step::Code => self.go(Step::Servers),
            Step::Password if self.whose.is_none() => self.ask_text(Step::Name),
            Step::Name => {
                self.name = self.left_typed();
                return self.ask_code(None);
            }
            Step::Password => return self.ask_code(self.whose.clone()),
        }
        Wish::Stop
    }

    fn left_typed(&self) -> String {
        let entry = self.entry.as_ref();
        entry.map(TextEntry::given_back).unwrap_or_default()
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.entry = None;
        self.waiting = false;
        self.trouble = None;
    }
}

fn milliseconds(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new() -> Link {
        Link::new(false, Arrangement::Qwerty)
    }

    fn type_text(link: &mut Link, text: &str) -> Option<Wish> {
        for c in text.chars() {
            assert_eq!(link.type_in(Input::Typed(c), Duration::ZERO), None);
        }
        tap(link, Button::Menu)
    }

    fn found(id: &str) -> Found {
        Found {
            id: id.to_owned(),
            name: id.to_uppercase(),
            address: format!("http://{id}:8096"),
        }
    }

    fn account(name: &str) -> ListedAccount {
        ListedAccount {
            id: name.to_owned(),
            name: name.to_owned(),
        }
    }

    fn tap(link: &mut Link, button: Button) -> Option<Wish> {
        let wish = link.press(Device::Keyboard, button, Duration::ZERO);
        link.release(Device::Keyboard, button, Duration::ZERO);
        wish
    }

    #[test]
    fn a_finger_goes_from_the_server_to_the_code_and_back() {
        let mut link = new();
        link.show_servers(vec![found("nas"), found("den")]);
        assert_eq!(link.touch(9), None);
        assert_eq!(link.touch(1), Some(Wish::Open(found("den"))));
        // Nothing else opens until the server answers.
        assert_eq!(link.touch(0), None);
        link.show_accounts(vec![account("sam"), account("kim")]);
        assert_eq!(link.touch(1), Some(Wish::Enter(account("kim"))));
        assert_eq!(link.refuse(account("kim")), Wish::Code);
        assert_eq!(link.touch_back(), Wish::Stop);
        assert_eq!(link.step(), Step::Accounts);
        assert_eq!(link.touch_back(), Wish::Stop);
        assert_eq!(link.step(), Step::Servers);
        // The row under the servers asks for an address.
        assert_eq!(link.touch(2), None);
        assert_eq!(link.step(), Step::Address);
        link.touch_back();
        assert_eq!(link.step(), Step::Servers);
    }

    #[test]
    fn the_viewer_goes_from_the_server_to_the_code_and_back() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        assert_eq!(
            tap(&mut link, Button::Confirm),
            Some(Wish::Open(found("nas")))
        );
        // Nothing else moves until the server answers.
        assert_eq!(tap(&mut link, Button::Confirm), None);
        assert_eq!(link.show_accounts(vec![account("sam")]), None);
        assert_eq!(link.step(), Step::Accounts);

        assert_eq!(
            tap(&mut link, Button::Confirm),
            Some(Wish::Enter(account("sam")))
        );
        assert_eq!(link.refuse(account("sam")), Wish::Code);
        link.show_code("123456".to_owned());

        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert_eq!(link.step(), Step::Accounts);
        // Its password is not tried twice.
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
        tap(&mut link, Button::Back);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert_eq!(link.step(), Step::Servers);
        tap(&mut link, Button::Confirm);
        link.show_accounts(vec![account("sam")]);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
        tap(&mut link, Button::Back);
        tap(&mut link, Button::Back);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Leave));
    }

    #[test]
    fn an_account_that_is_not_shown_enters_with_a_code() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        tap(&mut link, Button::Confirm);
        link.show_accounts(vec![account("sam")]);
        tap(&mut link, Button::Down);
        tap(&mut link, Button::Down);
        assert_eq!(link.row(), 1);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
        // Back on the line that led there.
        tap(&mut link, Button::Back);
        assert_eq!(link.row(), 1);
    }

    #[test]
    fn a_server_that_shows_no_account_asks_for_a_code() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        tap(&mut link, Button::Confirm);
        assert_eq!(link.show_accounts(Vec::new()), Some(Wish::Code));
        assert_eq!(link.step(), Step::Code);
        tap(&mut link, Button::Back);
        assert_eq!(link.step(), Step::Servers);
    }

    #[test]
    fn someone_else_is_invited_and_the_viewer_can_leave_at_once() {
        let invitation = || Link::invitation("sam", Arrangement::Qwerty);
        let mut link = invitation();
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Leave));

        let sam = ListedAccount {
            id: "sam".to_owned(),
            ..account("Sam")
        };
        let mut link = invitation();
        assert_eq!(link.show_accounts(vec![sam.clone(), account("Kim")]), None);
        assert_eq!(link.accounts(), [account("Kim")]);
        assert_eq!(
            tap(&mut link, Button::Confirm),
            Some(Wish::Enter(account("Kim")))
        );
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Leave));

        let mut link = invitation();
        assert_eq!(link.show_accounts(vec![sam]), Some(Wish::Code));
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Leave));
    }

    #[test]
    fn a_choice_is_taken_back_while_the_server_is_silent() {
        let mut link = Link::again(false, Arrangement::Qwerty);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert!(!link.waiting());
        assert_eq!(link.step(), Step::Servers);
    }

    #[test]
    fn a_server_found_again_keeps_its_place() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        let moved = Found {
            address: "http://new:8096".to_owned(),
            ..found("nas")
        };
        link.show_servers(vec![found("attic"), moved.clone()]);
        assert_eq!(link.servers(), [moved, found("attic")]);
    }

    #[test]
    fn a_failure_is_shown_until_the_next_try() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        tap(&mut link, Button::Confirm);
        link.fail(Trouble::Unreachable);
        assert_eq!(link.trouble(), Some(Trouble::Unreachable));
        assert!(tap(&mut link, Button::Confirm).is_some());
        assert_eq!(link.trouble(), None);

        link.ask_code(None);
        link.fail(Trouble::Unreachable);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
        // Another code would not be given either.
        link.fail(Trouble::NoCodes);
        tap(&mut link, Button::Down);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
    }

    #[test]
    fn a_server_that_is_not_found_is_reached_by_its_address() {
        let mut link = new();
        assert_eq!(tap(&mut link, Button::Confirm), None);
        assert_eq!(link.step(), Step::Address);
        // Nothing is typed yet.
        assert_eq!(tap(&mut link, Button::Menu), Some(Wish::Nudge(None)));
        assert_eq!(
            type_text(&mut link, "nas:80"),
            Some(Wish::Reach("nas:80".to_owned()))
        );
        // Only the button that goes back does something until it answers.
        assert_eq!(tap(&mut link, Button::Context), None);
        link.fail(Trouble::NoServer);
        assert_eq!(link.trouble(), Some(Trouble::NoServer));
        tap(&mut link, Button::Context);
        assert_eq!(link.trouble(), None);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert_eq!(link.step(), Step::Servers);
        // What was typed is still there.
        tap(&mut link, Button::Confirm);
        assert_eq!(
            type_text(&mut link, "1"),
            Some(Wish::Reach("nas:81".to_owned()))
        );
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert_eq!(link.step(), Step::Address);
    }

    #[test]
    fn a_password_is_typed_instead_of_a_code() {
        let signs_in = |name: &str| {
            Some(Wish::SignIn(Credentials {
                name: name.to_owned(),
                password: "Secret 1".to_owned(),
            }))
        };
        let mut link = new();
        link.show_accounts(vec![account("sam")]);
        link.refuse(account("sam"));
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Stop));
        assert_eq!(link.step(), Step::Password);
        assert_eq!(type_text(&mut link, "Secret 1"), signs_in("sam"));
        link.fail(Trouble::WrongPassword);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Code));

        // An account that the server hides also needs its name.
        tap(&mut link, Button::Back);
        tap(&mut link, Button::Down);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
        tap(&mut link, Button::Confirm);
        assert_eq!(link.step(), Step::Name);
        assert_eq!(type_text(&mut link, "kim"), None);
        assert_eq!(link.step(), Step::Password);
        tap(&mut link, Button::Back);
        assert_eq!(type_text(&mut link, "a"), None);
        assert_eq!(type_text(&mut link, "Secret 1"), signs_in("kima"));
    }

    #[test]
    fn a_button_held_since_the_page_before_types_nothing() {
        let press = |link: &mut Link, button| link.press(Device::Keyboard, button, Duration::ZERO);
        let mut link = new();
        press(&mut link, Button::Confirm);
        assert_eq!(link.step(), Step::Address);
        link.release(Device::Keyboard, Button::Confirm, Duration::ZERO);
        assert!(link.entry().is_some_and(TextEntry::is_empty));
        assert_eq!(link.next_tick(), None);
        // It does not silence the page after either.
        press(&mut link, Button::Back);
        press(&mut link, Button::Confirm);
        assert_eq!(link.step(), Step::Address);
    }

    #[test]
    fn the_focus_goes_to_the_first_server_found() {
        let mut link = new();
        link.show_servers(vec![found("nas")]);
        assert_eq!(link.row(), 0);
        tap(&mut link, Button::Down);
        link.show_servers(vec![found("attic")]);
        assert_eq!(link.row(), 2);
    }

    #[test]
    fn a_password_is_hidden_while_the_server_is_silent() {
        let mut link = new();
        link.refuse(account("sam"));
        tap(&mut link, Button::Confirm);
        // It is known to have one.
        assert_eq!(tap(&mut link, Button::Menu), Some(Wish::Nudge(None)));
        assert!(type_text(&mut link, "ab").is_some());
        let shown = |link: &Link| link.entry().map(TextEntry::text);
        assert_eq!(shown(&link).as_deref(), Some("•b"));
        let tick = link.next_tick().unwrap_or_default();
        link.type_in(Input::Tick, tick);
        assert_eq!(shown(&link).as_deref(), Some("••"));
        assert_eq!(link.next_tick(), None);

        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert!(type_text(&mut link, "c").is_some());
        link.end();
        assert!(link.entry().is_none());
    }

    #[test]
    fn presses_at_random_never_trap_the_viewer() {
        let mut link = new();
        let mut state = 1_u32;
        let mut now = Duration::ZERO;
        for _ in 0..20_000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let draw = (state >> 16) as usize;
            now += Duration::from_millis(draw as u64 % 700);
            let button = keyboard::BUTTONS[draw % keyboard::BUTTONS.len()];
            let device = Device::Controller(draw % 2);
            let wish = if draw.is_multiple_of(3) {
                link.release(device, button, now)
            } else {
                link.press(device, button, now)
            };
            if link.next_tick().is_some_and(|tick| tick <= now) {
                link.type_in(Input::Tick, now);
            }
            match wish {
                Some(Wish::Open(_) | Wish::Reach(_)) if draw.is_multiple_of(5) => {
                    link.show_accounts(vec![account("sam"); draw % 3]);
                }
                Some(Wish::Enter(account)) => {
                    link.refuse(account);
                }
                Some(_) if link.waiting() && draw.is_multiple_of(7) => {
                    link.fail(Trouble::Unreachable);
                }
                _ => {}
            }
            if draw.is_multiple_of(997) {
                link.show_servers(vec![found(&(draw % 5).to_string())]);
            }
            let types = matches!(link.step(), Step::Address | Step::Name | Step::Password);
            assert_eq!(link.entry().is_some(), types);
            assert!(types || link.row() < link.row_count());
        }
        for button in keyboard::BUTTONS {
            for device in [0, 1].map(Device::Controller) {
                link.release(device, *button, now);
            }
        }
        let leaves = (0..10).any(|_| tap(&mut link, Button::Back) == Some(Wish::Leave));
        assert!(leaves);
    }
}
