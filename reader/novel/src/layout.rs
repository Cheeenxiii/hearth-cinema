//! Cuts a chapter into lines, and the lines into pages.

use std::ops::Range;
use std::sync::Arc;

use hypher::Lang;
use unicode_linebreak::{BreakOpportunity, linebreaks};

use crate::fonts::{Fonts, Shaped, Style};
use crate::style::{Align, Length};
use crate::text::{Block, Chapter, Content, Look, Run};

/// How the reader likes the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// That of the letters, in pixels.
    pub size: f32,
    /// The height of a line, compared to the letters.
    pub line: f32,
    /// Whether both sides of a paragraph are straight.
    pub is_justified: bool,
    pub cuts_words: bool,
    /// That of the regular letters, from 100 to 900, where a typeface has several:
    /// thin strokes are pale on some screens.
    pub weight: f32,
}

/// A page, in pixels, and the space around its text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub sides: f32,
    pub top: f32,
    pub bottom: f32,
}

/// Some letters on a line.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub x: f32,
    /// How much they are above the line.
    pub raised: f32,
    pub style: Style,
    pub shaped: Arc<Shaped>,
}

#[derive(Debug, Clone)]
pub(crate) enum Shown {
    Text(Vec<Piece>),
    Picture { name: String, x: f32, width: f32 },
    Rule,
}

#[derive(Debug, Clone)]
pub(crate) struct Line {
    /// The place of its first character in the chapter.
    pub start: usize,
    pub shown: Shown,
    pub height: f32,
    /// The space before it, which goes away at the top of a page.
    pub before: f32,
    /// Where it is among those of its paragraph.
    index: usize,
    is_last: bool,
    is_heading: bool,
    starts_page: bool,
}

/// A chapter in pages.
#[derive(Debug, Clone)]
pub struct Laid {
    pub(crate) sheet: Sheet,
    pub(crate) lines: Vec<Line>,
    pages: Vec<Range<usize>>,
}

/// A space that is wider than this many times its width tells more than a side
/// that is not straight.
const WIDEST_SPACE: f32 = 2.2;
/// How much of its width a space can lose.
const SHRINK: f32 = 0.2;
/// More places where a line may end than on any line.
const MOST_ENDS: usize = 500;
/// A word that may not fit on a line, in bytes, is looked at letter by letter.
const LONG_WORD: usize = 200;
/// The shortest word that is cut.
const SHORTEST_CUT: usize = 6;
/// The size of the text that the pixels of a picture are meant for.
const PICTURE_TEXT: f32 = 16.0;

impl Sheet {
    fn text_width(&self) -> f32 {
        (as_f32(self.width) - 2.0 * self.sides).max(1.0)
    }

    fn text_height(&self) -> f32 {
        (as_f32(self.height) - self.top - self.bottom).max(1.0)
    }
}

#[expect(clippy::cast_precision_loss)]
fn as_f32(pixels: u32) -> f32 {
    pixels as f32
}

#[expect(clippy::cast_precision_loss)]
fn count(number: usize) -> f32 {
    number as f32
}

impl Laid {
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The place of the first character of a page.
    pub fn start(&self, page: usize) -> usize {
        self.lines_of(page).first().map_or(0, |line| line.start)
    }

    /// The page that a character is on.
    pub fn page_of(&self, character: usize) -> usize {
        let after = self.pages.partition_point(|page| {
            let first = self.lines.get(page.start);
            first.is_some_and(|line| line.start <= character)
        });
        after.saturating_sub(1)
    }

    pub(crate) fn lines_of(&self, page: usize) -> &[Line] {
        let lines = self.pages.get(page).cloned();
        lines
            .and_then(|lines| self.lines.get(lines))
            .unwrap_or_default()
    }
}

/// Cuts a chapter into pages. `language` is that of the book, as in `fr` or
/// `en-GB`. It asks `goes_on` before each paragraph, and gives up when that says
/// no.
pub fn lay(
    chapter: &Chapter,
    fonts: &mut Fonts,
    sheet: Sheet,
    settings: Settings,
    language: &str,
    goes_on: impl Fn() -> bool,
) -> Option<Laid> {
    let code = language.as_bytes().first_chunk::<2>();
    let code = code.filter(|_| settings.cuts_words);
    let mut setter = Setter {
        fonts,
        sheet,
        settings,
        language: code.and_then(|code| Lang::from_iso(code.map(|it| it.to_ascii_lowercase()))),
        lines: Vec::new(),
    };
    for block in &chapter.blocks {
        if !goes_on() {
            return None;
        }
        setter.set(block);
    }
    let lines = setter.lines;
    Some(Laid {
        pages: pages(&lines, sheet.text_height()),
        sheet,
        lines,
    })
}

/// What may come after some letters.
#[derive(Debug, Clone, Copy, PartialEq)]
enum After {
    /// The rest of their word.
    Joined,
    /// Another line, or something else right after them.
    Free,
    /// Another line after a hyphen of this width.
    Cut(f32),
    /// The next line, whatever is left of this one.
    End,
}

/// Letters that stay together, and the space after them.
struct Box {
    style: Style,
    raised: f32,
    shaped: Arc<Shaped>,
    characters: usize,
    space: f32,
    after: After,
}

/// The first box of a line, the one after its last, and what is left of it.
struct Cut {
    boxes: Range<usize>,
    room: f32,
    spaces: usize,
}

struct Setter<'a> {
    fonts: &'a mut Fonts,
    sheet: Sheet,
    settings: Settings,
    language: Option<Lang>,
    lines: Vec<Line>,
}

impl Setter<'_> {
    fn length(&self, length: Length) -> f32 {
        match length {
            Length::Em(em) => em * self.settings.size,
            Length::Share(share) => share * self.sheet.text_width(),
        }
    }

    fn set(&mut self, block: &Block) {
        let first = self.lines.len();
        match &block.content {
            Content::Text(runs) => self.set_text(block, runs),
            Content::Picture(name, size) => {
                let (width, height) = (as_f32(size.0.max(1)), as_f32(size.1.max(1)));
                let scale = (self.settings.size / PICTURE_TEXT)
                    .min(self.sheet.text_width() / width)
                    .min(self.sheet.text_height() / height);
                let shown = Shown::Picture {
                    name: name.clone(),
                    x: (self.sheet.text_width() - width * scale) / 2.0,
                    width: width * scale,
                };
                self.push(block, block.start, shown, height * scale);
            }
            Content::Rule => {
                let height = self.settings.size * self.settings.line;
                self.push(block, block.start, Shown::Rule, height);
            }
        }
        let before = self.length(block.before);
        let before = before.clamp(0.0, self.sheet.text_height() / 3.0);
        if let Some(line) = self.lines.get_mut(first) {
            line.before = before;
            line.starts_page = block.starts_page;
        }
        for (index, line) in self.lines.iter_mut().skip(first).enumerate() {
            line.index = index;
        }
        if let Some(line) = self.lines.last_mut() {
            line.is_last = true;
        }
    }

    fn push(&mut self, block: &Block, start: usize, shown: Shown, height: f32) {
        self.lines.push(Line {
            start,
            shown,
            height,
            before: 0.0,
            index: 0,
            is_last: false,
            is_heading: block.is_heading,
            starts_page: false,
        });
    }

    fn set_text(&mut self, block: &Block, runs: &[Run]) {
        // Those of a heading are nearer.
        let line = if block.is_heading {
            self.settings.line.min(1.25)
        } else {
            self.settings.line
        };
        let is_small = runs.iter().all(|run| run.look.size < 1.0);

        let em = self.settings.size;
        let whole = self.sheet.text_width();
        // On a narrow page, the text keeps most of the width.
        let sides = (block.left + block.right) * em;
        let less = (whole * 0.4 / sides.max(1.0)).min(1.0);
        let (left, width) = (block.left * em * less, whole - sides * less);
        let indent = match block.align {
            Align::Centre | Align::End => 0.0,
            Align::Text | Align::Start => self.length(block.indent).clamp(-left, width / 2.0),
        };

        let boxes = self.boxes(runs, width, block.is_heading);
        let mut start = block.start;
        let cuts = cut(&boxes, width, indent);
        let count_of = cuts.len();
        for (index, cut) in cuts.into_iter().enumerate() {
            let is_last = index + 1 == count_of;
            let ends = boxes.get(cut.boxes.end - 1).map(|it| it.after);
            let is_loose = is_last || ends == Some(After::End);
            let widest = if cut.spaces > 0 {
                cut.room / count(cut.spaces)
            } else {
                0.0
            };
            let is_even = block.align == Align::Text && self.settings.is_justified && !is_loose;
            let stretch = if cut.room < 0.0 {
                widest.max(-em * 0.25 * SHRINK)
            } else if is_even && widest < em * 0.25 * WIDEST_SPACE {
                widest
            } else {
                0.0
            };
            let room = (cut.room - stretch * count(cut.spaces)).max(0.0);
            let mut x = left
                + if index == 0 { indent } else { 0.0 }
                + match block.align {
                    Align::Text | Align::Start => 0.0,
                    Align::Centre => room / 2.0,
                    Align::End => room,
                };
            let mut pieces = Vec::new();
            let mut characters = 0;
            let last = cut.boxes.end - 1;
            for (at, it) in boxes[cut.boxes.clone()].iter().enumerate() {
                pieces.push(Piece {
                    x,
                    raised: it.raised,
                    style: it.style,
                    shaped: Arc::clone(&it.shaped),
                });
                x += it.shaped.width + it.space;
                if it.space > 0.0 {
                    x += stretch;
                }
                characters += it.characters;
                if cut.boxes.start + at == last && matches!(it.after, After::Cut(_)) {
                    pieces.push(Piece {
                        x,
                        raised: it.raised,
                        style: it.style,
                        shaped: self.fonts.shape("-", it.style),
                    });
                }
            }
            // Small letters do not bring the lines nearer in the middle of a text.
            let sizes = pieces.iter().map(|it| it.style.size);
            let least = if is_small { 0.0 } else { em };
            let height = sizes.fold(least, f32::max) * line;
            self.push(block, start, Shown::Text(pieces), height);
            start += characters;
        }
    }

    /// The letters that stay together, in order, on lines of a width.
    fn boxes(&mut self, runs: &[Run], width: f32, is_heading: bool) -> Vec<Box> {
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        // A dash stays with the word that it follows.
        let is_dash_kept = |at: usize| {
            text[at..].starts_with('\u{2014}') && !text[..at].ends_with(char::is_whitespace)
        };
        let breaks = linebreaks(&text).filter(|(at, _)| !is_dash_kept(*at));
        let mut breaks = breaks.peekable();
        let mut boxes = Vec::new();
        let mut start = 0;
        for run in runs {
            let end = start + run.text.len();
            let mut from = start;
            while from < end {
                // The end of the run may be in a word.
                while breaks.next_if(|(at, _)| *at <= from).is_some() {}
                let (to, after) = match breaks.peek() {
                    Some((at, BreakOpportunity::Mandatory)) if *at <= end => (*at, After::End),
                    Some((at, BreakOpportunity::Allowed)) if *at <= end => (*at, After::Free),
                    _ => (end, After::Joined),
                };
                let part = text.get(from..to).unwrap_or_default();
                self.add_part(&mut boxes, part, run.look, after, (width, is_heading));
                from = to;
            }
            start = end;
        }
        boxes
    }

    fn add_part(
        &mut self,
        boxes: &mut Vec<Box>,
        part: &str,
        look: Look,
        mut after: After,
        (width, is_heading): (f32, bool),
    ) {
        let size = self.settings.size * look.size;
        let word = part.trim_end_matches([' ', '\n']);
        let style = self.fonts.style(word, look, size, self.settings.weight);
        let raised = match look.raised {
            1.. => size * 0.5,
            0 => 0.0,
            _ => size * -0.2,
        };
        let spaces = part.matches(' ').count();
        let space = if spaces > 0 {
            self.fonts.shape(" ", style).width
        } else {
            0.0
        };
        let syllables = match self.language {
            Some(language) if !is_heading => syllables(word, language),
            _ => vec![word],
        };
        let hyphen = self.fonts.shape("-", style).width;
        // The book tells where this one can be cut.
        if word.ends_with('\u{ad}') && after == After::Free {
            after = if self.settings.cuts_words && !is_heading {
                After::Cut(hyphen)
            } else {
                After::Joined
            };
        }
        let count = syllables.len();
        for (index, syllable) in syllables.into_iter().enumerate() {
            let is_last = index + 1 == count;
            let rest = if is_last { part.len() - word.len() } else { 0 };
            // One that is wider than the line goes on below.
            let mut syllable = syllable;
            loop {
                let (start, end) = syllable.split_at(self.fitting(syllable, style, width));
                if end.is_empty() {
                    break;
                }
                boxes.push(Box {
                    style,
                    raised,
                    shaped: self.fonts.shape(start, style),
                    characters: start.chars().count(),
                    space: 0.0,
                    after: After::Free,
                });
                syllable = end;
            }
            boxes.push(Box {
                style,
                raised,
                shaped: self.fonts.shape(syllable, style),
                characters: syllable.chars().count() + rest,
                space: if is_last { space } else { 0.0 },
                after: if is_last { after } else { After::Cut(hyphen) },
            });
        }
    }

    /// How much of a word fits on a line, in bytes: a character at least.
    fn fitting(&mut self, word: &str, style: Style, width: f32) -> usize {
        if word.len() < LONG_WORD && self.fonts.shape(word, style).width <= width {
            return word.len();
        }
        let mut taken = 0.0;
        for (at, character) in word.char_indices() {
            let letter = character.encode_utf8(&mut [0; 4]).to_owned();
            taken += self.fonts.shape(&letter, style).width;
            if at > 0 && taken > width {
                return at;
            }
        }
        word.len()
    }
}

/// The parts of a word between which it can be cut, with what is around it.
fn syllables(word: &str, language: Lang) -> Vec<&str> {
    let whole = || vec![word];
    let is_letter = |it: char| it.is_alphabetic();
    let (Some(start), Some(last)) = (word.find(is_letter), word.rfind(is_letter)) else {
        return whole();
    };
    let end = last + word[last..].chars().next().map_or(0, char::len_utf8);
    let mut letters = &word[start..end];
    let mut from = start;
    // As in "l'aventure".
    if let Some(at) = letters.rfind(['\'', '\u{2019}']) {
        let skipped = letters[at..].chars().next().map_or(0, char::len_utf8);
        letters = &letters[at + skipped..];
        from += at + skipped;
    }
    if letters.chars().count() < SHORTEST_CUT || !letters.chars().all(is_letter) {
        return whole();
    }
    let mut parts = Vec::new();
    let mut at = 0;
    let mut place = from;
    for syllable in hypher::hyphenate(letters, language) {
        place += syllable.len();
        if place < from + letters.len() {
            parts.push(&word[at..place]);
            at = place;
        }
    }
    parts.push(&word[at..]);
    parts
}

/// Chooses where the lines of a paragraph end, so that the spaces of all of them
/// are as even as can be.
fn cut(boxes: &[Box], width: f32, indent: f32) -> Vec<Cut> {
    /// The end of a line, from the best way to come there.
    struct End {
        cost: f32,
        before: usize,
        /// The first box after it.
        next: usize,
    }
    // What the first `n` boxes take, and how many spaces they have.
    let mut sums = vec![(0.0_f32, 0_usize)];
    for it in boxes {
        let (taken, spaces) = sums.last().copied().unwrap_or_default();
        let is_space = usize::from(it.space > 0.0);
        sums.push((taken + it.shaped.width + it.space, spaces + is_space));
    }
    let line = |from: usize, to: usize| {
        let last = &boxes[to - 1];
        let (start, spaces_before) = sums[from];
        let (end, spaces) = sums[to];
        let is_space = usize::from(last.space > 0.0);
        let hyphen = match last.after {
            After::Cut(hyphen) => hyphen,
            _ => 0.0,
        };
        let indent = if from == 0 { indent } else { 0.0 };
        Cut {
            boxes: from..to,
            // The last space goes into the side.
            room: width - indent - (end - start - last.space + hyphen),
            spaces: spaces - spaces_before - is_space,
        }
    };

    let space = boxes.iter().map(|it| it.space).fold(0.0, f32::max);
    let mut ends = vec![End {
        cost: 0.0,
        before: 0,
        next: 0,
    }];
    // Those that a line can still start after.
    let mut oldest = 0;
    for (at, it) in boxes.iter().enumerate() {
        let to = at + 1;
        let is_end = to == boxes.len() || it.after == After::End;
        if it.after == After::Joined && !is_end {
            continue;
        }
        oldest = oldest.max(ends.len().saturating_sub(MOST_ENDS));
        let mut best: Option<End> = None;
        for (before, end) in ends.iter().enumerate().skip(oldest) {
            if end.next >= to {
                continue;
            }
            let cut = line(end.next, to);
            let spaces = count(cut.spaces);
            if cut.room < -spaces * space * SHRINK {
                // It only gets longer from there, but for the hyphen.
                let hyphen = match it.after {
                    After::Cut(hyphen) => hyphen,
                    _ => 0.0,
                };
                if before == oldest && cut.room + hyphen < -spaces * space * SHRINK {
                    oldest += 1;
                }
                continue;
            }
            let stretch = if spaces > 0.0 {
                cut.room / (spaces * space)
            } else {
                cut.room / space.max(1.0) * 2.0
            };
            let mut cost = if is_end && stretch >= 0.0 {
                0.0
            } else if stretch < 0.0 {
                1.0 + 100.0 * (stretch * 3.0).abs().powi(3)
            } else {
                1.0 + 100.0 * stretch.powi(3)
            };
            if matches!(it.after, After::Cut(_)) && to != boxes.len() {
                cost += 120.0;
                // Two hyphens above one another.
                let above = end.next.checked_sub(1).and_then(|it| boxes.get(it));
                if above.is_some_and(|it| matches!(it.after, After::Cut(_))) {
                    cost += 100.0;
                }
            }
            let cost = end.cost + cost;
            if best.as_ref().is_none_or(|best| cost < best.cost) {
                best = Some(End {
                    cost,
                    before,
                    next: to,
                });
            }
        }
        match best {
            Some(end) => ends.push(end),
            // Nothing fits: what cannot be cut is wider than the line.
            None if ends.len() <= oldest || is_end => {
                let before = ends.len() - 1;
                ends.push(End {
                    cost: ends[before].cost,
                    before,
                    next: to,
                });
                oldest = before + 1;
            }
            None => {}
        }
        if it.after == After::End {
            oldest = ends.len() - 1;
        }
    }

    let mut cuts = Vec::new();
    let mut at = ends.len() - 1;
    while at > 0 {
        let end = &ends[at];
        cuts.push(line(ends[end.before].next, end.next));
        at = end.before;
    }
    cuts.reverse();
    cuts
}

/// Whether a page can end before a line: a heading stays with its text, and no
/// line of a paragraph is alone on a page.
fn can_end_before(lines: &[Line], at: usize) -> bool {
    let (Some(above), Some(line)) = (
        at.checked_sub(1).and_then(|it| lines.get(it)),
        lines.get(at),
    ) else {
        return true;
    };
    let is_alone = line.index == 1 || line.index > 0 && line.is_last;
    !above.is_heading && !is_alone
}

fn pages(lines: &[Line], height: f32) -> Vec<Range<usize>> {
    /// How many lines a page gives up at most to end where it should.
    const MOST_LEFT: usize = 4;
    let mut pages = Vec::new();
    let mut start = 0;
    let mut taken = 0.0;
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let before = if at == start { 0.0 } else { line.before };
        let is_full = taken + before + line.height > height + 0.5;
        if at > start && (is_full || line.starts_page) {
            let mut end = at;
            if !line.starts_page {
                let nearest = at.saturating_sub(MOST_LEFT).max(start + 1);
                let good = (nearest..=at).rev().find(|it| can_end_before(lines, *it));
                end = good.unwrap_or(at);
            }
            pages.push(start..end);
            (start, at, taken) = (end, end, 0.0);
            continue;
        }
        taken += before + line.height;
        at += 1;
    }
    // One without a line is a page too: a book may have it for its cover.
    if start < lines.len() || pages.is_empty() {
        pages.push(start..lines.len());
    }
    pages
}
