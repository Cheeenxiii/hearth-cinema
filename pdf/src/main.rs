//! Takes a PDF as its standard input. Writes the sizes of its pages, or the
//! picture of the page whose index it is given, counted from 0.

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::Context;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use hearth_reader_pdf::{DAMAGED, PROTECTED};
use image::ExtendedColorType;
use image::codecs::jpeg::JpegEncoder;
use memmap2::Mmap;
use rustix::process::{Resource, Rlimit, setrlimit};

/// How many pixels the shorter side of a page has: enough to enlarge it on a
/// television.
const SHORTER_SIDE: f32 = 1920.0;
/// The most pixels that a page has: a strip may be very long.
const LARGEST: f32 = 40_000_000.0;
/// The longest side that can be drawn.
const LONGEST_SIDE: f32 = 65_000.0;
/// Letters stay sharp.
const QUALITY: u8 = 92;
/// More than any page takes, in seconds of the processor and in bytes: a file may
/// ask for any amount.
const MOST_TIME: u64 = 60;
const MOST_MEMORY: u64 = 1 << 30;

fn main() -> anyhow::Result<ExitCode> {
    let index = match std::env::args().nth(1) {
        Some(index) => Some(index.parse().context("the page is not a number")?),
        None => None,
    };
    limit(Resource::Cpu, MOST_TIME)?;
    limit(Resource::Data, MOST_MEMORY)?;
    limit(Resource::Core, 0)?;

    #[expect(unsafe_code)]
    // SAFETY: nothing here writes to the file. Another program may, or its drive may
    // be unplugged: this process, which only writes a picture, is there to be the
    // only one that stops then.
    let file = unsafe { Mmap::map(&io::stdin()) }.context("the file cannot be read")?;
    let pdf = match Pdf::new(Arc::new(file)) {
        Ok(pdf) => pdf,
        Err(LoadPdfError::Decryption(
            DecryptionError::PasswordProtected | DecryptionError::UnsupportedAlgorithm,
        )) => return Ok(ExitCode::from(PROTECTED)),
        Err(error) => {
            eprintln!("{error}");
            return Ok(ExitCode::from(DAMAGED));
        }
    };

    let mut out = io::stdout().lock();
    if let Some(index) = index {
        let page = pdf.pages().get::<usize>(index);
        let page = page.context("there is no such page")?;
        out.write_all(&draw(page)?)?;
    } else {
        for page in pdf.pages().iter() {
            let (_, width, height) = size(page);
            writeln!(out, "{width} {height}")?;
        }
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn limit(resource: Resource, most: u64) -> io::Result<()> {
    let most = Some(most);
    let limit = Rlimit {
        current: most,
        maximum: most,
    };
    Ok(setrlimit(resource, limit)?)
}

/// How many times larger a page is drawn than it says, and its size then.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn size(page: &Page<'_>) -> (f32, u16, u16) {
    let (width, height) = page.render_dimensions();
    let (width, height) = (width.max(1.0), height.max(1.0));
    let scale = (SHORTER_SIDE / width.min(height))
        .min((LARGEST / (width * height)).sqrt())
        .min(LONGEST_SIDE / width.max(height));
    let pixels = |side: f32| (side * scale) as u16;
    (scale, pixels(width), pixels(height))
}

fn draw(page: &Page<'_>) -> anyhow::Result<Vec<u8>> {
    let (scale, ..) = size(page);
    let drawn = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let pixels = drawn.data_as_u8_slice().chunks_exact(4);
    let pixels: Vec<u8> = pixels.flat_map(|it| [it[0], it[1], it[2]]).collect();
    let mut picture = Vec::new();
    JpegEncoder::new_with_quality(&mut picture, QUALITY).encode(
        &pixels,
        drawn.width().into(),
        drawn.height().into(),
        ExtendedColorType::Rgb8,
    )?;
    Ok(picture)
}
