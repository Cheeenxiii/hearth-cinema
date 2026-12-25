//! The words of an interface: a line, or a few that end where there is no more
//! room.

use std::sync::Arc;

use swash::scale::image::Image;
use swash::scale::{Render, ScaleContext, Source};
use swash::shape::ShapeContext;
use swash::zeno::{Format, Vector};
use swash::{CacheKey, FontRef, Tag, tag_from_bytes};

use crate::canvas::{Canvas, Rect, Shade, Stamp};

const WEIGHT: Tag = tag_from_bytes(b"wght");
const ELLIPSIS: char = '…';

struct Face {
    bytes: Arc<[u8]>,
    offset: u32,
    key: CacheKey,
}

impl Face {
    fn font(&self) -> FontRef<'_> {
        FontRef {
            data: &self.bytes,
            offset: self.offset,
            key: self.key,
        }
    }
}

/// How some words look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// In pixels.
    pub size: f32,
    /// From one line to the next, in pixels.
    pub line: i32,
    /// From 100 to 900.
    pub weight: f32,
    pub shade: Shade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

struct Glyph {
    face: usize,
    id: u16,
    x: f32,
    y: f32,
}

#[derive(Default)]
struct Shaped {
    glyphs: Vec<Glyph>,
    width: f32,
}

/// The typefaces of an interface, by order of preference: one serves for the
/// letters that those before it do not have.
pub struct Writer {
    faces: Vec<Face>,
    shaper: ShapeContext,
    scaler: ScaleContext,
    letter: Image,
}

impl Writer {
    /// From the content of their files; those that cannot be read are left out.
    /// `None` when there is none left.
    pub fn new(files: impl IntoIterator<Item = Arc<[u8]>>) -> Option<Self> {
        let read = |bytes: Arc<[u8]>| {
            let font = FontRef::from_index(&bytes, 0)?;
            let (offset, key) = (font.offset, font.key);
            Some(Face { bytes, offset, key })
        };
        let faces: Vec<Face> = files.into_iter().filter_map(read).collect();
        (!faces.is_empty()).then(|| Self {
            faces,
            shaper: ShapeContext::new(),
            scaler: ScaleContext::new(),
            letter: Image::new(),
        })
    }

    /// The first that has this character, or else the first of all, which draws a
    /// box in its place.
    fn face_of(&self, character: char) -> usize {
        let has = |face: &Face| face.font().charmap().map(character) != 0;
        self.faces.iter().position(has).unwrap_or(0)
    }

    fn shape(&mut self, text: &str, look: Look) -> Shaped {
        let mut shaped = Shaped::default();
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            let face = self.face_of(first);
            // A space goes with the letters before it.
            let is_other = |it: char| !it.is_whitespace() && self.face_of(it) != face;
            let end = rest.find(is_other).unwrap_or(rest.len());
            let (run, after) = rest.split_at(end.max(first.len_utf8()));
            rest = after;
            let font = self.faces[face].font();
            let mut shaper = self
                .shaper
                .builder(font)
                .size(look.size)
                .variations([(WEIGHT, look.weight)])
                .build();
            shaper.add_str(run);
            shaper.shape_with(|cluster| {
                for glyph in cluster.glyphs {
                    shaped.glyphs.push(Glyph {
                        face,
                        id: glyph.id,
                        x: shaped.width + glyph.x,
                        y: glyph.y,
                    });
                    shaped.width += glyph.advance;
                }
            });
        }
        shaped
    }

    /// How wide this is on one line, in pixels.
    pub fn width(&mut self, text: &str, look: Look) -> i32 {
        self.shape(text, look).width.ceil() as i32
    }

    /// The start of a text that fits in this width, and what tells that there is
    /// more.
    fn cut(&mut self, text: &str, look: Look, width: i32) -> String {
        if self.width(text, look) <= width {
            return text.to_owned();
        }
        let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let shorter = |end: usize| format!("{}{ELLIPSIS}", text[..end].trim_end());
        let fits = ends.partition_point(|&end| self.width(&shorter(end), look) <= width);
        shorter(fits.checked_sub(1).map_or(0, |last| ends[last]))
    }

    /// The lines of a text in this width, at most so many: the last one is cut
    /// where there is no more room. A line break of the text is kept.
    pub fn lines(&mut self, text: &str, look: Look, width: i32, most: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for paragraph in text.lines().map(str::trim).filter(|it| !it.is_empty()) {
            let mut line = String::new();
            // What may not be broken is not white space here.
            for word in paragraph.split([' ', '\t']).filter(|it| !it.is_empty()) {
                let longer = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                let is_last = lines.len() + 1 == most;
                if is_last || line.is_empty() || self.width(&longer, look) <= width {
                    line = longer;
                } else {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                }
            }
            if lines.len() == most {
                if let Some(last) = lines.last_mut() {
                    last.push(ELLIPSIS);
                }
                break;
            }
            lines.push(line);
        }
        lines
            .iter()
            .map(|line| self.cut(line, look, width))
            .collect()
    }

    /// Writes one line from the top of a rectangle, cut where it ends.
    pub fn write(&mut self, canvas: &mut Canvas, text: &str, look: Look, rect: Rect, align: Align) {
        let text = self.cut(text, look, rect.width);
        let shaped = self.shape(&text, look);
        let left = match align {
            Align::Left => rect.x as f32,
            Align::Right => rect.right() as f32 - shaped.width,
            Align::Middle => rect.x as f32 + (rect.width as f32 - shaped.width) / 2.0,
        };
        // The letters are in the middle of the height of their line.
        let base = rect.y as f32 + look.line as f32 / 2.0 + look.size * 0.36;
        self.draw(canvas, &shaped, look, (left.round(), base.round()));
    }

    /// Writes on several lines from the top of a rectangle, as many as it has room
    /// for, and tells how high they are.
    pub fn write_all(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        look: Look,
        rect: Rect,
        align: Align,
    ) -> i32 {
        let most = usize::try_from(rect.height / look.line.max(1)).unwrap_or(0);
        let lines = self.lines(text, look, rect.width, most);
        let mut top = rect.y;
        for line in &lines {
            let place = Rect::new(rect.x, top, rect.width, look.line);
            self.write(canvas, line, look, place, align);
            top += look.line;
        }
        top - rect.y
    }

    fn draw(&mut self, canvas: &mut Canvas, shaped: &Shaped, look: Look, (x, base): (f32, f32)) {
        for glyph in &shaped.glyphs {
            let mut scaler = self
                .scaler
                .builder(self.faces[glyph.face].font())
                .size(look.size)
                .variations([(WEIGHT, look.weight)])
                .build();
            let at = x + glyph.x;
            self.letter.clear();
            let is_drawn = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(at.fract(), 0.0))
                .render_into(&mut scaler, glyph.id, &mut self.letter);
            let placement = self.letter.placement;
            if !is_drawn || placement.width == 0 {
                continue;
            }
            let place = Rect::new(
                at.floor() as i32 + placement.left,
                (base - glyph.y).round() as i32 - placement.top,
                placement.width as i32,
                placement.height as i32,
            );
            let cover = &self.letter.data;
            canvas.stamp(&Stamp { place, cover }, look.shade);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{BLACK, WHITE};

    const LOOK: Look = Look {
        size: 40.0,
        line: 52,
        weight: 500.0,
        shade: BLACK,
    };

    fn writer() -> Writer {
        let manrope: &[u8] = include_bytes!("../../../kit-ui/assets/manrope/Manrope.ttf");
        #[expect(clippy::unwrap_used)]
        Writer::new([Arc::from(manrope)]).unwrap()
    }

    #[test]
    fn what_has_no_room_ends_with_an_ellipsis() {
        let mut writer = writer();
        let title = "Vingt mille lieues sous les mers";
        assert_eq!(writer.lines(title, LOOK, 2000, 2), [title]);
        assert_eq!(
            writer.lines(title, LOOK, 400, 3),
            ["Vingt mille lieues", "sous les mers"]
        );
        let cut = writer.lines(title, LOOK, 240, 2);
        assert_eq!(cut.len(), 2);
        assert!(cut[1].ends_with('…'), "{cut:?}");
        for line in &cut {
            assert!(writer.width(line, LOOK) <= 240, "{line}");
        }
        let cut = writer.lines("Un\nDeux\nTrois", LOOK, 400, 2);
        assert_eq!(cut, ["Un", "Deux…"]);
    }

    #[test]
    fn a_word_longer_than_a_line_is_cut() {
        let cut = writer().lines("Anticonstitutionnellement parlant", LOOK, 200, 4);
        assert_eq!(cut.len(), 2);
        assert!(cut[0].ends_with('…'), "{cut:?}");
        assert!(writer().lines("", LOOK, 200, 4).is_empty());
        assert_eq!(writer().lines("mot", LOOK, 0, 1), ["…"]);
    }

    #[test]
    fn letters_stay_in_their_line() {
        let mut canvas = Canvas::new(300, 100);
        let line = Rect::new(20, 24, 260, LOOK.line);
        writer().write(&mut canvas, "Ég", LOOK, line, Align::Middle);
        let drawn = canvas.changed(&Canvas::new(300, 100)).unwrap_or_default();
        assert!(!drawn.is_empty());
        assert_eq!(drawn.within(line), drawn);
        let sides = (drawn.x - line.x) - (line.right() - drawn.right());
        assert!(sides.abs() <= 4, "{drawn:?}");
        assert_eq!(canvas.row(23, 0, 300), [WHITE; 300]);
    }
}
