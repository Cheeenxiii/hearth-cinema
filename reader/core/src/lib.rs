//! What Hearth Reader does, whatever shows it: the books, where they come from, and
//! what the reader does with them.

pub mod archive;
pub mod backed;
pub mod copier;
pub mod copies;
pub mod drive;
pub mod files;
pub mod gallery;
pub mod marks;
pub mod memo;
pub mod naming;
pub mod novel;
pub mod picture;
pub mod reading;
pub mod retry;
pub mod room;
pub mod server;
pub mod session;
pub mod shelf;
pub mod shelves;
pub mod spread;
pub mod state;
pub mod worker;

/// That of Hearth Reader, which the servers are told.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
