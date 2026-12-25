//! Plays the videos of the server, and tells it where the viewer is.

use std::time::Duration;

use serde_json::json;
use tracing::info;
use ureq::http::header::AUTHORIZATION;

use super::answers::{Item, Segment, Segments, Stream, UserData};
use super::library::{seconds, ticks};
use super::{Result, Server, Session};
use crate::language::Language;
use crate::places::Place;
use crate::playback::Course;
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

impl Moment {
    pub(super) fn path(self) -> &'static str {
        match self {
            Self::Start => "Sessions/Playing",
            Self::Progress => "Sessions/Playing/Progress",
            Self::Stop | Self::Fail => "Sessions/Playing/Stopped",
        }
    }
}

impl Server {
    /// The address of a video, as its file is. The server gives it to anyone:
    /// the viewer's token must not go with it, as a video may lead to others
    /// elsewhere.
    ///
    /// The version is named, or the server gives the best one that it has.
    pub fn video(&self, id: &str) -> String {
        self.common.url(&format!(
            "Videos/{id}/stream?static=true&mediaSourceId={id}"
        ))
    }

    /// The subtitles of a video that are not in its file. The server gives them
    /// to anyone too.
    pub fn subtitles(&self, session: &Session, id: &str) -> Result<Vec<SubtitlesFile>> {
        let video: Item = self.common.get_within(
            SUBTITLES_WITHIN,
            &format!("Items/{id}"),
            &[("userId", &session.viewer), ("fields", "MediaStreams")],
            Some(session),
        )?;
        let files = video.media_streams.into_iter().filter_map(|stream| {
            let index = stream.index;
            let format = format(&stream)?;
            let (purpose, is_forced) = tracks::told_by(&stream.title);
            Some(SubtitlesFile {
                location: self.common.url(&format!(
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

    /// The intro and the credits of a video, when the server has looked for
    /// them.
    pub fn course(&self, session: &Session, id: &str) -> Result<Course> {
        let segments: Segments =
            self.common
                .get(&format!("MediaSegments/{id}"), &[], Some(session))?;
        Ok(course(&segments.items))
    }

    /// Tells where the viewer was in a video when the server was away, unless
    /// they watched it since.
    pub fn put_place(&self, session: &Session, id: &str, place: &Place) -> Result<()> {
        let path = format!("UserItems/{id}/UserData");
        let query = [("userId", session.viewer.as_str())];
        let known: UserData = self.common.get(&path, &query, Some(session))?;
        if known
            .last_played_date
            .is_some_and(|last| last >= place.date)
        {
            info!("the viewer has watched a film elsewhere since");
            return Ok(());
        }
        self.common
            .agent()
            .post(self.common.url(&path))
            .query_pairs(query)
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(json!({
                "PlaybackPositionTicks": ticks(place.position),
                "Played": known.played || place.watched,
                "LastPlayedDate": place.date,
            }))?;
        Ok(())
    }

    pub fn tell(&self, session: &Session, id: &str, moment: Moment, position: f64) -> Result<()> {
        self.common
            .agent()
            .post(self.common.url(moment.path()))
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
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

fn course(segments: &[Segment]) -> Course {
    let part = |kind| {
        segments
            .iter()
            .filter(move |segment| segment.kind == kind && segment.start_ticks < segment.end_ticks)
            .map(|segment| seconds(segment.start_ticks)..seconds(segment.end_ticks))
    };
    Course {
        intro: part("Intro").next(),
        credits: part("Outro").next_back().map(|credits| credits.start),
        ..Course::default()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_credits_are_those_of_the_end() -> serde_json::Result<()> {
        let segments: Segments = serde_json::from_str(
            r#"{"Items":[
                {"Type":"Recap","StartTicks":0,"EndTicks":100000000},
                {"Type":"Intro","StartTicks":100000000,"EndTicks":900000000},
                {"Type":"Outro","StartTicks":5000000000,"EndTicks":5000000000},
                {"Type":"Outro","StartTicks":12000000000,"EndTicks":13000000000}
            ]}"#,
        )?;
        let found = course(&segments.items);
        assert_eq!(found.intro, Some(10.0..90.0));
        assert_eq!(found.credits, Some(1200.0));
        Ok(())
    }
}
