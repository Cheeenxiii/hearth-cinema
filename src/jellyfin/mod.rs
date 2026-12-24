//! What a Jellyfin server knows, in the application's own words. Nothing else
//! asks the server for them, nor reads its vocabulary.

mod answers;
mod channels;
mod copying;
mod library;
mod people;
mod pictures;
mod playing;
mod sheets;
mod viewer;

use hearth_kit::jellyfin::account::Account;
use hearth_kit::jellyfin::{self, Application};

pub use channels::OpenChannel;
pub use copying::Part;
pub use hearth_kit::jellyfin::{Error, Result, Session};
pub use people::TITLES_PER_REQUEST;
pub use playing::Moment;

pub const APPLICATION: Application = Application {
    name: "Hearth Cinema",
    version: env!("CARGO_PKG_VERSION"),
};

/// A server that has films. Its calls block.
#[derive(Debug, Clone)]
pub struct Server {
    common: jellyfin::Server,
}

impl Server {
    /// As [`jellyfin::Server::new`].
    pub fn new(address: &str, device: &str) -> Self {
        Self {
            common: jellyfin::Server::new(APPLICATION, address, device),
        }
    }

    /// That of an account.
    pub fn of(account: &Account) -> Self {
        Self {
            common: account.server(APPLICATION),
        }
    }
}
