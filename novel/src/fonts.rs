//! The typefaces that a book is set in, from their files.

use std::collections::HashMap;
use std::sync::Arc;

use swash::shape::ShapeContext;
use swash::{CacheKey, FontRef, Tag, tag_from_bytes};

use crate::text::Look;

const WEIGHT: Tag = tag_from_bytes(b"wght");
/// How much heavier bold letters are, and the heaviest.
const BOLDER: f32 = 300.0;
const HEAVIEST: f32 = 900.0;
/// How many words are remembered: a chapter says the same ones many times.
const MOST_WORDS: usize = 20_000;

/// The file of a typeface.
#[derive(Clone)]
struct Face {
    bytes: Arc<[u8]>,
    offset: u32,
    key: CacheKey,
    is_italic: bool,
    is_bold: bool,
    has_weights: bool,
}

/// A typeface, as some text uses it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Style {
    pub face: usize,
    pub size: f32,
    pub weight: f32,
    /// What the typeface does not have, and is made from its letters.
    pub is_slanted: bool,
    pub is_thickened: bool,
    capitals: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph {
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

/// Some letters side by side.
#[derive(Debug, Default)]
pub(crate) struct Shaped {
    pub glyphs: Vec<Glyph>,
    pub width: f32,
}

/// Those of a book, by order of preference: one is used for the letters that the
/// others before it do not have. A copy of it shares their files.
pub struct Fonts {
    faces: Vec<Face>,
    shaper: ShapeContext,
    words: HashMap<(String, [u32; 4]), Arc<Shaped>>,
}

impl Clone for Fonts {
    fn clone(&self) -> Self {
        Self {
            faces: self.faces.clone(),
            shaper: ShapeContext::new(),
            words: HashMap::new(),
        }
    }
}

impl Face {
    fn read(bytes: Arc<[u8]>) -> Option<Self> {
        let font = FontRef::from_index(&bytes, 0)?;
        let attributes = font.attributes();
        Some(Self {
            offset: font.offset,
            key: font.key,
            is_italic: attributes.style() != swash::Style::Normal,
            is_bold: attributes.weight() >= swash::Weight::SEMI_BOLD,
            has_weights: font.variations().any(|it| it.tag() == WEIGHT),
            bytes,
        })
    }

    fn font(&self) -> FontRef<'_> {
        FontRef {
            data: &self.bytes,
            offset: self.offset,
            key: self.key,
        }
    }

    fn has(&self, text: &str) -> bool {
        let map = self.font().charmap();
        text.chars()
            .all(|it| it.is_whitespace() || is_invisible(it) || map.map(it) != 0)
    }
}

/// Whether a character only tells how those around it go together.
fn is_invisible(character: char) -> bool {
    let is_mark = matches!(
        character,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'
    );
    is_mark || character.is_control()
}

impl Fonts {
    /// From the content of their files; those that cannot be read are left out.
    /// `None` when there is none left.
    pub fn new(files: impl IntoIterator<Item = Arc<[u8]>>) -> Option<Self> {
        let faces: Vec<Face> = files.into_iter().filter_map(Face::read).collect();
        (!faces.is_empty()).then(|| Self {
            faces,
            shaper: ShapeContext::new(),
            words: HashMap::new(),
        })
    }

    pub(crate) fn font(&self, face: usize) -> Option<FontRef<'_>> {
        self.faces.get(face).map(Face::font)
    }

    /// The typeface for some text of a size in pixels, and of this weight when it
    /// is not bold.
    pub(crate) fn style(&self, text: &str, look: Look, size: f32, weight: f32) -> Style {
        let faces = || self.faces.iter().enumerate();
        let best = faces()
            .filter(|(_, face)| face.has(text))
            .max_by_key(|(at, face)| {
                let is_weight = face.has_weights || face.is_bold == look.bold;
                let is_near = (face.is_italic == look.italic, is_weight);
                (is_near, std::cmp::Reverse(*at))
            });
        let (at, face) = match best {
            Some((at, face)) => (at, Some(face)),
            None => (0, self.faces.first()),
        };
        let has = |has: fn(&Face) -> bool| face.is_some_and(has);
        Style {
            face: at,
            size,
            weight: if look.bold {
                (weight + BOLDER).min(HEAVIEST)
            } else {
                weight
            },
            is_slanted: look.italic && !has(|face| face.is_italic),
            is_thickened: look.bold && !has(|face| face.is_bold || face.has_weights),
            capitals: look.capitals,
        }
    }

    pub(crate) fn shape(&mut self, text: &str, style: Style) -> Arc<Shaped> {
        let face = u32::try_from(style.face).unwrap_or(u32::MAX);
        let key = (
            text.to_owned(),
            [
                face,
                style.size.to_bits(),
                style.weight.to_bits(),
                style.capitals.into(),
            ],
        );
        if let Some(known) = self.words.get(&key) {
            return Arc::clone(known);
        }
        let mut shaped = Shaped::default();
        if let Some(face) = self.faces.get(style.face) {
            let capitals = u16::from(style.capitals);
            let mut shaper = self
                .shaper
                .builder(face.font())
                .size(style.size)
                .variations([(WEIGHT, style.weight)])
                .features([(tag_from_bytes(b"smcp"), capitals)])
                .build();
            shaper.add_str(text);
            shaper.shape_with(|cluster| {
                for glyph in cluster.glyphs {
                    shaped.glyphs.push(Glyph {
                        id: glyph.id,
                        x: shaped.width + glyph.x,
                        y: glyph.y,
                    });
                    shaped.width += glyph.advance;
                }
            });
        }
        if self.words.len() >= MOST_WORDS {
            self.words.clear();
        }
        let shaped = Arc::new(shaped);
        self.words.insert(key, Arc::clone(&shaped));
        shaped
    }
}
