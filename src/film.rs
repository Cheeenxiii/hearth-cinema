//! The film being played: libmpv decodes it, plays its sound and draws it in
//! the window's video surface (`cpp/video_surface.h`).

use std::sync::Arc;
use std::thread::{self, JoinHandle};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{EndFileReason, Format, Mpv, mpv_end_file_reason};
use tracing::{error, warn};

use crate::playback::Order;
use crate::title;

const POSITION: &str = "time-pos";
const LENGTH: &str = "duration";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("libmpv: {0}")]
    Mpv(#[from] libmpv2::Error),
    #[error("the path of the film is not UTF-8")]
    Path,
    #[error("cannot start the thread that follows the film: {0}")]
    Thread(#[from] std::io::Error),
}

/// What happens to the film.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Opened(Opened),
    /// The film is this long, in seconds, as far as is known now.
    Lasts(f64),
    /// The picture at this position, in seconds, is shown.
    Reached(f64),
    /// The film shows its first picture, or the one where it was last sent.
    Arrived,
    Ended,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub title: String,
    /// Whether it can go to another place.
    pub seekable: bool,
    /// Where each scene starts, in order.
    pub scenes: Vec<f64>,
}

pub struct Film {
    mpv: Arc<Mpv>,
    /// Follows the film, once there is one.
    follower: Option<JoinHandle<()>>,
}

impl Film {
    pub fn new() -> Result<Self, Error> {
        let mpv = Mpv::with_initializer(|options| {
            options.set_option("vo", "libmpv")?;
            options.set_option("hwdec", "auto-safe")?;
            options.set_option("load-scripts", false)?;
            // It would hand the address to another program.
            options.set_option("ytdl", false)?;
            options.set_option("tls-verify", true)?;
            options.set_option("osd-level", 0_i64)?;
            options.set_option("sid", "no")
        })?;
        mpv.disable_deprecated_events()?;
        for property in [POSITION, LENGTH] {
            mpv.observe_property(property, Format::Double, 0)?;
        }
        Ok(Self {
            mpv: Arc::new(mpv),
            follower: None,
        })
    }

    /// The libmpv client, for the surface that draws the film.
    pub fn client(&self) -> *mut libmpv2_sys::mpv_handle {
        self.mpv.ctx.as_ptr()
    }

    /// Calls `report` with all that happens to the films, from another thread.
    pub fn follow(&mut self, report: impl Fn(Report) + Send + 'static) -> Result<(), Error> {
        let mpv = Arc::clone(&self.mpv);
        self.follower = Some(
            thread::Builder::new()
                .name("film".into())
                .spawn(move || follow(&mpv, report))?,
        );
        Ok(())
    }

    /// Plays the film at a path or an address from `position`.
    pub fn open(&self, location: &str, position: f64) -> Result<(), Error> {
        self.mpv.set_property("start", position.to_string())?;
        self.mpv.set_property("pause", false)?;
        self.mpv.command("loadfile", &[location])?;
        Ok(())
    }

    /// Does what the playback asks.
    pub fn obey(&self, order: Order) -> Result<(), Error> {
        match order {
            Order::Play => self.mpv.set_property("pause", false)?,
            Order::Pause => self.mpv.set_property("pause", true)?,
            Order::Seek(position) => self
                .mpv
                .command("seek", &[&position.to_string(), "absolute+exact"])?,
            Order::Leave => self.mpv.command("stop", &[])?,
        }
        Ok(())
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        // Ends the thread that follows the film.
        if let Err(error) = self.mpv.command("quit", &[]) {
            warn!(%error, "the film did not close");
            return;
        }
        if self
            .follower
            .take()
            .is_some_and(|thread| thread.join().is_err())
        {
            warn!("the thread that follows the film failed");
        }
    }
}

fn follow(mpv: &Mpv, report: impl Fn(Report)) {
    loop {
        match mpv.wait_event(-1.0) {
            Some(Ok(Event::Shutdown)) => break,
            Some(Ok(Event::FileLoaded)) => report(Report::Opened(describe(mpv))),
            Some(Ok(Event::PropertyChange {
                name: POSITION,
                change: PropertyData::Double(position),
                ..
            })) => report(Report::Reached(position)),
            Some(Ok(Event::PropertyChange {
                name: LENGTH,
                change: PropertyData::Double(length),
                ..
            })) => report(Report::Lasts(length)),
            // libmpv tells it even when it found no picture to show; the film
            // has no position then.
            Some(Ok(Event::PlaybackRestart)) if mpv.get_property::<f64>(POSITION).is_ok() => {
                report(Report::Arrived);
            }
            Some(Ok(Event::EndFile(reason))) if is_end(reason) => report(Report::Ended),
            Some(Err(error)) => {
                error!(%error, "the film cannot be played");
                report(Report::Failed);
            }
            _ => {}
        }
    }
}

fn is_end(reason: EndFileReason) -> bool {
    reason == mpv_end_file_reason::Eof
}

/// What a film does not tell is left out: it plays all the same.
fn describe(mpv: &Mpv) -> Opened {
    let written: Option<String> = mpv.get_property("metadata/by-key/title").ok();
    let name: String = mpv.get_property("filename/no-ext").unwrap_or_default();
    let scenes: i64 = mpv.get_property("chapter-list/count").unwrap_or_default();
    Opened {
        title: title::of_file(written.as_deref(), &name),
        seekable: mpv.get_property("seekable").unwrap_or_default(),
        scenes: (0..scenes)
            .map(|scene| mpv.get_property(&format!("chapter-list/{scene}/time")))
            .collect::<Result<_, _>>()
            .unwrap_or_default(),
    }
}
