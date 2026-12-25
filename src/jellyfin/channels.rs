//! Reads the channels and what they show, and opens them.

use hearth_kit::http;
use jiff::Timestamp;
use serde_json::json;
use ureq::http::header::AUTHORIZATION;

use super::answers::{Item, ItemKind, Playable, PlayableSource};
use super::{Error, Moment, Result, Server, Session};
use crate::tv::{Channel, Programme};

/// What the player reads, for a server that cannot give a channel as it is.
const VOICES: &str = "aac,ac3,eac3,mp2,mp3,dts";
const PICTURES: &str = "h264,hevc,mpeg2video";
/// The server would make the picture poorer to stay under a limit, in bits per
/// second.
const NO_LIMIT: u32 = 1_000_000_000;

/// A channel that the server keeps open for the viewer, until it is told that
/// they have left.
#[derive(Debug, Clone)]
pub struct OpenChannel {
    /// Its address.
    pub location: String,
    channel: String,
    source: String,
    stream: Option<String>,
    visit: Option<String>,
}

impl Server {
    /// The channels that this viewer may watch, in the order of the server.
    pub(super) fn channels(&self, session: &Session) -> Result<Vec<Channel>> {
        let query = [("addCurrentProgram", "false")];
        match self.items("LiveTv/Channels", session, &query) {
            Ok(channels) => Ok(channels.into_iter().filter_map(channel).collect()),
            // Television is not for this viewer.
            Err(Error::Forbidden) => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// What the channels show between two times, the first ones first.
    pub fn programmes(
        &self,
        session: &Session,
        from: Timestamp,
        until: Timestamp,
    ) -> Result<Vec<Programme>> {
        let programmes = self.items(
            "LiveTv/Programs",
            session,
            &[
                ("minEndDate", &from.to_string()),
                ("maxStartDate", &until.to_string()),
                ("sortBy", "StartDate"),
                ("fields", "Overview"),
            ],
        )?;
        Ok(programmes.into_iter().filter_map(programme).collect())
    }

    /// Opens a channel, which can take several seconds.
    pub fn open_channel(&self, session: &Session, channel: &str) -> Result<OpenChannel> {
        // The server only gives as it is what it reads over HTTP itself, but
        // claims it of the others too.
        let known = self.playable(session, channel, false, true)?;
        let is_direct = known.source()?.protocol == "Http";
        let opened = self.playable(session, channel, true, is_direct)?;
        let source = opened.source()?;
        let mut open = OpenChannel {
            location: String::new(),
            channel: channel.to_owned(),
            source: source.id.clone(),
            stream: source.live_stream_id.clone(),
            visit: opened.play_session_id.clone(),
        };
        open.location = match &source.transcoding_url {
            Some(path) => self.common.url(path.trim_start_matches('/')),
            None => self.common.url(&format!(
                "Videos/{channel}/stream?static=true&mediaSourceId={}&liveStreamId={}",
                source.id,
                open.stream.as_deref().unwrap_or_default(),
            )),
        };
        Ok(open)
    }

    fn playable(
        &self,
        session: &Session,
        channel: &str,
        opens: bool,
        is_direct: bool,
    ) -> Result<Playable> {
        let answer = self
            .common
            .agent()
            .post(self.common.url(&format!("Items/{channel}/PlaybackInfo")))
            .query("userId", &session.viewer)
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(json!({
                "AutoOpenLiveStream": opens,
                "EnableDirectPlay": is_direct,
                "EnableDirectStream": is_direct,
                "EnableTranscoding": true,
                "MaxStreamingBitrate": NO_LIMIT,
                "DeviceProfile": {
                    "DirectPlayProfiles": [{ "Type": "Video" }],
                    "TranscodingProfiles": [{
                        "Type": "Video",
                        "Context": "Streaming",
                        "Protocol": "http",
                        "Container": "ts",
                        "VideoCodec": PICTURES,
                        "AudioCodec": VOICES,
                    }],
                },
            }))?;
        http::read(answer)
    }

    /// The server closes a channel once the viewer has left it, or when it
    /// hears nothing of them for a few minutes.
    pub fn tell_channel(
        &self,
        session: &Session,
        open: &OpenChannel,
        moment: Moment,
    ) -> Result<()> {
        self.common
            .agent()
            .post(self.common.url(moment.path()))
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(json!({
                "ItemId": open.channel,
                "MediaSourceId": open.source,
                "LiveStreamId": open.stream,
                "PlaySessionId": open.visit,
            }))?;
        Ok(())
    }
}

impl Playable {
    fn source(&self) -> Result<&PlayableSource> {
        self.media_sources.first().ok_or(Error::Missing)
    }
}

fn channel(item: Item) -> Option<Channel> {
    (item.kind == ItemKind::TvChannel).then(|| Channel {
        logo: item.image_tags.get("Primary").cloned(),
        id: item.id,
        number: item.channel_number,
        name: item.name,
    })
}

fn programme(item: Item) -> Option<Programme> {
    let (start, end) = item.start_date.zip(item.end_date)?;
    (start < end).then_some(Programme {
        picture: item.image_tags.get("Primary").cloned(),
        id: item.id,
        channel: item.channel_id?,
        name: item.name,
        episode: item.episode_title,
        synopsis: item.overview,
        start,
        end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::answers::Items;

    #[test]
    fn a_programme_without_its_times_is_left_out() -> serde_json::Result<()> {
        let items: Items = serde_json::from_str(
            r#"{"Items":[
                {"Id":"a","Type":"Program","Name":"News","ChannelId":"one",
                 "StartDate":"2026-01-01T19:00:00.0000000Z","EndDate":"2026-01-01T19:35:00.0000000Z"},
                {"Id":"b","Type":"Program","Name":"Film","ChannelId":"one",
                 "StartDate":"2026-01-01T19:35:00.0000000Z"}
            ]}"#,
        )?;
        let read: Vec<_> = items.items.into_iter().filter_map(programme).collect();
        assert_eq!(read.len(), 1);
        assert_eq!((&*read[0].name, &*read[0].channel), ("News", "one"));
        Ok(())
    }
}
