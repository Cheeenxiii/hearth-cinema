//! The pictures that the server took of a video at regular times, side by side
//! on sheets.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use hearth_kit::http::LARGEST_ANSWER;
use serde::Deserialize;
use tracing::debug;
use ureq::http::header::AUTHORIZATION;

use super::library::seconds;
use super::{Result, Server, Session};
use crate::thumbnails::{Area, Error, Open, Taken, Thumbnail, WIDTH};

/// How many times something is asked for, when the server fails.
const TRIES: u32 = 3;
const BETWEEN_TRIES: Duration = Duration::from_secs(2);

/// The item of a video.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Video {
    run_time_ticks: Option<i64>,
    /// By version, then by width.
    #[serde(default)]
    trickplay: BTreeMap<String, BTreeMap<String, Layout>>,
}

/// How the pictures are placed, and when they were taken.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Layout {
    /// Of a picture, in pixels.
    width: u32,
    height: u32,
    #[serde(rename = "TileWidth")]
    columns: u32,
    #[serde(rename = "TileHeight")]
    rows: u32,
    #[serde(rename = "ThumbnailCount")]
    count: u32,
    /// Between two pictures, in milliseconds.
    interval: u32,
}

impl Layout {
    /// The sheet that has the picture shown at `position`, in seconds, and
    /// where on it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn place(&self, position: f64) -> (u32, Area) {
        let picture = (position * 1000.0 / f64::from(self.interval)) as u32;
        let picture = picture.min(self.count - 1);
        let on_sheet = picture % (self.columns * self.rows);
        let area = Area {
            x: on_sheet % self.columns * self.width,
            y: on_sheet / self.columns * self.height,
            width: self.width,
            height: self.height,
        };
        (picture / (self.columns * self.rows), area)
    }

    /// A server that finds sheets from an earlier installation gives their
    /// number as that of the pictures: far too few for a film of `length`
    /// seconds.
    fn counted_for(self, length: f64) -> Self {
        let covered = f64::from(self.count) * f64::from(self.interval) / 1000.0;
        let is_believed = covered >= length / 2.0;
        Self {
            count: if is_believed { self.count } else { u32::MAX },
            ..self
        }
    }

    /// Whether its sheets can be pictures.
    fn makes_sense(&self) -> bool {
        // The longest side of a JPEG picture.
        let is_side = |tiles: u32, size: u32| {
            let side = tiles.checked_mul(size);
            side.is_some_and(|side| (1..=u32::from(u16::MAX)).contains(&side))
        };
        self.count > 0
            && self.interval > 0
            && is_side(self.columns, self.width)
            && is_side(self.rows, self.height)
    }
}

impl Server {
    /// The pictures of a video, for the seek bar.
    pub fn sheets(&self, session: &Session, id: &str) -> Open {
        let (server, session, id) = (self.clone(), session.clone(), id.to_owned());
        Arc::new(move || {
            let layout = server.layout(&session, &id).unwrap_or_else(|error| {
                debug!(%error, "the sheets of the video are not known");
                None
            });
            Ok(Box::new(Sheets {
                layout: layout.ok_or(Error::Missing)?,
                server: server.clone(),
                session: session.clone(),
                id: id.clone(),
                read: HashMap::new(),
            }))
        })
    }

    fn layout(&self, session: &Session, id: &str) -> Result<Option<Layout>> {
        let query = [("userId", session.viewer.as_str()), ("fields", "Trickplay")];
        let path = format!("Items/{id}");
        let video: Video = patiently(|| self.common.get(&path, &query, Some(session)))?;
        let length = video.run_time_ticks.map_or(0.0, seconds);
        let layouts = video
            .trickplay
            .get(id)
            .into_iter()
            .flat_map(|it| it.values());
        // The least that is wide enough, or the widest.
        let layout = layouts
            .filter(|layout| layout.makes_sense())
            .min_by_key(|layout| (WIDTH.saturating_sub(layout.width), layout.width));
        Ok(layout.map(|layout| layout.counted_for(length)))
    }

    fn sheet(&self, session: &Session, id: &str, width: u32, sheet: u32) -> Result<Vec<u8>> {
        let path = format!("Videos/{id}/Trickplay/{width}/{sheet}.jpg");
        let request = self.common.agent().get(self.common.url(&path));
        let authorization = self.common.authorization(Some(session));
        let mut answer = request.header(AUTHORIZATION, authorization).call()?;
        let body = answer.body_mut().with_config().limit(LARGEST_ANSWER);
        Ok(body.read_to_vec()?)
    }
}

/// Asks again when the server fails, unless it refuses.
fn patiently<T>(ask: impl Fn() -> Result<T>) -> Result<T> {
    for _ in 1..TRIES {
        match ask() {
            Err(error) if !is_refusal(&error) => {
                debug!(%error, "asking for the thumbnails again");
                thread::sleep(BETWEEN_TRIES);
            }
            answer => return answer,
        }
    }
    ask()
}

fn is_refusal(error: &super::Error) -> bool {
    matches!(
        error,
        super::Error::Missing | super::Error::Failed(ureq::Error::StatusCode(400..500))
    )
}

struct Sheets {
    server: Server,
    session: Session,
    id: String,
    layout: Layout,
    /// `None` for one that the server did not give.
    read: HashMap<u32, Option<Arc<[u8]>>>,
}

impl Sheets {
    fn read(&self, sheet: u32) -> Option<Arc<[u8]>> {
        let width = self.layout.width;
        patiently(|| self.server.sheet(&self.session, &self.id, width, sheet))
            .inspect_err(|error| debug!(sheet, %error, "the sheet is not given"))
            .ok()
            .map(Arc::from)
    }
}

impl Taken for Sheets {
    fn at(&mut self, position: f64) -> std::result::Result<Thumbnail, Error> {
        let (sheet, area) = self.layout.place(position);
        let jpeg = if let Some(read) = self.read.get(&sheet) {
            read.clone()
        } else {
            let read = self.read(sheet);
            self.read.insert(sheet, read.clone());
            read
        };
        Ok(Thumbnail {
            jpeg: jpeg.ok_or(Error::Missing)?,
            area: Some(area),
            proportions: f64::from(area.width) / f64::from(area.height),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: Layout = Layout {
        width: 320,
        height: 180,
        columns: 10,
        rows: 10,
        count: 130,
        interval: 5000,
    };

    #[test]
    fn a_layout_must_make_sense() {
        assert!(LAYOUT.makes_sense());
        for odd in [
            Layout { width: 0, ..LAYOUT },
            Layout { rows: 0, ..LAYOUT },
            Layout { count: 0, ..LAYOUT },
            Layout {
                interval: 0,
                ..LAYOUT
            },
            Layout {
                columns: 1 << 31,
                ..LAYOUT
            },
            Layout {
                columns: 1 << 16,
                rows: 1 << 16,
                ..LAYOUT
            },
        ] {
            assert!(!odd.makes_sense(), "{odd:?}");
        }
    }

    #[test]
    fn a_number_of_sheets_is_not_one_of_pictures() {
        assert_eq!(LAYOUT.counted_for(650.0).count, 130);
        assert_eq!(LAYOUT.counted_for(0.0).count, 130);
        let sheets = Layout { count: 2, ..LAYOUT }.counted_for(650.0);
        assert_eq!(sheets.place(505.0).0, 1);
    }

    #[test]
    fn a_picture_is_found_on_its_sheet() {
        let area = |x, y| Area {
            x,
            y,
            width: 320,
            height: 180,
        };
        assert_eq!(LAYOUT.place(0.0), (0, area(0, 0)));
        assert_eq!(LAYOUT.place(64.9), (0, area(640, 180)));
        assert_eq!(LAYOUT.place(500.0), (1, area(0, 0)));
        assert_eq!(LAYOUT.place(9000.0), (1, area(2880, 360)), "the last one");
    }
}
