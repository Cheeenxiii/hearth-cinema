//! Plays the videos of the server, and tells it where the viewer is.

use std::time::Duration;

use serde_json::json;
use ureq::http::header::AUTHORIZATION;

use super::answers::{Item, Stream};
use super::library::ticks;
use super::{Result, Server, Session};
use crate::language::Language;
use crate::tracks::{self, Purpose, SubtitlesFile};

/// The film waits for them.
const SUBTITLES_WITHIN: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Start,
    Progress,
    Stop,
    /// It gave no place: what the server knows of it stays.
    Fail,
}

impl Server {
    /// The address of a video, as its file is. The server gives it to anyone:
    /// the viewer's token must not go with it, as a video may lead to others
    /// elsewhere.
    pub fn video(&self, id: &str) -> String {
        self.url(&format!("Videos/{id}/stream?static=true"))
    }

    /// The subtitles of a video that are not in its file. The server gives them
    /// to anyone too.
    pub fn subtitles(&self, session: &Session, id: &str) -> Result<Vec<SubtitlesFile>> {
        let video: Item = self.get_within(
            SUBTITLES_WITHIN,
            &format!("Items/{id}"),
            &[("userId", &session.viewer), ("fields", "MediaStreams")],
            Some(&session.token),
        )?;
        let files = video.media_streams.into_iter().filter_map(|stream| {
            let index = stream.index;
            let format = format(&stream)?;
            let (purpose, is_forced) = tracks::told_by(&stream.title);
            Some(SubtitlesFile {
                location: self.url(&format!(
                    "Videos/{id}/{id}/Subtitles/{index}/Stream.{format}"
                )),
                language: Language::read(&stream.language),
                purpose: if stream.is_hearing_impaired {
                    Purpose::Impaired
                } else {
                    purpose
                },
                is_forced: is_forced || stream.is_forced,
                title: stream.title,
            })
        });
        Ok(files.collect())
    }

    pub fn tell(&self, session: &Session, id: &str, moment: Moment, position: f64) -> Result<()> {
        let path = match moment {
            Moment::Start => "Sessions/Playing",
            Moment::Progress => "Sessions/Playing/Progress",
            Moment::Stop | Moment::Fail => "Sessions/Playing/Stopped",
        };
        self.agent
            .post(self.url(path))
            .header(AUTHORIZATION, self.authorization(Some(&session.token)))
            .send_json(json!({
                "ItemId": id,
                "PositionTicks": ticks(position),
                "CanSeek": true,
                "PlayMethod": "DirectPlay",
                "Failed": moment == Moment::Fail,
            }))?;
        Ok(())
    }
}

/// The format to ask for, of subtitles in a file of their own that libmpv
/// reads.
fn format(stream: &Stream) -> Option<&'static str> {
    if stream.kind != "Subtitle" || !stream.is_external {
        return None;
    }
    match &*stream.codec.to_lowercase() {
        "ass" => Some("ass"),
        "ssa" => Some("ssa"),
        _ if stream.is_text_subtitle_stream => Some("srt"),
        "pgssub" => Some("pgssub"),
        _ => None,
    }
}
