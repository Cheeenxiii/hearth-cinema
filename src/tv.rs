//! The channels of the home, and what they show.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    /// As the viewer would type it; not always a number.
    pub number: Option<String>,
    pub name: String,
    /// The version of its logo.
    pub logo: Option<String>,
}

/// A film, an episode or anything else that a channel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programme {
    pub id: String,
    /// The [`Channel::id`].
    pub channel: String,
    pub name: String,
    /// The name of the episode, of a series.
    pub episode: Option<String>,
    pub synopsis: String,
    pub start: Timestamp,
    pub end: Timestamp,
    /// The version of its picture.
    pub picture: Option<String>,
}
