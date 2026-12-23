//! The film being played: libmpv decodes it, plays its sound and draws it in
//! the window's video surface (`cpp/video_surface.h`).

use std::path::Path;
use std::sync::Arc;
use std::thread;

use libmpv2::events::{Event, PropertyData};
use libmpv2::{EndFileReason, Format, Mpv, mpv_end_file_reason};
use tracing::{error, warn};

use crate::playback::Order;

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
    /// The picture at this position, in seconds, is shown.
    Reached(f64),
    /// The film is at the place it was last sent to.
    Arrived,
    Ended,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub title: String,
    pub length: f64,
    /// Where each scene starts, in order.
    pub scenes: Vec<f64>,
}

pub struct Film(Arc<Mpv>);

impl Film {
    pub fn new() -> Result<Self, Error> {
        let mpv = Mpv::with_initializer(|options| {
            options.set_option("vo", "libmpv")?;
            options.set_option("hwdec", "auto-safe")?;
            options.set_option("load-scripts", false)?;
            options.set_option("osd-level", 0_i64)?;
            options.set_option("sid", "no")
        })?;
        mpv.disable_deprecated_events()?;
        mpv.observe_property("time-pos", Format::Double, 0)?;
        Ok(Self(Arc::new(mpv)))
    }

    /// The libmpv client, for the surface that draws the film.
    pub fn client(&self) -> *mut libmpv2_sys::mpv_handle {
        self.0.ctx.as_ptr()
    }

    /// Plays the film at `path`, and calls `report` with all that happens to
    /// it from another thread.
    pub fn open(&self, path: &Path, report: impl Fn(Report) + Send + 'static) -> Result<(), Error> {
        let path = path.to_str().ok_or(Error::Path)?;
        let mpv = Arc::clone(&self.0);
        thread::Builder::new()
            .name("film".into())
            .spawn(move || follow(&mpv, report))?;
        self.0.command("loadfile", &[path])?;
        Ok(())
    }

    /// Does what the playback asks; leaving is up to the window.
    pub fn obey(&self, order: Order) {
        let done = match order {
            Order::Play => self.0.set_property("pause", false),
            Order::Pause => self.0.set_property("pause", true),
            Order::Seek(position) => self
                .0
                .command("seek", &[&position.to_string(), "absolute+exact"]),
            Order::Leave => Ok(()),
        };
        if let Err(error) = done {
            error!(?order, %error, "the film did not obey");
        }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        // Ends the thread that follows the film.
        if let Err(error) = self.0.command("quit", &[]) {
            warn!(%error, "the film did not close");
        }
    }
}

fn follow(mpv: &Mpv, report: impl Fn(Report)) {
    loop {
        match mpv.wait_event(-1.0) {
            Some(Ok(Event::Shutdown)) => break,
            Some(Ok(Event::FileLoaded)) => report(match describe(mpv) {
                Ok(opened) => Report::Opened(opened),
                Err(error) => {
                    error!(%error, "the film has no length");
                    Report::Failed
                }
            }),
            Some(Ok(Event::PropertyChange {
                change: PropertyData::Double(position),
                ..
            })) => report(Report::Reached(position)),
            Some(Ok(Event::PlaybackRestart)) => report(Report::Arrived),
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

fn describe(mpv: &Mpv) -> libmpv2::Result<Opened> {
    let scenes: i64 = mpv.get_property("chapter-list/count")?;
    Ok(Opened {
        title: mpv.get_property("media-title")?,
        length: mpv.get_property("duration")?,
        scenes: (0..scenes)
            .map(|scene| mpv.get_property(&format!("chapter-list/{scene}/time")))
            .collect::<Result<_, _>>()?,
    })
}
