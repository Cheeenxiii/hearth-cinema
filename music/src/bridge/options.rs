//! How the view is told what can be done with what has the focus.

use cxx_qt::CxxQtType;
use hearth_kit_ui::described::{Describe, Described};

use super::music::cover_of;
use super::music::ffi::Music;
use crate::options::{Choice, Deed, Subject};

impl Music {
    /// What it is `about` (`artist`, `album`, `playlist` or `song`), its `title`, unless
    /// it has none, the `artist` of a song, a `cover`, and how many songs it has
    /// (`count`); the `choices` (`next`, `queue`, `list`, `unlist`,
    /// `download`, `cancel`, `remove`, `album` or `artist`), and the one that has the `focus`. Empty while they are not open.
    pub fn options(&self) -> Described {
        let browsing = &self.rust().stage.browsing;
        let Some(options) = browsing.options() else {
            return Described::default();
        };
        let about = match options.about {
            Subject::Artist => "artist",
            Subject::Album => "album",
            Subject::Playlist => "playlist",
            Subject::Song => "song",
        };
        let first = options.tracks.first();
        let song = first.filter(|_| options.about == Subject::Song);
        let artist = song.and_then(|track| track.song().artist.as_deref());
        let cover = first.and_then(|track| browsing.records().face_of_song(track.song()));
        let cover = cover.map(cover_of);
        let choices: Vec<_> = options.choices().iter().map(name).collect();
        Described::default()
            .text("about", about)
            .text_if("title", options.title.as_deref())
            .text_if("artist", artist)
            .text_if("cover", cover.as_deref())
            .number("count", options.tracks.len())
            .texts("choices", &choices)
            .number("focus", options.focus())
    }
}

fn name(choice: &Choice) -> String {
    let name = match choice {
        Choice::Next => "next",
        Choice::Queue => "queue",
        Choice::List(true) => "list",
        Choice::List(false) => "unlist",
        Choice::Download(Deed::Start) => "download",
        Choice::Download(Deed::Cancel) => "cancel",
        Choice::Download(Deed::Remove) => "remove",
        Choice::Album => "album",
        Choice::Artist => "artist",
    };
    name.to_owned()
}
