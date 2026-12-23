//! The films and the series that the viewer can watch, wherever they are kept.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// What the home and the search are made of.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub titles: Vec<Title>,
    /// What to go on with, the last watched first.
    pub started: Vec<Started>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Title {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub year: Option<i16>,
    pub synopsis: String,
    pub genres: Vec<String>,
    /// How long a film lasts, or an episode of a series, in seconds.
    pub length: Option<f64>,
    pub added: Option<Timestamp>,
    pub watched: Watched,
    pub pictures: Pictures,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Film,
    Series,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Watched {
    Never,
    /// A film, or an episode of a series, was at least started.
    Partly,
    /// To the end, at that time if it is known.
    Whole(Option<Timestamp>),
}

/// Each names a version of the picture, and changes with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pictures {
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
}

/// A film stopped before its end, or the episode of a series to watch next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Started {
    /// The [`Title::id`] of the film or of the series, which the library has.
    pub title: String,
    /// The video to play: the episode, or the version of the film.
    pub video: String,
    pub episode: Option<Episode>,
    /// Where to start, in seconds.
    pub position: f64,
    pub length: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub name: String,
    pub season: Option<u32>,
    pub number: Option<u32>,
    /// A picture of the episode.
    pub still: Option<String>,
}

impl Episode {
    /// The season and the number, when both are known.
    pub fn place(&self) -> Option<(u32, u32)> {
        self.season.zip(self.number)
    }
}
