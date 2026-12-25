//! Where a reader is in a book, for every device and every size of the text.

use crate::text::Chapter;

/// How many characters tell a place from those around it.
const WORDS: usize = 40;

/// A place in a book: servers keep it in this way too.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The name of its part in the file.
    pub part: String,
    /// How far in the part, from 0 to 1.
    pub progression: f64,
    /// What is written there: another edition of the book may have moved it.
    pub words: String,
}

impl Place {
    /// The place of a character of a part.
    pub fn at(part: &str, chapter: &Chapter, character: usize) -> Self {
        Self {
            part: part.to_owned(),
            progression: share(character, chapter.length),
            words: chapter.words(character, WORDS),
        }
    }

    /// The character of the part that it leads to.
    pub fn character(&self, chapter: &Chapter) -> usize {
        let near = of(self.progression, chapter.length);
        if chapter.words(near, self.words.chars().count()) == self.words {
            return near;
        }
        chapter.find(&self.words, near).unwrap_or(near)
    }
}

/// How long each part of a book is, in characters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lengths(pub Vec<usize>);

impl Lengths {
    /// How far a character of a part is in the whole book, from 0 to 1.
    pub fn fraction(&self, part: usize, character: usize) -> f64 {
        let before: usize = self.0.iter().take(part).sum();
        share(before + character, self.0.iter().sum())
    }

    /// The part and the character that are this far in the book.
    pub fn at(&self, fraction: f64) -> (usize, usize) {
        let mut left = of(fraction, self.0.iter().sum());
        for (part, length) in self.0.iter().enumerate() {
            if left < *length {
                return (part, left);
            }
            left -= length;
        }
        let last = self.0.len().saturating_sub(1);
        (last, self.0.last().copied().unwrap_or_default())
    }
}

#[expect(clippy::cast_precision_loss)]
fn share(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    (part as f64 / whole as f64).min(1.0)
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn of(share: f64, whole: usize) -> usize {
    (share.clamp(0.0, 1.0) * whole as f64).round() as usize
}
