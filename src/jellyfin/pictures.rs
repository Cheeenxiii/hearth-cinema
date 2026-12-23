//! Reads the pictures of the titles.

use super::{Result, Server};
use crate::pictures::{Kind, Picture};

impl Server {
    /// The server shows them to anyone. It never enlarges them.
    pub fn picture(&self, picture: &Picture) -> Result<Vec<u8>> {
        let (kind, format) = match picture.kind {
            Kind::Poster | Kind::Still => ("Primary", "Jpg"),
            Kind::Backdrop => ("Backdrop", "Jpg"),
            // On a transparent background.
            Kind::Logo => ("Logo", "Png"),
        };
        let path = format!("Items/{}/Images/{kind}", picture.of);
        let width = picture.width.to_string();
        let mut answer = self
            .agent
            .get(self.url(&path))
            .query_pairs([
                ("tag", picture.version.as_str()),
                ("maxWidth", &width),
                ("quality", "90"),
                ("format", format),
            ])
            .call()?;
        Ok(answer.body_mut().read_to_vec()?)
    }
}
