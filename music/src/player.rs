//! What makes the sound: libmpv decodes the songs, and goes from one to the next
//! without a gap.

mod events;

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use libmpv2::{Mpv, mpv_error};
use tracing::{error, warn};

use crate::playback::{Order, Ticket};
use events::{Entry, Event};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("libmpv: {0}")]
    Mpv(#[from] libmpv2::Error),
    #[error("cannot start the thread that follows the music: {0}")]
    Thread(#[from] io::Error),
}

/// What happens to the songs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Report {
    Started(Ticket),
    /// In seconds.
    Reached(Ticket, f64),
    /// It does not play: the player goes on with the next one.
    Failed(Ticket),
    /// It was the last one.
    Ended(Ticket),
}

/// The tickets of the songs given to libmpv.
type Tickets = Arc<Mutex<HashMap<Entry, Ticket>>>;

pub struct Player {
    mpv: Arc<Mpv>,
    tickets: Tickets,
    follower: Option<JoinHandle<()>>,
}

impl Player {
    /// Calls `report` with all that happens to the songs, from another thread.
    /// `options` are more options of libmpv.
    pub fn new(
        options: &[(&str, &str)],
        report: impl Fn(Report) + Send + 'static,
    ) -> Result<Self, Error> {
        let mpv = Mpv::with_initializer(|mpv| {
            // The covers in the files are not films.
            mpv.set_option("vid", "no")?;
            mpv.set_option("vo", "null")?;
            mpv.set_option("gapless-audio", "weak")?;
            mpv.set_option("prefetch-playlist", true)?;
            // Songs of several albums are as loud as each other.
            mpv.set_option("replaygain", "album")?;
            mpv.set_option("tls-verify", true)?;
            // FFmpeg may not know where this system keeps them.
            if let Some(authorities) = openssl_probe::probe().cert_file {
                mpv.set_option("tls-ca-file", authorities.to_string_lossy().as_ref())?;
            }
            // A libmpv built without scripts has neither.
            for scripts in ["load-scripts", "ytdl"] {
                match mpv.set_option(scripts, false) {
                    Err(libmpv2::Error::Raw(mpv_error::OptionNotFound)) => {}
                    set => set?,
                }
            }
            options
                .iter()
                .try_for_each(|&(name, value)| mpv.set_option(name, value))
        })?;
        mpv.disable_deprecated_events()?;
        events::observe(&mpv)?;
        let mpv = Arc::new(mpv);
        let tickets = Tickets::default();
        let follower = {
            let (mpv, tickets) = (Arc::clone(&mpv), Arc::clone(&tickets));
            thread::Builder::new()
                .name("music".into())
                .spawn(move || follow(&mpv, &tickets, report))?
        };
        Ok(Self {
            mpv,
            tickets,
            follower: Some(follower),
        })
    }

    /// Does what the playback asks, with the paths or the addresses of the songs.
    pub fn obey(&self, order: Order<&str>) -> Result<(), Error> {
        match order {
            Order::Open(location, ticket) => {
                let mut tickets = lock(&self.tickets);
                self.mpv.command("loadfile", &[location, "replace"])?;
                tickets.clear();
                tickets.insert(self.last_entry()?, ticket);
            }
            Order::FollowWith(next) => {
                // Takes out all but the song that plays.
                self.mpv.command("playlist-clear", &[])?;
                if let Some((location, ticket)) = next {
                    let mut tickets = lock(&self.tickets);
                    self.mpv.command("loadfile", &[location, "append"])?;
                    tickets.insert(self.last_entry()?, ticket);
                }
            }
            Order::Play => self.mpv.set_property("pause", false)?,
            Order::Pause => self.mpv.set_property("pause", true)?,
            Order::Seek(position) => self.seek(position)?,
            Order::Stop => self.mpv.command("stop", &[])?,
        }
        Ok(())
    }

    /// Goes to a place in the song, in seconds, unless it has just ended.
    fn seek(&self, position: f64) -> Result<(), Error> {
        let position = position.to_string();
        match self.mpv.command("seek", &[&position, "absolute+exact"]) {
            Err(libmpv2::Error::Raw(mpv_error::Command)) => Ok(()),
            sought => Ok(sought?),
        }
    }

    /// What libmpv calls the song it was given last: nothing else adds any.
    fn last_entry(&self) -> Result<Entry, Error> {
        let count: i64 = self.mpv.get_property("playlist-count")?;
        Ok(self
            .mpv
            .get_property(&format!("playlist/{}/id", count - 1))?)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Ends the thread that follows the songs.
        if let Err(error) = self.mpv.command("quit", &[]) {
            warn!(%error, "the music did not close");
            return;
        }
        let follower = self.follower.take();
        if follower.is_some_and(|thread| thread.join().is_err()) {
            warn!("the thread that follows the music failed");
        }
    }
}

fn lock(tickets: &Tickets) -> MutexGuard<'_, HashMap<Entry, Ticket>> {
    tickets.lock().unwrap_or_else(PoisonError::into_inner)
}

fn follow(mpv: &Mpv, tickets: &Tickets, report: impl Fn(Report)) {
    // Waits for the ticket of a song that has just been given.
    let ticket = |entry| lock(tickets).get(&entry).copied();
    let mut current = None;
    loop {
        let told = match events::next(mpv) {
            Event::Closed => break,
            Event::Started(entry) => {
                current = ticket(entry);
                current.map(Report::Started)
            }
            Event::Failed(entry, error) => {
                error!(%error, "a song does not play");
                ticket(entry).map(Report::Failed)
            }
            // libmpv starts some songs a little before their beginning.
            Event::Reached(position) => current.map(|it| Report::Reached(it, position.max(0.0))),
            Event::Idle => current.take().map(Report::Ended),
            Event::Other => None,
        };
        if let Some(told) = told {
            report(told);
        }
    }
}
