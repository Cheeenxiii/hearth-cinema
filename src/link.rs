//! Where the viewer is while they link the application to the server that has
//! their films: the server, the account, then a code to type on a phone.
//! Nothing here needs a keyboard.

use std::time::Duration;

use hearth_controller::buttons::{Button, Buttons, Device};

use crate::jellyfin::{Account, Error, Found};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Servers,
    Accounts,
    Code,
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
    Failed,
}

impl From<&Error> for Trouble {
    fn from(error: &Error) -> Self {
        match error {
            Error::Unreachable(_) => Self::Unreachable,
            Error::Untrusted(_) => Self::Untrusted,
            Error::Starting => Self::Starting,
            Error::Forbidden => Self::Forbidden,
            Error::Refused | Error::NotJellyfin | Error::Unplayable | Error::Failed(_) => {
                Self::Failed
            }
        }
    }
}

/// What the viewer asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// Read the accounts of this server.
    Open(Found),
    /// Enter with an account that may have no password, or else with a code.
    Enter(Account),
    /// Show a code, and wait until it is typed.
    Code,
    /// Nothing of the above any more.
    Stop,
    /// The viewer keeps the account they have, or has none.
    Leave,
}

#[derive(Debug, Default)]
pub struct Link {
    step: Step,
    /// In the order they were found.
    servers: Vec<Found>,
    /// The network had the time to answer.
    looked: bool,
    accounts: Vec<Account>,
    /// Those that have a password. Some servers close an account after a few
    /// tries without it.
    locked: Vec<Account>,
    /// Where the focus is on each list, or comes back to.
    server: usize,
    account: usize,
    code: Option<String>,
    /// The server is to answer the last choice.
    waiting: bool,
    trouble: Option<Trouble>,
    /// There is something to come back to.
    returns: bool,
    buttons: Buttons,
}

impl Link {
    /// Starts at the servers. `returns` as [`Self::returns`].
    pub fn new(returns: bool) -> Self {
        Self {
            returns,
            ..Self::default()
        }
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
    pub fn again(returns: bool) -> Self {
        Self {
            waiting: true,
            returns,
            ..Self::default()
        }
    }

    pub fn step(&self) -> Step {
        self.step
    }

    pub fn servers(&self) -> &[Found] {
        &self.servers
    }

    pub fn looked(&self) -> bool {
        self.looked
    }

    /// Those that the server shows. A last line stands for any other.
    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    pub fn row(&self) -> usize {
        match self.step {
            Step::Servers => self.server,
            Step::Accounts => self.account,
            Step::Code => 0,
        }
    }

    pub fn row_count(&self) -> usize {
        match self.step {
            Step::Servers => self.servers.len(),
            Step::Accounts => self.accounts.len() + 1,
            Step::Code => 0,
        }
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

    /// Adds the servers that were not known. The focus stays on its own.
    pub fn show_servers(&mut self, found: Vec<Found>) {
        for server in found {
            match self.servers.iter_mut().find(|it| it.id == server.id) {
                Some(known) => *known = server,
                None => self.servers.push(server),
            }
        }
        self.looked = true;
    }

    /// The server gave its accounts. One that shows none asks for a code.
    pub fn show_accounts(&mut self, accounts: Vec<Account>) -> Option<Wish> {
        self.accounts = accounts;
        self.account = 0;
        if self.accounts.is_empty() {
            return Some(self.ask_code());
        }
        self.go(Step::Accounts);
        None
    }

    /// The account cannot be entered without its password.
    pub fn refuse(&mut self, account: Account) -> Wish {
        self.locked.push(account);
        self.ask_code()
    }

    fn ask_code(&mut self) -> Wish {
        self.go(Step::Code);
        self.code = None;
        Wish::Code
    }

    pub fn show_code(&mut self, code: String) {
        self.code = Some(code);
    }

    pub fn fail(&mut self, trouble: Trouble) {
        self.waiting = false;
        self.trouble = Some(trouble);
    }

    pub fn press(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        if self.buttons.press(device, button, now) {
            self.act(button)
        } else {
            None
        }
    }

    pub fn release(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        let acting = self.buttons.release(device, button, now)?;
        self.act(acting)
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
            Step::Code => {}
        }
    }

    fn confirm(&mut self) -> Option<Wish> {
        let wish = match self.step {
            Step::Servers => Wish::Open(self.servers.get(self.server)?.clone()),
            Step::Accounts => match self.accounts.get(self.account) {
                Some(account) if !self.locked.contains(account) => Wish::Enter(account.clone()),
                _ => return Some(self.ask_code()),
            },
            Step::Code => return self.trouble.map(|_| self.ask_code()),
        };
        self.trouble = None;
        self.waiting = true;
        Some(wish)
    }

    fn back(&mut self) -> Wish {
        match self.step {
            // Only the last choice is taken back.
            _ if self.waiting => self.waiting = false,
            Step::Servers => return Wish::Leave,
            Step::Code if !self.accounts.is_empty() => self.go(Step::Accounts),
            Step::Accounts | Step::Code => self.go(Step::Servers),
        }
        Wish::Stop
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.waiting = false;
        self.trouble = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str) -> Found {
        Found {
            id: id.to_owned(),
            name: id.to_uppercase(),
            address: format!("http://{id}:8096"),
        }
    }

    fn account(name: &str) -> Account {
        Account {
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
    fn the_viewer_goes_from_the_server_to_the_code_and_back() {
        let mut link = Link::default();
        assert_eq!(tap(&mut link, Button::Confirm), None);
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
        assert_eq!(tap(&mut link, Button::Confirm), None);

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
        let mut link = Link::default();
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
        let mut link = Link::default();
        link.show_servers(vec![found("nas")]);
        tap(&mut link, Button::Confirm);
        assert_eq!(link.show_accounts(Vec::new()), Some(Wish::Code));
        assert_eq!(link.step(), Step::Code);
        tap(&mut link, Button::Back);
        assert_eq!(link.step(), Step::Servers);
    }

    #[test]
    fn a_choice_is_taken_back_while_the_server_is_silent() {
        let mut link = Link::again(false);
        assert_eq!(tap(&mut link, Button::Back), Some(Wish::Stop));
        assert!(!link.waiting());
        assert_eq!(link.step(), Step::Servers);
    }

    #[test]
    fn a_server_found_again_keeps_its_place() {
        let mut link = Link::default();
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
        let mut link = Link::default();
        link.show_servers(vec![found("nas")]);
        tap(&mut link, Button::Confirm);
        link.fail(Trouble::Unreachable);
        assert_eq!(link.trouble(), Some(Trouble::Unreachable));
        assert!(tap(&mut link, Button::Confirm).is_some());
        assert_eq!(link.trouble(), None);

        link.ask_code();
        link.fail(Trouble::NoCodes);
        assert_eq!(tap(&mut link, Button::Confirm), Some(Wish::Code));
    }
}
