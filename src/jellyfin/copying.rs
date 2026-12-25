//! Reads the file of a video, a part at a time.

use std::io::Read;

use ureq::Body;
use ureq::http::Response;
use ureq::http::header::{
    ACCEPT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, HeaderName, IF_RANGE, LAST_MODIFIED, RANGE,
};

use super::{Error, Result, Server};

/// Larger than any subtitles, in bytes.
const LARGEST_SUBTITLES: u64 = 64 * 1024 * 1024;

/// A part of the file of a video.
pub struct Part {
    /// Where it is in the file, in bytes: at its beginning when the file is no
    /// more the one that was asked for.
    pub start: u64,
    /// The size of the whole file.
    pub size: u64,
    /// Changes with the file, when the server tells it.
    pub version: Option<String>,
    pub content: Box<dyn Read>,
}

impl Server {
    /// The file of a video from `start` on, `length` bytes at most. `version` is
    /// that of what was read before `start`.
    pub fn part(&self, id: &str, start: u64, length: u64, version: Option<&str>) -> Result<Part> {
        let end = start.saturating_add(length) - 1;
        let mut request = self
            .common
            .agent()
            .get(self.video(id))
            .header(ACCEPT_ENCODING, "identity")
            .header(RANGE, format!("bytes={start}-{end}"));
        if let Some(version) = version {
            request = request.header(IF_RANGE, version);
        }
        let answer = request.call()?;
        let (start, size) = extent(&answer).ok_or(Error::Missing)?;
        Ok(Part {
            start,
            size,
            version: header(&answer, LAST_MODIFIED).map(ToOwned::to_owned),
            content: Box::new(answer.into_body().into_reader()),
        })
    }

    /// The file of subtitles that [`Self::subtitles`] told of.
    pub fn subtitles_file(&self, location: &str) -> Result<Vec<u8>> {
        let mut answer = self.common.agent().get(location).call()?;
        let body = answer.body_mut().with_config().limit(LARGEST_SUBTITLES);
        Ok(body.read_to_vec()?)
    }
}

/// Where an answer starts in the file, and the size of the file. A server that
/// does not cut it gives it whole.
fn extent(answer: &Response<Body>) -> Option<(u64, u64)> {
    match header(answer, CONTENT_RANGE) {
        Some(range) => {
            let (extent, size) = range.strip_prefix("bytes ")?.split_once('/')?;
            let (start, _) = extent.split_once('-')?;
            Some((start.parse().ok()?, size.parse().ok()?))
        }
        None => Some((0, header(answer, CONTENT_LENGTH)?.parse().ok()?)),
    }
}

fn header(answer: &Response<Body>, name: HeaderName) -> Option<&str> {
    answer.headers().get(name)?.to_str().ok()
}
