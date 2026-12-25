//! A chapter: what a file of XHTML says, as paragraphs. Places in it are counted
//! in characters, with a picture for one, so they do not depend on the page.

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};

use crate::style::{Align, Declared, Display, Element, Length, Sheet};
use crate::xml::{Events, attribute, said};

/// How a novel is set where the book does not tell.
const INDENT: Length = Length::Em(1.4);
/// More elements within one another than in any book.
const DEEPEST: usize = 256;
/// More paragraphs than in any part of a book.
const MOST_BLOCKS: usize = 100_000;
/// A paragraph that is longer than this, in characters, is read as several.
const LONGEST_BLOCK: usize = 50_000;

/// How some text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub italic: bool,
    pub bold: bool,
    /// Compared to the text of the book.
    pub size: f32,
    /// 1 above the line, and -1 below it.
    pub raised: i8,
    /// Small letters are written as small capitals.
    pub capitals: bool,
}

/// Some text that looks the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub look: Look,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// A line feed goes to the next line.
    Text(Vec<Run>),
    /// The name of its file, and its size in pixels.
    Picture(String, (u32, u32)),
    /// A line between two scenes.
    Rule,
}

/// A paragraph, or what takes the place of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Where it starts in the chapter.
    pub start: usize,
    pub content: Content,
    pub align: Align,
    /// That of the first line.
    pub indent: Length,
    /// The space that comes before it.
    pub before: Length,
    pub left: f32,
    pub right: f32,
    pub is_heading: bool,
    pub starts_page: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chapter {
    pub blocks: Vec<Block>,
    /// How long it is.
    pub length: usize,
    /// Where the places are that have a name.
    pub anchors: HashMap<String, usize>,
}

/// What an element is like, with what it takes from those around it.
#[derive(Debug, Clone, Copy)]
struct Shown {
    look: Look,
    align: Align,
    indent: Length,
    left: f32,
    right: f32,
    bottom: Length,
    is_block: bool,
    is_hidden: bool,
    is_heading: bool,
    keeps_spaces: bool,
    /// The number of the next line of an ordered list; `None` in the others.
    number: Option<usize>,
}

/// Where a chapter has its styles from.
pub(crate) enum Styles {
    /// The address of a file.
    Linked(String),
    Own(String),
}

pub(crate) fn styles(xml: &str) -> Vec<Styles> {
    let mut styles = Vec::new();
    let mut is_within = false;
    for event in Events::of(xml) {
        match &event {
            Event::Start(tag) => match tag.local_name().as_ref() {
                "link" if attribute(tag, "rel").is_some_and(|it| it == "stylesheet") => {
                    styles.extend(attribute(tag, "href").map(Styles::Linked));
                }
                "style" => {
                    is_within = true;
                    styles.push(Styles::Own(String::new()));
                }
                "body" => break,
                _ => {}
            },
            Event::End(_) => is_within = false,
            event => {
                if is_within && let Some(Styles::Own(css)) = styles.last_mut() {
                    css.extend(said(event));
                }
            }
        }
    }
    styles
}

/// How elements are shown when no rule tells.
fn usual(name: &str) -> Declared {
    let mut usual = Declared::default();
    let heading = |size| Declared {
        size: Some(size),
        bold: Some(true),
        align: Some(Align::Centre),
        indent: Some(Length::Em(0.0)),
        top: Some(Length::Em(1.0)),
        bottom: Some(Length::Em(1.0)),
        display: Some(Display::Block),
        ..Declared::default()
    };
    let around = |left, right| Declared {
        left: Some(Length::Em(left)),
        right: Some(Length::Em(right)),
        top: Some(Length::Em(1.0)),
        bottom: Some(Length::Em(1.0)),
        display: Some(Display::Block),
        ..Declared::default()
    };
    match name {
        "head" | "script" | "style" | "title" | "template" | "audio" | "video" | "object"
        | "iframe" | "form" | "math" | "rt" | "rp" => usual.display = Some(Display::Hidden),
        "h1" => usual = heading(1.6),
        "h2" => usual = heading(1.4),
        "h3" => usual = heading(1.2),
        "h4" | "h5" | "h6" => usual = heading(1.0),
        "i" | "em" | "cite" | "dfn" | "var" => usual.italic = Some(true),
        "b" | "strong" | "th" => usual.bold = Some(true),
        "small" => usual.size = Some(0.85),
        "sup" | "sub" => {
            usual.size = Some(0.7);
            usual.raised = Some(if name == "sup" { 1 } else { -1 });
        }
        "blockquote" => usual = around(2.0, 2.0),
        "ul" | "ol" => usual = around(1.5, 0.0),
        "dd" => usual = around(1.5, 0.0),
        "figure" => usual = around(0.0, 0.0),
        "figcaption" | "caption" => {
            usual.align = Some(Align::Centre);
            usual.size = Some(0.85);
            usual.display = Some(Display::Block);
        }
        "pre" => {
            usual = around(0.0, 0.0);
            usual.align = Some(Align::Start);
            usual.keeps_spaces = Some(true);
        }
        "html" | "body" | "p" | "div" | "section" | "article" | "aside" | "header" | "footer"
        | "main" | "nav" | "address" | "li" | "dl" | "dt" | "table" | "thead" | "tbody"
        | "tfoot" | "tr" | "hr" | "center" | "hgroup" | "details" | "summary" => {
            usual.display = Some(Display::Block);
        }
        _ => {}
    }
    if name == "center" {
        usual.align = Some(Align::Centre);
    }
    usual
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// How much of the width of the text a side takes, in the size of the text. A
/// share of the page is taken for that of a page of 30.
fn side(length: Option<Length>) -> f32 {
    match length {
        Some(Length::Em(em)) => em.clamp(0.0, 8.0),
        Some(Length::Share(share)) => (share * 30.0).clamp(0.0, 8.0),
        None => 0.0,
    }
}

fn is_some_space(length: Option<Length>) -> bool {
    matches!(length, Some(Length::Em(it) | Length::Share(it)) if it > 0.0)
}

fn longer(a: Length, b: Length) -> Length {
    match (a, b) {
        (Length::Em(x), Length::Em(y)) | (Length::Share(x), Length::Share(y)) if y > x => b,
        (Length::Em(x), Length::Share(_)) if x <= 0.0 => b,
        _ => a,
    }
}

impl Shown {
    const ROOT: Self = Self {
        look: Look {
            italic: false,
            bold: false,
            size: 1.0,
            raised: 0,
            capitals: false,
        },
        align: Align::Text,
        indent: INDENT,
        left: 0.0,
        right: 0.0,
        bottom: Length::Em(0.0),
        is_block: true,
        is_hidden: false,
        is_heading: false,
        keeps_spaces: false,
        number: None,
    };

    /// What an element in this one is like.
    fn within(&self, name: &str, said: &Declared) -> Self {
        let mut shown = *self;
        let look = &mut shown.look;
        look.italic = said.italic.unwrap_or(look.italic);
        look.bold = said.bold.unwrap_or(look.bold);
        look.capitals = said.capitals.unwrap_or(look.capitals);
        look.raised = said.raised.unwrap_or(look.raised);
        // The reader chooses that of the whole book.
        if !matches!(name, "html" | "body") {
            look.size = (look.size * said.size.unwrap_or(1.0)).clamp(0.5, 3.0);
        }
        shown.align = said.align.unwrap_or(shown.align);
        shown.indent = said.indent.unwrap_or(shown.indent);
        shown.keeps_spaces = said.keeps_spaces.unwrap_or(shown.keeps_spaces);
        shown.is_hidden |= said.display == Some(Display::Hidden);
        shown.is_heading |= is_heading(name);
        shown.is_block = said.display == Some(Display::Block);
        shown.bottom = Length::Em(0.0);
        if shown.is_block {
            shown.left = (shown.left + side(said.left)).min(12.0);
            shown.right = (shown.right + side(said.right)).min(12.0);
            shown.bottom = said.bottom.unwrap_or(shown.bottom);
            // Paragraphs are told apart by a space or by an indent.
            if name == "p" && said.indent.is_none() && is_some_space(said.top.or(said.bottom)) {
                shown.indent = Length::Em(0.0);
            }
        }
        if matches!(name, "ul" | "ol") {
            shown.number = (name == "ol").then_some(1);
        }
        shown
    }
}

/// Finds the file and the size of a picture from its address.
type Pictures<'a> = dyn FnMut(&str) -> Option<(String, (u32, u32))> + 'a;

struct Builder<'a> {
    chapter: Chapter,
    sheet: Sheet,
    pictures: &'a mut Pictures<'a>,
    around: Vec<Element>,
    shown: Vec<Shown>,
    /// How many elements are open that are too deep to be looked at.
    too_deep: usize,
    /// What comes before the next text, in a list.
    marker: Option<String>,
    /// The paragraph that is being read.
    runs: Vec<Run>,
    /// How long it is.
    length: usize,
    /// The space to leave before the next one.
    before: Length,
    starts_page: bool,
    /// Whether the next one comes after a heading, or is the first.
    is_first: bool,
}

impl Chapter {
    /// `None` when it is longer than any.
    pub(crate) fn read<'a>(
        xml: &str,
        sheet: Sheet,
        pictures: &'a mut Pictures<'a>,
    ) -> Option<Self> {
        let mut builder = Builder {
            chapter: Self::default(),
            sheet,
            pictures,
            around: Vec::new(),
            shown: Vec::new(),
            too_deep: 0,
            marker: None,
            runs: Vec::new(),
            length: 0,
            before: Length::Em(0.0),
            starts_page: false,
            is_first: true,
        };
        for event in Events::of(xml) {
            match event {
                Event::Start(tag) => builder.open(&tag),
                Event::End(tag) => builder.close(tag.local_name().as_ref()),
                event => {
                    if let Some(text) = said(&event) {
                        builder.say(&text);
                    }
                }
            }
            if builder.chapter.blocks.len() > MOST_BLOCKS {
                return None;
            }
        }
        builder.end_block();
        Some(builder.chapter)
    }

    /// Some of its text from a place.
    pub fn words(&self, from: usize, count: usize) -> String {
        self.characters().skip(from).take(count).collect()
    }

    /// Where these words are, nearest to a place.
    pub fn find(&self, words: &str, near: usize) -> Option<usize> {
        let words: Vec<char> = words.chars().collect();
        let text: Vec<char> = self.characters().collect();
        if words.is_empty() {
            return None;
        }
        let found = text.windows(words.len()).enumerate();
        let found = found.filter(|(_, part)| *part == words.as_slice());
        found.map(|(at, _)| at).min_by_key(|at| at.abs_diff(near))
    }

    fn characters(&self) -> impl Iterator<Item = char> {
        self.blocks.iter().flat_map(|block| {
            let (runs, other) = match &block.content {
                Content::Text(runs) => (runs.as_slice(), None),
                _ => (&[][..], Some('\u{fffc}')),
            };
            let text = runs.iter().flat_map(|run| run.text.chars());
            text.chain(other)
        })
    }
}

impl Builder<'_> {
    fn now(&self) -> Shown {
        self.shown.last().copied().unwrap_or(Shown::ROOT)
    }

    fn here(&self) -> usize {
        self.chapter.length + self.length
    }

    fn open(&mut self, tag: &BytesStart<'_>) {
        if self.shown.len() >= DEEPEST {
            self.too_deep += 1;
            return;
        }
        let element = Element {
            name: tag.local_name().as_ref().to_ascii_lowercase(),
            id: attribute(tag, "id"),
            classes: attribute(tag, "class")
                .map(|it| it.split_whitespace().map(str::to_owned).collect())
                .unwrap_or_default(),
        };
        let around = self.now();
        let mut said = usual(&element.name);
        said.add(&self.sheet.about(&element, &self.around));
        if let Some(style) = attribute(tag, "style") {
            said.add(&Declared::read(&style));
        }
        if attribute(tag, "hidden").is_some() {
            said.display = Some(Display::Hidden);
        }
        let shown = around.within(&element.name, &said);
        if shown.is_block && !shown.is_hidden {
            self.end_block();
            self.before = longer(self.before, said.top.unwrap_or(Length::Em(0.0)));
            self.starts_page |= said.starts_page == Some(true);
        }
        let names = [element.id.clone(), attribute(tag, "name")];
        for name in names.into_iter().flatten() {
            let here = self.here();
            self.chapter.anchors.entry(name).or_insert(here);
        }
        let name = element.name.clone();
        self.shown.push(shown);
        self.around.push(element);
        if shown.is_hidden {
            return;
        }
        match name.as_str() {
            "br" => {
                self.trim_end(&[' ']);
                self.push("\n");
            }
            "hr" => self.add(Content::Rule),
            "img" | "image" => {
                let address = attribute(tag, "src").or_else(|| attribute(tag, "href"));
                let picture = address.and_then(|address| (self.pictures)(&address));
                if let Some((name, size)) = picture {
                    self.end_block();
                    self.add(Content::Picture(name, size));
                }
            }
            "td" | "th" => self.say(" "),
            "li" => {
                let list = self.shown.iter_mut().rev().nth(1);
                let number = list.and_then(|list| list.number.as_mut()).map(|number| {
                    *number += 1;
                    *number - 1
                });
                let marker = number.map_or("•\u{a0}".to_owned(), |it| format!("{it}.\u{a0}"));
                self.marker = Some(marker);
            }
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        if self.too_deep > 0 {
            self.too_deep -= 1;
            return;
        }
        // An end that nothing starts is passed over, and one closes what was left
        // open in it.
        let name = name.to_ascii_lowercase();
        let Some(at) = self.around.iter().rposition(|it| it.name == name) else {
            return;
        };
        if name == "li" {
            self.marker = None;
        }
        while self.around.len() > at {
            self.around.pop();
            let Some(shown) = self.shown.pop() else {
                return;
            };
            if shown.is_block && !shown.is_hidden {
                // What is in it is shown as it is.
                self.shown.push(shown);
                self.end_block();
                self.shown.pop();
                self.before = longer(self.before, shown.bottom);
            }
        }
    }

    fn say(&mut self, text: &str) {
        let shown = self.now();
        if shown.is_hidden {
            return;
        }
        let keeps_spaces = shown.keeps_spaces;
        let mut plain = String::new();
        let before = self.runs.last().and_then(|run| run.text.chars().last());
        let mut is_space = before.is_none_or(|it| matches!(it, ' ' | '\n'));
        for character in text.chars() {
            match character {
                '\t' if keeps_spaces => plain.push_str("\u{a0}\u{a0}\u{a0}\u{a0}"),
                ' ' if keeps_spaces => plain.push('\u{a0}'),
                ' ' | '\n' | '\r' | '\t' if !keeps_spaces => {
                    if !is_space {
                        plain.push(' ');
                    }
                    is_space = true;
                }
                character => {
                    plain.push(character);
                    is_space = false;
                }
            }
            if plain.len() > LONGEST_BLOCK {
                self.push(&plain);
                plain.clear();
            }
        }
        self.push(&plain);
    }

    fn push(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let marker = self.marker.take().unwrap_or_default();
        let text = marker + text;
        if self.length > LONGEST_BLOCK {
            self.end_block();
        }
        self.length += text.chars().count();
        let look = self.now().look;
        match self.runs.last_mut() {
            Some(run) if run.look == look => run.text.push_str(&text),
            _ => self.runs.push(Run { text, look }),
        }
    }

    /// Takes these characters away from the end.
    fn trim_end(&mut self, these: &[char]) {
        while let Some(run) = self.runs.last_mut() {
            let kept = run.text.trim_end_matches(these).len();
            self.length -= run.text[kept..].chars().count();
            run.text.truncate(kept);
            if !run.text.is_empty() {
                return;
            }
            self.runs.pop();
        }
    }

    fn end_block(&mut self) {
        self.trim_end(&[' ', '\n']);
        self.length = 0;
        let has_words = self
            .runs
            .iter()
            .any(|run| run.text.contains(|it: char| !it.is_whitespace()));
        let runs = std::mem::take(&mut self.runs);
        // Some leave an empty paragraph for a space.
        if has_words {
            self.add(Content::Text(runs));
        } else if !runs.is_empty() {
            self.before = longer(self.before, Length::Em(1.0));
        }
    }

    fn add(&mut self, content: Content) {
        let shown = self.now();
        let length = match &content {
            Content::Text(runs) => runs.iter().map(|run| run.text.chars().count()).sum(),
            Content::Picture(..) | Content::Rule => 1,
        };
        let is_text = matches!(content, Content::Text(_));
        self.chapter.blocks.push(Block {
            start: self.chapter.length,
            content,
            align: shown.align,
            indent: if self.is_first {
                Length::Em(0.0)
            } else {
                shown.indent
            },
            before: std::mem::replace(&mut self.before, Length::Em(0.0)),
            left: shown.left,
            right: shown.right,
            is_heading: shown.is_heading,
            starts_page: std::mem::take(&mut self.starts_page),
        });
        self.is_first = shown.is_heading || !is_text;
        self.chapter.length += length;
    }
}
