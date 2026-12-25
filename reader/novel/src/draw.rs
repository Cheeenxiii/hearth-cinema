//! The picture of a page: how much ink each pixel takes, so that the one who
//! shows it chooses the colours, and where the pictures of the book go.

use swash::Tag;
use swash::scale::image::Image;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Format, Transform, Vector};

use crate::fonts::Fonts;
use crate::layout::{Laid, Line, Piece, Shown};

const WEIGHT: Tag = swash::tag_from_bytes(b"wght");
/// How much an upright letter leans when there is no italic.
const SLANT: f32 = 12.0;
/// How much thicker a letter is made when there is no bold, for its size.
const THICKER: f32 = 0.03;
/// How wide the line between two scenes is, compared to the text.
const RULE: f32 = 0.2;

/// Where a picture goes on a page, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The name of its file in the book.
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    /// From 0 for the paper to 255, for each pixel from the top left.
    pub ink: Vec<u8>,
    pub pictures: Vec<Placed>,
}

/// What draws the letters, which is slow to make: one serves for many pages.
pub struct Pen {
    scaler: ScaleContext,
    letter: Image,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            scaler: ScaleContext::new(),
            letter: Image::new(),
        }
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pixels(length: f32) -> u32 {
    length.round().max(0.0) as u32
}

#[expect(clippy::cast_possible_truncation)]
fn whole(length: f32) -> i32 {
    length as i32
}

#[expect(clippy::cast_precision_loss)]
fn as_f32(pixels: u32) -> f32 {
    pixels as f32
}

impl Page {
    /// Adds ink to a pixel, which may be out of the page.
    fn mark(&mut self, x: i32, y: i32, ink: u8) {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            return;
        };
        if x < self.width
            && let Some(pixel) = self
                .ink
                .get_mut(y as usize * self.width as usize + x as usize)
        {
            *pixel = pixel.saturating_add(ink);
        }
    }
}

/// Draws a page of a chapter.
pub fn draw(laid: &Laid, page: usize, fonts: &Fonts, pen: &mut Pen) -> Page {
    let sheet = laid.sheet;
    let mut drawn = Page {
        width: sheet.width,
        height: sheet.height,
        ink: vec![0; sheet.width as usize * sheet.height as usize],
        pictures: Vec::new(),
    };
    let mut y = sheet.top;
    for (index, line) in laid.lines_of(page).iter().enumerate() {
        if index > 0 {
            y += line.before;
        }
        draw_line(&mut drawn, line, (sheet.sides, y), fonts, pen);
        y += line.height;
    }
    drawn
}

fn draw_line(page: &mut Page, line: &Line, (left, top): (f32, f32), fonts: &Fonts, pen: &mut Pen) {
    match &line.shown {
        Shown::Text(pieces) => {
            // The letters are in the middle of the height of their line.
            let size = pieces.iter().map(|it| it.style.size).fold(0.0, f32::max);
            let base = (top + line.height / 2.0 + size * 0.32).round();
            for piece in pieces {
                pen.write(page, piece, (left + piece.x, base - piece.raised), fonts);
            }
        }
        Shown::Picture { name, x, width } => page.pictures.push(Placed {
            name: name.clone(),
            x: pixels(left + x),
            y: pixels(top),
            width: pixels(*width).max(1),
            height: pixels(line.height).max(1),
        }),
        Shown::Rule => {
            let middle = whole(top + line.height / 2.0);
            let width = as_f32(page.width) - 2.0 * left;
            let start = left + width * (1.0 - RULE) / 2.0;
            let thick = whole(line.height / 24.0).max(1);
            for x in whole(start)..whole(start + width * RULE) {
                for y in 0..thick {
                    page.mark(x, middle + y, 160);
                }
            }
        }
    }
}

impl Pen {
    fn write(&mut self, page: &mut Page, piece: &Piece, (x, base): (f32, f32), fonts: &Fonts) {
        let style = piece.style;
        let Some(font) = fonts.font(style.face) else {
            return;
        };
        let mut scaler = self
            .scaler
            .builder(font)
            .size(style.size)
            // The scaler starts from the axes of the last typeface it drew.
            .normalized_coords([0_i16; 0])
            .variations([(WEIGHT, style.weight)])
            .build();
        let slant = Transform::skew(Angle::from_degrees(SLANT), Angle::from_degrees(0.0));
        for glyph in &piece.shaped.glyphs {
            let at = x + glyph.x;
            self.letter.clear();
            let is_drawn = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(at.fract(), 0.0))
                .transform(style.is_slanted.then_some(slant))
                .embolden(if style.is_thickened {
                    style.size * THICKER
                } else {
                    0.0
                })
                .render_into(&mut scaler, glyph.id, &mut self.letter);
            let placement = self.letter.placement;
            if !is_drawn || placement.width == 0 {
                continue;
            }
            let left = whole(at.floor()) + placement.left;
            let top = whole((base - glyph.y).round()) - placement.top;
            let rows = self.letter.data.chunks_exact(placement.width as usize);
            for (y, row) in (top..).zip(rows) {
                for (x, ink) in (left..).zip(row) {
                    page.mark(x, y, *ink);
                }
            }
        }
    }
}
