//! The thumbnails of the seek bar: one picture of the film every
//! [`STEP`] seconds, made by reading the film a second time, away from the
//! playback.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;

use ffmpeg_next::codec::{context::Context as CodecContext, decoder, discard::Discard, threading};
use ffmpeg_next::format::{self, Pixel, context::Input};
use ffmpeg_next::software::scaling::{Context as Scaler, Flags};
use ffmpeg_next::{Packet, Rational, frame, media, rescale, rescale::Rescale};
use jpeg_encoder::{ColorType, Encoder};
use tracing::{debug, warn};

use crate::playback::STEP;

/// How far before a picture its keyframe is first looked for again, in
/// microseconds, when the file leads past it.
const FIRST_STEP_BACK: i64 = 1_000_000;
/// A picture is decoded before it is shown, and some formats seek by the time
/// of decoding: how far before the film's start its first can be, at most, in
/// microseconds.
const LONGEST_DECODING_LEAD: i64 = 10_000_000;
const WIDTH: u32 = 320;
const JPEG_QUALITY: u8 = 85;
/// Leaves the other cores to the film being played.
const DECODER_THREADS: usize = 2;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot decode the film: {0}")]
    Decode(#[from] ffmpeg_next::Error),
    #[error("cannot encode a thumbnail: {0}")]
    Encode(#[from] jpeg_encoder::EncodingError),
    #[error("no picture there")]
    NoPicture,
    #[error("the picture is too large")]
    Size,
}

#[derive(Debug, Clone)]
enum Thumbnail {
    Missing,
    Made(Arc<[u8]>),
    /// The film has no picture there that can be read.
    Unreadable,
}

/// The thumbnails of one film, as JPEG files. They are made as long as this
/// is held.
#[derive(Debug, Default)]
pub struct Thumbnails(Mutex<Shelf>);

#[derive(Debug, Default)]
struct Shelf {
    thumbnails: Vec<Thumbnail>,
    /// The thumbnail the viewer is at: the nearest are made first.
    wanted: usize,
    /// Whether a thread is making them.
    making: bool,
}

impl Shelf {
    /// The next thumbnail to make; without one, the thread ends.
    fn next(&mut self) -> Option<usize> {
        let next = self
            .thumbnails
            .iter()
            .enumerate()
            .filter(|(_, thumbnail)| matches!(thumbnail, Thumbnail::Missing))
            .map(|(index, _)| index)
            .min_by_key(|index| index.abs_diff(self.wanted));
        self.making = next.is_some();
        next
    }
}

impl Thumbnails {
    /// Starts to make the thumbnails of the film at `path`, of `length`
    /// seconds, and calls `made` with the index of each. Called again once the
    /// film proves longer, makes those that are missing.
    pub fn make(
        self: &Arc<Self>,
        path: PathBuf,
        length: f64,
        made: impl Fn(usize) + Send + 'static,
    ) -> io::Result<()> {
        let mut shelf = self.shelf();
        let count = count(length).max(shelf.thumbnails.len());
        shelf.thumbnails.resize(count, Thumbnail::Missing);
        if shelf.making || shelf.next().is_none() {
            return Ok(());
        }
        drop(shelf);
        let shelf = Arc::downgrade(self);
        thread::Builder::new()
            .name("thumbnails".into())
            .spawn(move || {
                if let Err(error) = make_all(&path, &shelf, made) {
                    warn!(%error, "the seek bar has no thumbnails");
                }
            })?;
        Ok(())
    }

    /// How many there are; none before [`Self::make`].
    pub fn count(&self) -> usize {
        self.shelf().thumbnails.len()
    }

    /// The JPEG file of a thumbnail, once it is made.
    pub fn get(&self, index: usize) -> Option<Arc<[u8]>> {
        match self.shelf().thumbnails.get(index) {
            Some(Thumbnail::Made(jpeg)) => Some(Arc::clone(jpeg)),
            _ => None,
        }
    }

    /// Tells where the viewer is, in seconds.
    pub fn want(&self, position: f64) {
        self.shelf().wanted = index_at(position);
    }

    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How many thumbnails a film of `length` seconds has.
pub fn count(length: f64) -> usize {
    index_at(length) + 1
}

/// The thumbnail shown for a position in the film.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn index_at(position: f64) -> usize {
    (position / STEP).max(0.0) as usize
}

fn make_all(path: &Path, shelf: &Weak<Thumbnails>, made: impl Fn(usize)) -> Result<(), Error> {
    let mut film = Film::open(path)?;
    while let Some(thumbnails) = shelf.upgrade() {
        let Some(index) = thumbnails.shelf().next() else {
            debug!("every thumbnail is made");
            break;
        };
        // Not held while decoding, so that closing the film ends this.
        drop(thumbnails);
        let picture = film
            .picture(index as f64 * STEP)
            .and_then(|picture| encode(&picture));
        let Some(thumbnails) = shelf.upgrade() else {
            break;
        };
        if let Some(slot) = thumbnails.shelf().thumbnails.get_mut(index) {
            *slot = match &picture {
                Ok(jpeg) => Thumbnail::Made(jpeg.as_slice().into()),
                Err(_) => Thumbnail::Unreadable,
            };
        }
        drop(thumbnails);
        match picture {
            Ok(_) => made(index),
            Err(error) => debug!(index, %error, "no thumbnail"),
        }
    }
    Ok(())
}

/// The film, opened to take pictures from it.
struct Film {
    input: Input,
    stream: usize,
    time_base: Rational,
    /// The time its first picture or sound has in the file, in microseconds.
    start: i64,
    decoder: decoder::Video,
    scaler: Option<Scaler>,
}

impl Film {
    fn open(path: &Path) -> Result<Self, Error> {
        ffmpeg_next::init()?;
        let input = format::input(path)?;
        let stream = input
            .streams()
            .best(media::Type::Video)
            .ok_or(ffmpeg_next::Error::StreamNotFound)?;
        let mut context = CodecContext::from_parameters(stream.parameters())?;
        context.set_threading(threading::Config {
            kind: threading::Type::Frame,
            count: DECODER_THREADS,
        });
        let mut decoder = context.decoder();
        // Pictures that no other needs do not show in a small one.
        decoder.skip_frame(Discard::NonReference);
        Ok(Self {
            stream: stream.index(),
            time_base: stream.time_base(),
            start: start(&input),
            decoder: decoder.video()?,
            input,
            scaler: None,
        })
    }

    /// The picture shown at `position`, as wide as a thumbnail.
    fn picture(&mut self, position: f64) -> Result<frame::Video, Error> {
        #[allow(clippy::cast_possible_truncation)]
        let microseconds = self.start + (position * 1_000_000.0) as i64;
        let timestamp = microseconds.rescale(rescale::TIME_BASE, self.time_base);
        let keyframe = self.keyframe_before(microseconds)?;
        let picture = self.decode_until(keyframe, timestamp)?;
        self.scale(&picture)
    }

    /// The last keyframe found at or before `wanted`, or the first of the film.
    /// Some formats, such as recordings of television, have no index: a seek
    /// there lands between two keyframes, and may miss the one before.
    fn keyframe_before(&mut self, wanted: i64) -> Result<Packet, Error> {
        let mut step_back = FIRST_STEP_BACK;
        let mut from = wanted;
        while from > self.start {
            self.input.seek(from, ..from.saturating_add(1))?;
            if let Some(keyframe) = self.next_keyframe(wanted) {
                return Ok(keyframe);
            }
            from = wanted - step_back;
            step_back *= 2;
        }
        self.input.seek(
            self.start - LONGEST_DECODING_LEAD,
            ..self.start.saturating_add(1),
        )?;
        self.next_keyframe(i64::MAX).ok_or(Error::NoPicture)
    }

    /// The next keyframe, unless the film reaches `end` before.
    fn next_keyframe(&mut self, end: i64) -> Option<Packet> {
        let (video, time_base) = (self.stream, self.time_base);
        self.input
            .packets()
            .filter(|(stream, _)| stream.index() == video)
            .map(|(_, packet)| packet)
            .take_while(|packet| {
                packet
                    .pts()
                    .or(packet.dts())
                    .is_none_or(|at| at.rescale(time_base, rescale::TIME_BASE) <= end)
            })
            .find(Packet::is_key)
    }

    /// The first picture at or after `timestamp`, or the last of the film,
    /// decoded from a keyframe and what follows it.
    fn decode_until(&mut self, keyframe: Packet, timestamp: i64) -> Result<frame::Video, Error> {
        self.decoder.flush();
        let mut picture = frame::Video::empty();
        let mut last = None;
        let video = self.stream;
        let following = self
            .input
            .packets()
            .filter(|(stream, _)| stream.index() == video)
            .map(|(_, packet)| packet);
        for packet in std::iter::once(keyframe).chain(following) {
            // A damaged packet costs its pictures, not those that follow.
            if let Err(error) = self.decoder.send_packet(&packet) {
                debug!(%error, "damaged packet");
                continue;
            }
            while self.decoder.receive_frame(&mut picture).is_ok() {
                if picture.timestamp().is_some_and(|at| at >= timestamp) {
                    return Ok(picture);
                }
                last = Some(std::mem::replace(&mut picture, frame::Video::empty()));
            }
        }
        self.decoder.send_eof()?;
        while self.decoder.receive_frame(&mut picture).is_ok() {
            if picture.timestamp().is_some_and(|at| at >= timestamp) {
                return Ok(picture);
            }
            last = Some(std::mem::replace(&mut picture, frame::Video::empty()));
        }
        last.ok_or(Error::NoPicture)
    }

    fn scale(&mut self, picture: &frame::Video) -> Result<frame::Video, Error> {
        let (width, height) = (picture.width(), picture.height());
        let scaler = match &mut self.scaler {
            Some(scaler) => {
                scaler.cached(
                    picture.format(),
                    width,
                    height,
                    Pixel::RGB24,
                    WIDTH,
                    thumbnail_height(width, height, picture.aspect_ratio()),
                    Flags::AREA,
                );
                scaler
            }
            none => none.insert(Scaler::get(
                picture.format(),
                width,
                height,
                Pixel::RGB24,
                WIDTH,
                thumbnail_height(width, height, picture.aspect_ratio()),
                Flags::AREA,
            )?),
        };
        let mut scaled = frame::Video::empty();
        scaler.run(picture, &mut scaled)?;
        Ok(scaled)
    }
}

fn start(input: &Input) -> i64 {
    input
        .streams()
        .filter(|stream| {
            matches!(
                stream.parameters().medium(),
                media::Type::Video | media::Type::Audio
            )
        })
        .filter(|stream| stream.start_time() != ffmpeg_next::ffi::AV_NOPTS_VALUE)
        .map(|stream| {
            stream
                .start_time()
                .rescale(stream.time_base(), rescale::TIME_BASE)
        })
        .min()
        .unwrap_or_default()
}

/// The height that keeps the proportions of a picture whose pixels are
/// `pixel` wide for their height; zero stands for square ones.
fn thumbnail_height(width: u32, height: u32, pixel: Rational) -> u32 {
    let pixel = if pixel.numerator() > 0 {
        f64::from(pixel)
    } else {
        1.0
    };
    let ratio = f64::from(width) * pixel / f64::from(height);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let height = (f64::from(WIDTH) / ratio).round() as u32;
    height.max(1)
}

fn encode(picture: &frame::Video) -> Result<Vec<u8>, Error> {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let row = width * 3;
    let pixels: Vec<u8> = picture
        .data(0)
        .chunks(picture.stride(0))
        .take(height)
        .flat_map(|line| &line[..row])
        .copied()
        .collect();
    let (width, height) = (
        u16::try_from(width).map_err(|_| Error::Size)?,
        u16::try_from(height).map_err(|_| Error::Size)?,
    );
    let mut jpeg = Vec::new();
    Encoder::new(&mut jpeg, JPEG_QUALITY).encode(&pixels, width, height, ColorType::Rgb)?;
    Ok(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_missing_thumbnail_is_made_first() {
        let mut shelf = Shelf {
            thumbnails: vec![Thumbnail::Missing; 6],
            wanted: 3,
            making: false,
        };
        let mut order = Vec::new();
        while let Some(index) = shelf.next() {
            order.push(index);
            shelf.thumbnails[index] = Thumbnail::Unreadable;
        }
        assert_eq!(order, [3, 2, 4, 1, 5, 0]);
    }

    #[test]
    fn a_position_shows_the_thumbnail_before_it() {
        assert_eq!(index_at(-1.0), 0);
        assert_eq!(index_at(9.9), 0);
        assert_eq!(index_at(10.0), 1);
        assert_eq!(index_at(888.0), 88);
    }

    #[test]
    fn a_thumbnail_keeps_the_proportions_of_the_film() {
        assert_eq!(thumbnail_height(1920, 1080, Rational(1, 1)), 180);
        assert_eq!(thumbnail_height(1920, 800, Rational(0, 1)), 133);
        assert_eq!(thumbnail_height(720, 576, Rational(64, 45)), 180);
    }
}
