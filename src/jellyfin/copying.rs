//! Reads the file of a video, a part at a time.

use hearth_kit::copying::Part;

use super::{Result, Server};

/// Larger than any subtitles, in bytes.
const LARGEST_SUBTITLES: u64 = 64 * 1024 * 1024;

impl Server {
    /// The file of a video from `start` on, `length` bytes at most. `version` is
    /// that of what was read before `start`.
    pub fn part(&self, id: &str, start: u64, length: u64, version: Option<&str>) -> Result<Part> {
        let request = self.common.agent().get(self.video(id));
        Part::request(request, start, length, version)
            .call()?
            .try_into()
    }

    /// The file of subtitles that [`Self::subtitles`] told of.
    pub fn subtitles_file(&self, location: &str) -> Result<Vec<u8>> {
        let mut answer = self.common.agent().get(location).call()?;
        let body = answer.body_mut().with_config().limit(LARGEST_SUBTITLES);
        Ok(body.read_to_vec()?)
    }
}
