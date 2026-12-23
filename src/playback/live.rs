//! The part of a channel that can be watched: from the first moment that is
//! still kept to the one it shows now.

use std::ops::Range;
use std::time::Duration;

/// The viewer is live when they are this close to it, in seconds.
const CLOSE: f64 = 10.0;
/// What is sent to the end of what is kept would wait for the rest.
const CUSHION: f64 = 2.0;
/// The oldest seconds may be gone by the time that the film is sent there.
const MARGIN: f64 = 5.0;
/// Shorter than this, there is no point in looking for another place.
const LEAST: f64 = 20.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    pub dial: Dial,
    /// The channel was at the start of the film then.
    since: Option<Duration>,
    /// Where the channel is now, as far as time tells.
    edge: f64,
    /// What libmpv keeps. It stops reading a channel that is paused for long.
    kept: Range<f64>,
}

/// The channels that there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dial {
    pub count: usize,
    /// The place of the one that plays.
    pub current: usize,
}

impl Live {
    pub fn new(dial: Dial) -> Self {
        Self {
            dial,
            ..Self::default()
        }
    }

    /// The film is at `position`, live.
    pub fn begin(&mut self, position: f64, now: Duration) {
        if self.since.is_none() {
            self.since = Some(now.saturating_sub(Duration::from_secs_f64(position.max(0.0))));
            self.edge = position;
        }
    }

    pub fn pass(&mut self, now: Duration) {
        if let Some(since) = self.since {
            self.edge = now.saturating_sub(since).as_secs_f64();
        }
    }

    pub fn keep(&mut self, kept: Range<f64>) {
        self.kept = kept;
    }

    /// The first moment to go back to.
    pub fn start(&self) -> f64 {
        (self.kept.start + MARGIN).min(self.edge)
    }

    pub fn edge(&self) -> f64 {
        self.edge
    }

    pub fn is_long(&self) -> bool {
        self.edge - self.start() >= LEAST
    }

    /// How far behind a position is; `None` when it is live.
    pub fn behind(&self, position: f64) -> Option<f64> {
        Some(self.edge - position).filter(|behind| *behind >= CLOSE)
    }

    /// Whether the film can go to this position; otherwise it can only be live.
    pub fn has(&self, position: f64) -> bool {
        self.behind(position).is_some() && position <= self.kept.end - CUSHION
    }

    /// Where the film is live; `None` when what is kept ends too early.
    pub fn latest(&self) -> Option<f64> {
        let latest = self.kept.end - CUSHION;
        (latest >= self.kept.start && self.behind(latest).is_none()).then_some(latest)
    }
}
