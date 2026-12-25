//! The part of CSS that changes how a novel reads. Colours, typefaces and exact
//! sizes are the reader's to choose, so they are not looked at, and what is not
//! understood is passed over.

use std::collections::HashMap;

/// More rules than any book has.
const MOST_RULES: usize = 4000;

/// A length that follows the size of the text, or the width of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Em(f32),
    /// From 0 to 1.
    Share(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// As the reader likes it.
    #[default]
    Text,
    Start,
    Centre,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Hidden,
    Inline,
    Block,
}

/// What a rule says; nothing of the rest.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Declared {
    pub italic: Option<bool>,
    pub bold: Option<bool>,
    pub align: Option<Align>,
    pub indent: Option<Length>,
    pub top: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub right: Option<Length>,
    /// Compared to what it is in.
    pub size: Option<f32>,
    pub display: Option<Display>,
    pub starts_page: Option<bool>,
    /// 1 above the line, and -1 below it.
    pub raised: Option<i8>,
    pub capitals: Option<bool>,
    pub keeps_spaces: Option<bool>,
}

/// An element, as far as a selector looks at it.
#[derive(Debug, Clone, Default)]
pub struct Element {
    pub name: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
}

/// What one element has to be.
#[derive(Debug, Clone, Default)]
struct Simple {
    name: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

#[derive(Debug, Clone)]
struct Rule {
    /// From the outermost element to the one that it is about.
    selector: Vec<Simple>,
    declared: Declared,
}

/// The rules of a book, in order.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    rules: Vec<Rule>,
    /// Which of them may be about an element, by what they ask of it first.
    places: HashMap<Asked, Vec<usize>>,
}

/// What a rule asks of an element.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Asked {
    Id(String),
    Class(String),
    Name(String),
    Nothing,
}

impl Simple {
    /// `None` for what depends on more than an element and those around it.
    fn read(text: &str) -> Option<Self> {
        if text.contains([':', '[', '+', '~', '\\']) {
            return None;
        }
        let mut simple = Self::default();
        let mut left = text;
        while !left.is_empty() {
            let mark = left.chars().next().filter(|it| matches!(it, '.' | '#'));
            let rest = left.get(mark.map_or(0, char::len_utf8)..)?;
            let end = rest.find(['.', '#']).unwrap_or(rest.len());
            let (name, after) = rest.split_at(end);
            match mark {
                _ if name.is_empty() => return None,
                Some('.') => simple.classes.push(name.to_owned()),
                Some(_) => simple.id = Some(name.to_owned()),
                None if name == "*" => {}
                None => simple.name = Some(name.to_ascii_lowercase()),
            }
            left = after;
        }
        Some(simple)
    }

    fn is(&self, element: &Element) -> bool {
        self.name.as_ref().is_none_or(|name| *name == element.name)
            && (self.id.is_none() || self.id == element.id)
            && self.classes.iter().all(|it| element.classes.contains(it))
    }
}

impl Rule {
    fn is_about(&self, element: &Element, around: &[Element]) -> bool {
        let Some((last, others)) = self.selector.split_last() else {
            return false;
        };
        let mut around = around.iter().rev();
        last.is(element) && others.iter().rev().all(|it| around.any(|one| it.is(one)))
    }

    fn asked(&self) -> Asked {
        let Some(last) = self.selector.last() else {
            return Asked::Nothing;
        };
        let id = last.id.clone().map(Asked::Id);
        let class = || last.classes.first().cloned().map(Asked::Class);
        let name = || last.name.clone().map(Asked::Name);
        id.or_else(class).or_else(name).unwrap_or(Asked::Nothing)
    }

    /// The more it says about the element, the more it counts.
    fn weight(&self) -> (usize, usize, usize) {
        let all = || self.selector.iter();
        (
            all().filter(|it| it.id.is_some()).count(),
            all().map(|it| it.classes.len()).sum(),
            all().filter(|it| it.name.is_some()).count(),
        )
    }
}

impl Sheet {
    pub fn read(css: &str) -> Self {
        let mut sheet = Self::default();
        let css = without_comments(css);
        let mut left = css.as_str();
        while let Some(start) = left.find(['{', ';', '}']) {
            let (head, rest) = left.split_at(start);
            if !rest.starts_with('{') {
                left = &rest[1..];
                continue;
            }
            let end = end_of_block(rest);
            let inside = &rest[1..end];
            left = rest.get(end + 1..).unwrap_or_default();
            // Those are for some screens, or for typefaces.
            if head.trim_start().starts_with('@') {
                continue;
            }
            let declared = Declared::read(inside);
            if declared == Declared::default() {
                continue;
            }
            for selector in head.split(',') {
                let selector = selector.replace('>', " ");
                let simple = selector.split_whitespace().map(Simple::read);
                if let Some(selector) = simple.collect() {
                    sheet.push(Rule { selector, declared });
                }
            }
        }
        sheet
    }

    fn push(&mut self, rule: Rule) {
        if self.rules.len() < MOST_RULES {
            let places = self.places.entry(rule.asked()).or_default();
            places.push(self.rules.len());
            self.rules.push(rule);
        }
    }

    /// Adds rules that come after these.
    pub fn add(&mut self, other: &Self) {
        for rule in &other.rules {
            self.push(rule.clone());
        }
    }

    /// What it says about an element, from what is `around` it, outermost first.
    pub fn about(&self, element: &Element, around: &[Element]) -> Declared {
        let id = element.id.clone().map(Asked::Id);
        let classes = element.classes.iter().cloned().map(Asked::Class);
        let name = Asked::Name(element.name.clone());
        let asked = id.into_iter().chain(classes).chain([name, Asked::Nothing]);
        let places = asked.filter_map(|asked| self.places.get(&asked)).flatten();
        let rules = places.filter_map(|at| Some((*at, self.rules.get(*at)?)));
        let mut rules: Vec<(usize, &Rule)> = rules
            .filter(|(_, it)| it.is_about(element, around))
            .collect();
        rules.sort_by_key(|(at, rule)| (rule.weight(), *at));
        let mut declared = Declared::default();
        for (_, rule) in rules {
            declared.add(&rule.declared);
        }
        declared
    }
}

fn without_comments(css: &str) -> String {
    let mut clean = String::new();
    let mut left = css;
    while let Some((before, after)) = left.split_once("/*") {
        clean.push_str(before);
        left = after.split_once("*/").map_or("", |(_, after)| after);
    }
    clean + left
}

/// Where the block that starts there ends.
fn end_of_block(text: &str) -> usize {
    let mut depth = 0_usize;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' if depth <= 1 => return at,
            b'}' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

fn length(value: &str) -> Option<Length> {
    let end = value.find(|it: char| it.is_ascii_alphabetic() || it == '%');
    let (number, unit) = value.split_at(end.unwrap_or(value.len()));
    let number: f32 = number.parse().ok().filter(|it: &f32| it.is_finite())?;
    Some(match unit {
        "em" | "rem" => Length::Em(number),
        "ex" => Length::Em(number / 2.0),
        "px" => Length::Em(number / 16.0),
        "pt" => Length::Em(number / 12.0),
        "%" => Length::Share(number / 100.0),
        "" if number == 0.0 => Length::Em(0.0),
        _ => return None,
    })
}

fn size(value: &str) -> Option<f32> {
    let size = match value {
        "smaller" | "small" => 0.85,
        "x-small" | "xx-small" => 0.7,
        "larger" | "large" => 1.2,
        "x-large" => 1.5,
        "xx-large" => 1.8,
        "medium" => 1.0,
        // The reader chooses that of the text.
        value if value.ends_with("rem") => return None,
        value => match length(value)? {
            Length::Em(size) if value.ends_with("em") => size,
            Length::Share(size) => size,
            Length::Em(_) => return None,
        },
    };
    Some(size.clamp(0.5, 3.0))
}

impl Declared {
    pub fn read(declarations: &str) -> Self {
        let mut declared = Self::default();
        for declaration in declarations.split(';') {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            let value = value.trim().to_ascii_lowercase();
            let value = value.trim_end_matches("!important").trim_end();
            declared.set(&name.trim().to_ascii_lowercase(), value);
        }
        declared
    }

    fn set(&mut self, name: &str, value: &str) {
        match name {
            "font-style" => {
                self.italic = match value {
                    "italic" | "oblique" => Some(true),
                    "normal" => Some(false),
                    _ => None,
                }
            }
            "font-weight" => {
                self.bold = match value {
                    "bold" | "bolder" => Some(true),
                    "normal" | "lighter" => Some(false),
                    value => value.parse::<u16>().ok().map(|weight| weight >= 600),
                }
            }
            "font-size" => self.size = size(value),
            "font-variant" | "font-variant-caps" => {
                self.capitals = Some(value.contains("small-caps"));
            }
            "text-align" => {
                self.align = match value {
                    "center" => Some(Align::Centre),
                    "right" | "end" => Some(Align::End),
                    "left" | "start" => Some(Align::Start),
                    "justify" => Some(Align::Text),
                    _ => None,
                }
            }
            "text-indent" => self.indent = length(value),
            "margin" => {
                let sides: Vec<Option<Length>> = value.split_whitespace().map(length).collect();
                let side = |index: usize| sides.get(index).copied().flatten();
                let (top, right, bottom, left) = match sides.len() {
                    1 => (0, 0, 0, 0),
                    2 => (0, 1, 0, 1),
                    3 => (0, 1, 2, 1),
                    _ => (0, 1, 2, 3),
                };
                self.top = side(top);
                self.right = side(right);
                self.bottom = side(bottom);
                self.left = side(left);
            }
            "margin-top" => self.top = length(value),
            "margin-right" => self.right = length(value),
            "margin-bottom" => self.bottom = length(value),
            "margin-left" => self.left = length(value),
            "display" => {
                self.display = Some(match value {
                    "none" => Display::Hidden,
                    value if value.starts_with("inline") => Display::Inline,
                    _ => Display::Block,
                });
            }
            "visibility" if value == "hidden" => self.display = Some(Display::Hidden),
            // It is out of the text: the numbers of the pages of a printed book.
            "position" if matches!(value, "absolute" | "fixed") => {
                self.display = Some(Display::Hidden);
            }
            "page-break-before" | "break-before" => {
                self.starts_page = Some(!matches!(value, "auto" | "avoid"));
            }
            "vertical-align" => {
                self.raised = match value {
                    "super" => Some(1),
                    "sub" => Some(-1),
                    _ => Some(0),
                }
            }
            "white-space" => self.keeps_spaces = Some(value.starts_with("pre")),
            _ => {}
        }
    }

    /// Takes what another says in its place.
    pub fn add(&mut self, other: &Self) {
        fn take<T: Copy>(mine: &mut Option<T>, other: Option<T>) {
            *mine = other.or(*mine);
        }
        take(&mut self.italic, other.italic);
        take(&mut self.bold, other.bold);
        take(&mut self.align, other.align);
        take(&mut self.indent, other.indent);
        take(&mut self.top, other.top);
        take(&mut self.bottom, other.bottom);
        take(&mut self.left, other.left);
        take(&mut self.right, other.right);
        take(&mut self.size, other.size);
        take(&mut self.display, other.display);
        take(&mut self.starts_page, other.starts_page);
        take(&mut self.raised, other.raised);
        take(&mut self.capitals, other.capitals);
        take(&mut self.keeps_spaces, other.keeps_spaces);
    }
}
