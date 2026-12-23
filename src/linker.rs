//! The state of the `Linker` QObject: what `crate::link` asks for, done on the
//! network.

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use hearth_controller::Change;
use hearth_controller::buttons::{Button, Device};
use tracing::{error, warn};
use uuid::Uuid;

use crate::account::Account;
use crate::bridge::browser::ffi::Browser;
use crate::bridge::described::number;
use crate::bridge::linker::ffi::{Linker, Step as ViewStep, Trouble as ViewTrouble};
use crate::jellyfin::{self, Error, Found, Server, Session, Trial, find};
use crate::link::{Link, Step, Trouble, Wish};

/// How long the servers of the network have to answer. They are asked again
/// after that.
const LOOK_FOR: Duration = Duration::from_secs(2);
/// Between two questions about a code.
const CODE_PERIOD: Duration = Duration::from_secs(2);

/// Boxed, or the state could not be changed once pinned.
type BrowserThread = Box<CxxQtThread<Browser>>;

pub struct LinkerRust {
    link: Link,
    /// Who waits for the account, while there is one to link.
    browser: Option<BrowserThread>,
    /// Names this installation to the servers.
    device: String,
    /// The one that the viewer chose.
    server: Option<Server>,
    looking: bool,
    /// Counts what was asked for: the answer to an earlier one is out of date.
    asked: Arc<AtomicU64>,
    started: Instant,
}

impl Default for LinkerRust {
    fn default() -> Self {
        Self {
            link: Link::default(),
            browser: None,
            device: Uuid::new_v4().to_string(),
            server: None,
            looking: false,
            asked: Arc::default(),
            started: Instant::now(),
        }
    }
}

/// Something asked for, until something else is.
#[derive(Clone)]
struct Errand {
    number: u64,
    last: Arc<AtomicU64>,
}

impl Errand {
    fn is_current(&self) -> bool {
        self.last.load(Ordering::Relaxed) == self.number
    }
}

impl Linker {
    pub fn step(&self) -> ViewStep {
        match self.rust().link.step() {
            Step::Servers => ViewStep::Servers,
            Step::Accounts => ViewStep::Accounts,
            Step::Code => ViewStep::Code,
        }
    }

    pub fn row(&self) -> i32 {
        number(self.rust().link.row())
    }

    pub fn looked(&self) -> bool {
        self.rust().link.looked()
    }

    pub fn waiting(&self) -> bool {
        self.rust().link.waiting()
    }

    pub fn code(&self) -> QString {
        self.rust().link.code().unwrap_or_default().into()
    }

    pub fn trouble(&self) -> ViewTrouble {
        match self.rust().link.trouble() {
            None => ViewTrouble::NoTrouble,
            Some(Trouble::Unreachable) => ViewTrouble::Unreachable,
            Some(Trouble::Untrusted) => ViewTrouble::Untrusted,
            Some(Trouble::Starting) => ViewTrouble::Starting,
            Some(Trouble::Forbidden) => ViewTrouble::Forbidden,
            Some(Trouble::NoCodes) => ViewTrouble::NoCodes,
            Some(Trouble::Failed) => ViewTrouble::Failed,
        }
    }

    pub fn names(&self) -> QStringList {
        let link = &self.rust().link;
        let names: Vec<_> = match link.step() {
            Step::Servers => link.servers().iter().map(|it| it.name.as_str()).collect(),
            Step::Accounts => {
                let shown = link.accounts().iter().map(|it| it.name.as_str());
                shown.chain([""]).collect()
            }
            Step::Code => Vec::new(),
        };
        let mut list = QStringList::default();
        for name in names {
            list.append(name.into());
        }
        list
    }

    pub fn returns(&self) -> bool {
        self.rust().link.returns()
    }

    /// Links another account for this browser, unless the viewer changes their
    /// mind. `known` is the server of the one they have, if any.
    pub fn change(mut self: Pin<&mut Self>, browser: BrowserThread, known: Option<&Server>) {
        let mut state = self.as_mut().rust_mut();
        state.browser = Some(browser);
        if let Some(known) = known {
            known.device().clone_into(&mut state.device);
        }
        state.link = Link::new(true);
        self.follow();
    }

    /// Links the application for this browser. A server that is known opens at
    /// once. `returns` tells whether the viewer can do without.
    pub fn begin(
        mut self: Pin<&mut Self>,
        browser: BrowserThread,
        known: Option<Server>,
        returns: bool,
    ) {
        let mut state = self.as_mut().rust_mut();
        state.browser = Some(browser);
        state.link = Link::new(returns);
        if let Some(server) = known {
            state.device = server.device().to_owned();
            state.link = Link::again(returns);
            self.as_mut().open(move || Ok(server));
        }
        self.follow();
    }

    /// A drive answers the question too: the viewer can leave it, and does when
    /// they had chosen nothing yet.
    pub fn let_return(mut self: Pin<&mut Self>) {
        let link = &mut self.as_mut().rust_mut().link;
        let is_answered = !link.returns() && link.step() == Step::Servers;
        link.let_return();
        if is_answered {
            self.as_mut().do_as(Wish::Leave);
        }
        self.follow();
    }

    /// Nobody waits for an account any more.
    fn stop(mut self: Pin<&mut Self>) {
        self.as_mut().errand();
        self.rust_mut().browser = None;
    }

    pub fn handle(mut self: Pin<&mut Self>, device: Device, change: Change) {
        if change == Change::Pressed(Button::Confirm) {
            self.as_mut().confirmed();
        }
        let now = self.rust().started.elapsed();
        let link = &mut self.as_mut().rust_mut().link;
        let wish = match change {
            Change::Pressed(button) => link.press(device, button, now),
            Change::Released(button) => link.release(device, button, now),
        };
        if let Some(wish) = wish {
            self.as_mut().do_as(wish);
        }
        self.follow();
    }

    fn do_as(mut self: Pin<&mut Self>, wish: Wish) {
        match wish {
            Wish::Open(Found { address, .. }) => {
                let device = self.rust().device.clone();
                self.open(move || Server::at(&address, &device));
            }
            Wish::Enter(account) => self.enter(account),
            Wish::Code => self.show_codes(),
            Wish::Stop => {
                self.as_mut().errand();
            }
            Wish::Leave => {
                let returns = self.returns();
                self.tell(move |browser| browser.stop_linking(returns));
                self.stop();
            }
        }
    }

    /// Shows what changed, and looks for servers while they are on the screen.
    fn follow(mut self: Pin<&mut Self>) {
        self.as_mut().changed();
        let mut state = self.as_mut().rust_mut();
        if state.browser.is_none() || state.looking || state.link.step() != Step::Servers {
            return;
        }
        state.looking = true;
        let view = self.qt_thread();
        thread::spawn(move || {
            let found = find(LOOK_FOR).unwrap_or_else(|error| {
                warn!(%error, "cannot look for servers");
                // The network may come back.
                thread::sleep(LOOK_FOR);
                Vec::new()
            });
            // Nothing to show once the window has closed.
            let _ = view.queue(move |mut linker| {
                let mut state = linker.as_mut().rust_mut();
                state.looking = false;
                state.link.show_servers(found);
                linker.follow();
            });
        });
    }

    fn errand(mut self: Pin<&mut Self>) -> Errand {
        let last = Arc::clone(&self.as_mut().rust_mut().asked);
        let number = last.fetch_add(1, Ordering::Relaxed) + 1;
        Errand { number, last }
    }

    /// Reads the accounts of a server.
    fn open(
        mut self: Pin<&mut Self>,
        reach: impl FnOnce() -> jellyfin::Result<Server> + Send + 'static,
    ) {
        let errand = self.as_mut().errand();
        let view = self.qt_thread();
        thread::spawn(move || {
            let opened = reach().and_then(|server| Ok((server.accounts()?, server)));
            report(&view, errand, move |mut linker| match opened {
                Ok((accounts, server)) => {
                    let mut state = linker.as_mut().rust_mut();
                    state.server = Some(server);
                    if let Some(wish) = state.link.show_accounts(accounts) {
                        linker.do_as(wish);
                    }
                }
                Err(error) => linker.fail(&error),
            });
        });
    }

    /// The server does not tell whether an account has a password.
    fn enter(mut self: Pin<&mut Self>, account: jellyfin::Account) {
        let Some(server) = self.rust().server.clone() else {
            return;
        };
        let errand = self.as_mut().errand();
        let view = self.qt_thread();
        thread::spawn(move || {
            let signed_in = server.sign_in(&account.name, "");
            report(&view, errand, move |mut linker| match signed_in {
                Ok(session) => linker.finish(&server, session),
                Err(Error::Refused) => {
                    let wish = linker.as_mut().rust_mut().link.refuse(account);
                    linker.do_as(wish);
                }
                Err(error) => linker.fail(&error),
            });
        });
    }

    /// Shows a code until it is typed, and another each time one expires.
    fn show_codes(mut self: Pin<&mut Self>) {
        let Some(server) = self.rust().server.clone() else {
            return;
        };
        let errand = self.as_mut().errand();
        let view = self.qt_thread();
        thread::spawn(move || {
            let ended = type_codes(&server, &errand, &view);
            report(&view, errand, move |linker| match ended {
                Ok(Some(session)) => linker.finish(&server, session),
                Ok(None) => linker.give_up(Trouble::NoCodes),
                Err(error) => linker.fail(&error),
            });
        });
    }

    fn fail(self: Pin<&mut Self>, error: &Error) {
        error!(%error, "the server cannot be linked");
        self.give_up(Trouble::from(error));
    }

    fn give_up(mut self: Pin<&mut Self>, trouble: Trouble) {
        self.as_mut().rust_mut().link.fail(trouble);
    }

    fn finish(self: Pin<&mut Self>, server: &Server, session: Session) {
        let account = Account::new(server, session);
        self.tell(move |browser| browser.enter(account));
    }

    fn tell(&self, what: impl FnOnce(Pin<&mut Browser>) + Send + 'static) {
        if let Some(browser) = &self.rust().browser {
            // It lasts as long as the window.
            let _ = browser.queue(what);
        }
    }
}

/// Gives the answer to an errand to the linker, unless it is out of date.
fn report(
    view: &CxxQtThread<Linker>,
    errand: Errand,
    answer: impl FnOnce(Pin<&mut Linker>) + Send + 'static,
) {
    // Nothing to show once the window has closed.
    let _ = view.queue(move |mut linker| {
        if errand.is_current() {
            answer(linker.as_mut());
            linker.follow();
        }
    });
}

/// Waits for the viewer who types a code. `None` when the server takes none, or
/// when the errand is over.
fn type_codes(
    server: &Server,
    errand: &Errand,
    view: &CxxQtThread<Linker>,
) -> jellyfin::Result<Option<Session>> {
    if !server.takes_codes()? {
        return Ok(None);
    }
    while errand.is_current() {
        let code = server.new_code()?;
        let shown = code.code.clone();
        report(view, errand.clone(), move |mut linker| {
            linker.as_mut().rust_mut().link.show_code(shown);
        });
        while errand.is_current() {
            thread::sleep(CODE_PERIOD);
            match server.sign_in_with(&code) {
                Ok(Trial::SignedIn(session)) => return Ok(Some(session)),
                Ok(Trial::Expired) => break,
                // The code is still good once the server is back.
                Ok(Trial::Waiting) | Err(Error::Unreachable(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(None)
}
