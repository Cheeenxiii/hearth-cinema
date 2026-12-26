//! Reads the pictures of the titles and of the viewers.

use std::time::Duration;

use super::{Result, Server};
use crate::pictures::{Kind, Picture};

/// A picture is made in the size that is asked for, which takes a slow machine a
/// few seconds.
const BEGUN_WITHIN: Duration = Duration::from_secs(20);

impl Server {
    /// The server shows them to anyone. It never enlarges them.
    pub fn picture(&self, picture: &Picture) -> Result<Vec<u8>> {
        let (kind, format) = match picture.kind {
            Kind::Poster | Kind::Still | Kind::Programme => ("Primary", "Jpg"),
            Kind::Backdrop => ("Backdrop", "Jpg"),
            // On a transparent background.
            Kind::Logo => ("Logo", "Png"),
            Kind::Channel => ("Primary", "Png"),
            Kind::Viewer => return self.portrait(picture),
        };
        let path = format!("Items/{}/Images/{kind}", picture.of);
        let width = picture.width.to_string();
        let query = [
            ("tag", picture.version.as_str()),
            ("maxWidth", &width),
            ("quality", "90"),
            ("format", format),
        ];
        self.picture_at(&path, &query)
    }

    fn portrait(&self, picture: &Picture) -> Result<Vec<u8>> {
        let query = [
            ("userId", picture.of.as_str()),
            ("tag", &picture.version),
            ("format", "Jpg"),
        ];
        self.picture_at("UserImage", &query)
    }

    fn picture_at(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<u8>> {
        let query = query.iter().copied();
        let mut answer = self
            .common
            .agent()
            .get(self.common.url(path))
            .query_pairs(query)
            .config()
            .timeout_recv_response(Some(BEGUN_WITHIN))
            .build()
            .call()?;
        Ok(answer.body_mut().read_to_vec()?)
    }
}
