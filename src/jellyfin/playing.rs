//! Plays the videos of the server, and tells it where the viewer is.

use serde_json::json;
use ureq::http::header::AUTHORIZATION;

use super::library::ticks;
use super::{Result, Server, Session};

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
