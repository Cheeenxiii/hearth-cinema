//! The covers of the servers, kept on the device once they are read, so that they
//! are there at once, and without the server. Each account has its own, which go
//! with it.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::Duration;

use tracing::warn;
use uuid::Uuid;

use crate::files;
use crate::pictures::{self, Fate};

/// What the covers of an application take at most, in bytes.
pub const MOST: u64 = 128 << 20;
/// In bytes: what is left free on the device, for all that the system writes.
const RESERVE: u64 = 1 << 29;
/// A cover that was read longer ago may have changed on its server.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// What a server has now of a cover; `None` when it has none.
type Fetch = Box<dyn FnOnce() -> Result<Option<Vec<u8>>, ()> + Send>;

pub struct Covers {
    directory: PathBuf,
    most: u64,
    disk: Mutex<Disk>,
}

#[derive(Default)]
struct Disk {
    /// The bytes written since the directory was last trimmed.
    written: u64,
    /// The accounts whose covers were removed: a late answer of their server is
    /// not kept.
    gone: HashSet<String>,
}

/// The covers of an account.
pub struct AccountCovers {
    covers: Arc<Covers>,
    account: String,
    renewal: Mutex<Renewal>,
}

/// The old covers that the server is asked for again, one after the other, on a
/// thread of each account: a server that does not answer holds no other back.
#[derive(Default)]
struct Renewal {
    /// Those that were asked since the application started, or since the server
    /// last failed to answer.
    asked: HashSet<PathBuf>,
    /// `None` until the first.
    jobs: Option<Sender<(PathBuf, Fetch)>>,
}

impl Covers {
    /// Keeps them in this directory, which holds nothing else.
    pub fn open(directory: PathBuf, most: u64) -> io::Result<Arc<Self>> {
        fs::create_dir_all(&directory)?;
        pictures::clear_unfinished(&directory)?;
        trim(most, &directory)?;
        Ok(Arc::new(Self {
            directory,
            most,
            disk: Mutex::default(),
        }))
    }

    /// Those of the account that has this name, which tells it from any other.
    pub fn of(self: &Arc<Self>, owner: &str) -> Arc<AccountCovers> {
        let account = short(owner);
        self.disk().gone.remove(&account);
        Arc::new(AccountCovers {
            covers: Arc::clone(self),
            account,
            renewal: Mutex::default(),
        })
    }

    /// Removes those of an account.
    pub fn remove(&self, owner: &str) -> io::Result<()> {
        let account = short(owner);
        let mut disk = self.disk();
        let removed = self.retain(|of| of != account);
        disk.gone.insert(account);
        removed
    }

    /// Removes those of all the accounts but these.
    pub fn remove_others(&self, owners: &[&str]) -> io::Result<()> {
        let kept: HashSet<String> = owners.iter().map(|owner| short(owner)).collect();
        let _disk = self.disk();
        self.retain(|of| kept.contains(of))
    }

    fn retain(&self, stays: impl Fn(&str) -> bool) -> io::Result<()> {
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let account = name.to_str().and_then(|name| name.split_once('-'));
            if account.is_some_and(|(account, _)| !stays(account)) {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn disk(&self) -> MutexGuard<'_, Disk> {
        self.disk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a cover, unless it is no picture or too little room is left.
    fn keep(&self, account: &str, file: &Path, cover: &[u8]) -> io::Result<()> {
        let length = cover.len() as u64;
        if !is_picture(cover) || length > self.most / 8 {
            return Ok(());
        }
        if fs4::available_space(&self.directory)? < length + RESERVE {
            return Ok(());
        }
        // Written before the lock, which a removal waits for.
        let written = files::copy(&self.directory, &mut &*cover)?;
        let mut disk = self.disk();
        if disk.gone.contains(account) {
            return Ok(());
        }
        written.persist(file)?;
        disk.written += length;
        if disk.written > self.most / 8 {
            disk.written = 0;
            trim(self.most, &self.directory)?;
        }
        Ok(())
    }
}

impl AccountCovers {
    /// The cover that has this name: the one that is kept, or else what `fetch`
    /// gives, which is then kept. An old one is given as it is, and fetched again
    /// behind, for the next time.
    pub fn get<E>(
        self: &Arc<Self>,
        name: &str,
        fetch: impl FnOnce() -> Result<Option<Vec<u8>>, E> + Send + 'static,
    ) -> Result<Option<Vec<u8>>, E> {
        let file = self.file(name);
        if let Ok(cover) = fs::read(&file) {
            if is_old(&file) {
                let fetch = Box::new(move || fetch().map_err(drop));
                if let Err(error) = self.renew(file, fetch) {
                    warn!(%error, "an old cover stays");
                }
            }
            return Ok(Some(cover));
        }
        let cover = fetch()?;
        if let Some(cover) = &cover {
            self.keep(&file, cover);
        }
        Ok(cover)
    }

    /// The names come from a server, and could lead out of the directory, or be
    /// too long for it.
    fn file(&self, name: &str) -> PathBuf {
        let name = format!("{}-{}", self.account, short(name));
        self.covers.directory.join(name)
    }

    fn keep(&self, file: &Path, cover: &[u8]) {
        if let Err(error) = self.covers.keep(&self.account, file, cover) {
            warn!(%error, "a cover is not kept");
        }
    }

    fn renew(self: &Arc<Self>, file: PathBuf, fetch: Fetch) -> io::Result<()> {
        let mut renewal = self.renewal();
        if !renewal.asked.insert(file.clone()) {
            return Ok(());
        }
        let jobs = match &renewal.jobs {
            Some(jobs) => jobs,
            None => {
                let (jobs, asked) = mpsc::channel();
                let account = Arc::downgrade(self);
                thread::Builder::new()
                    .name("covers".to_owned())
                    .spawn(move || renew_all(&account, &asked))?;
                renewal.jobs.insert(jobs)
            }
        };
        // Its thread only ends with the account.
        let _ = jobs.send((file, fetch));
        Ok(())
    }

    fn renewal(&self) -> MutexGuard<'_, Renewal> {
        self.renewal.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ends with the account: nothing more is asked in its name then.
fn renew_all(account: &Weak<AccountCovers>, jobs: &Receiver<(PathBuf, Fetch)>) {
    for (file, fetch) in jobs {
        let Some(account) = account.upgrade() else {
            return;
        };
        match fetch() {
            Ok(Some(cover)) => account.keep(&file, &cover),
            Ok(None) => {
                if let Err(error) = files::remove(&file) {
                    warn!(%error, "a cover that is gone is still kept");
                }
            }
            // The kept ones stay, and are asked again when they are next shown.
            Err(()) => {
                let mut renewal = account.renewal();
                jobs.try_iter().for_each(drop);
                renewal.asked.clear();
            }
        }
    }
}

/// The same for a name from one run to the next, and without a dash.
fn short(name: &str) -> String {
    let hash = Uuid::new_v5(&Uuid::NAMESPACE_URL, name.as_bytes());
    hash.simple().to_string()
}

fn is_old(file: &Path) -> bool {
    let written = fs::metadata(file).and_then(|about| about.modified());
    // One from the future is old too: the clock was wrong.
    written.is_ok_and(|written| written.elapsed().map_or(true, |age| age > OLD))
}

/// A JPEG, a PNG, a GIF or a WebP, and not what something else than the server
/// may answer in its place.
fn is_picture(content: &[u8]) -> bool {
    let is_webp = content.starts_with(b"RIFF") && content.get(8..12) == Some(b"WEBP");
    let formats: [&[u8]; 3] = [&[0xFF, 0xD8, 0xFF], b"\x89PNG\r\n\x1A\n", b"GIF8"];
    is_webp || formats.iter().any(|format| content.starts_with(format))
}

fn trim(most: u64, directory: &Path) -> io::Result<()> {
    pictures::trim(most, directory, |name: &OsStr| {
        match name.to_string_lossy().contains('-') {
            true => Fate::MayGo,
            // One that is being written.
            false => Fate::Stays,
        }
    })
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::SystemTime;

    use super::*;

    const RED: &[u8] = b"GIF8 red";
    const BLUE: &[u8] = b"GIF8 blue";

    type Failure = &'static str;

    fn given(cover: &'static [u8]) -> impl FnOnce() -> Result<Option<Vec<u8>>, Failure> {
        move || Ok(Some(cover.to_vec()))
    }

    fn away() -> Result<Option<Vec<u8>>, Failure> {
        Err("away")
    }

    #[test]
    fn a_cover_kept_needs_no_server() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let covers = Covers::open(directory.path().to_owned(), MOST)?;
        let mine = covers.of("me@server");
        assert_eq!(mine.get("../a", away), Err("away"));
        assert_eq!(mine.get("../a", given(RED)), Ok(Some(RED.to_vec())));
        assert_eq!(mine.get("../a", away), Ok(Some(RED.to_vec())));
        // It is not that of another account.
        assert_eq!(covers.of("you@server").get("../a", away), Err("away"));
        // It stays from one run to the next.
        let covers = Covers::open(directory.path().to_owned(), MOST)?;
        assert_eq!(
            covers.of("me@server").get("../a", away),
            Ok(Some(RED.to_vec()))
        );
        Ok(())
    }

    #[test]
    fn what_is_no_picture_is_not_kept() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let covers = Covers::open(directory.path().to_owned(), MOST)?.of("me");
        assert_eq!(
            covers.get("a", given(b"<html>")),
            Ok(Some(b"<html>".to_vec()))
        );
        assert_eq!(covers.get("a", away), Err("away"));
        Ok(())
    }

    /// Makes the cover old, asks for it, and gives what is kept once the server
    /// has answered.
    fn renew(
        covers: &Arc<AccountCovers>,
        answer: Result<Option<Vec<u8>>, Failure>,
    ) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
        let file = File::options().write(true).open(covers.file("a"))?;
        file.set_modified(SystemTime::now() - OLD - OLD)?;
        assert_eq!(covers.get("a", || answer), Ok(Some(RED.to_vec())));
        // The thread has finished with one job when it takes the next.
        for name in ["b", "c"] {
            let (asked, told) = mpsc::channel();
            let fetch = move || {
                let _ = asked.send(());
                Ok(None)
            };
            covers.renew(covers.file(name), Box::new(fetch))?;
            told.recv_timeout(Duration::from_secs(10))?;
            covers.renewal().asked.clear();
        }
        Ok(fs::read(covers.file("a")).ok())
    }

    #[test]
    fn an_old_cover_is_shown_and_then_renewed() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let covers = Covers::open(directory.path().to_owned(), MOST)?.of("me");
        covers.get("a", given(RED))?;
        assert_eq!(
            renew(&covers, Ok(Some(BLUE.to_vec())))?,
            Some(BLUE.to_vec())
        );
        covers.get("a", away)?;
        files::replace(&covers.file("a"), RED)?;
        // The server does not have it any more.
        assert_eq!(renew(&covers, Ok(None))?, None);
        Ok(())
    }

    #[test]
    fn the_covers_of_an_account_go_with_it() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let covers = Covers::open(directory.path().to_owned(), MOST)?;
        let (mine, yours) = (covers.of("me"), covers.of("you"));
        mine.get("a", given(RED))?;
        yours.get("a", given(BLUE))?;
        covers.remove("me")?;
        // A late answer is not kept.
        mine.get("b", given(RED))?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        covers.remove_others(&[])?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 0);
        // Until it is linked again.
        covers.of("me").get("a", given(RED))?;
        assert_eq!(fs::read_dir(directory.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn they_take_no_more_than_their_room() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let covers = Covers::open(directory.path().to_owned(), 80)?.of("me");
        for number in 0..20 {
            covers.get(&number.to_string(), given(RED))?;
        }
        let mut total = 0;
        for entry in fs::read_dir(directory.path())? {
            total += entry?.metadata()?.len();
        }
        assert!(total <= 80 + 10, "{total}");
        Ok(())
    }
}
