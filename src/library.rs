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

impl Library {
    /// The viewer has left a video at this position, or watched it to its end.
    pub fn leave(&mut self, video: &str, position: Option<f64>) {
        let Some(index) = self
            .started
            .iter()
            .position(|started| started.video == video)
        else {
            return;
        };
        let started = self.started.remove(index);
        if let Some(position) = position {
            self.started.insert(
                0,
                Started {
                    position,
                    ..started
                },
            );
        }
    }
}

impl Episode {
    /// The season and the number, when both are known.
    pub fn place(&self) -> Option<(u32, u32)> {
        self.season.zip(self.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_left_goes_on_from_there_and_one_watched_does_not() {
        let started = |video: &str, position| Started {
            title: video.to_owned(),
            video: video.to_owned(),
            episode: None,
            position,
            length: None,
        };
        let mut library = Library {
            titles: Vec::new(),
            started: vec![started("one", 10.0), started("two", 20.0)],
        };
        library.leave("two", Some(25.0));
        assert_eq!(
            library.started,
            [started("two", 25.0), started("one", 10.0)]
        );
        library.leave("two", None);
        library.leave("unknown", Some(5.0));
        assert_eq!(library.started, [started("one", 10.0)]);
    }
}
