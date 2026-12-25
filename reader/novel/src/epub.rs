//! An EPUB (<https://www.w3.org/TR/epub-33/>), version 2 or 3: a ZIP of XHTML
//! files, with one that tells about the book and in which order they are read.
//! Nothing in it is run.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Cursor, ErrorKind, Read, Seek};

use image::ImageReader;
use quick_xml::events::Event;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::style::Sheet;
use crate::text::{Chapter, Styles};
use crate::xml::{Events, attribute, said};

const CONTAINER: &str = "META-INF/container.xml";
/// What says that some files cannot be read as they are.
const ENCRYPTION: &str = "META-INF/encryption.xml";
/// The ways to hide a typeface, which leave the text as it is.
const HIDDEN_FONTS: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];
/// More than any file of a book, in bytes, and than what tells its text: a ZIP may
/// tell any size.
const LARGEST_FILE: u64 = 32 << 20;
const LARGEST_TEXT: u64 = 8 << 20;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file cannot be read: {0}")]
    File(io::Error),
    #[error("the book is protected")]
    Protected,
    #[error("the book is damaged: {0}")]
    Damaged(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            // What unpacks a file says so of one that is damaged.
            ErrorKind::InvalidData | ErrorKind::InvalidInput | ErrorKind::UnexpectedEof => {
                Self::Damaged(error.to_string())
            }
            _ => Self::File(error),
        }
    }
}

impl From<ZipError> for Error {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error) => error.into(),
            error => Self::Damaged(error.to_string()),
        }
    }
}

/// What a book tells about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub title: String,
    pub authors: Vec<String>,
    pub series: Option<String>,
    /// Its place in the series, as it is written.
    pub number: Option<String>,
    pub genres: Vec<String>,
    pub summary: String,
    /// As in `fr` or `en-GB`.
    pub language: String,
}

/// A line of the table of contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    /// The index of the part that it leads to.
    pub part: usize,
    /// The name of a place in it; its start without one.
    pub anchor: Option<String>,
    /// How many others it is under.
    pub depth: usize,
}

/// An open book.
pub struct Epub<R> {
    files: ZipArchive<R>,
    pub about: About,
    /// The names of the files to read, in order.
    pub parts: Vec<String>,
    /// The place of each part among all those that the book lists, from 0: some
    /// are only reached from a link. Servers count them too.
    pub numbers: Vec<usize>,
    pub contents: Vec<Entry>,
    cover: Option<String>,
    styles: HashMap<String, Sheet>,
    /// The sizes of the pictures that were met, in pixels.
    pictures: HashMap<String, Option<(u32, u32)>>,
}

/// A file that the book declares.
struct Item {
    href: String,
    kind: String,
    properties: String,
}

/// What the file that tells about a book says.
#[derive(Default)]
struct Package {
    about: About,
    items: BTreeMap<String, Item>,
    /// The ids of those to read, in order, with their places in the list.
    spine: Vec<(usize, String)>,
    /// The id of the old table of contents.
    old_contents: Option<String>,
    /// The id of the cover, as EPUB 2 tells it.
    old_cover: Option<String>,
}

/// The name of a file, from an address in another. `None` when it is not in the
/// book.
fn resolve(from: &str, address: &str) -> Option<String> {
    let address = address.split(['#', '?']).next().unwrap_or_default();
    if address.is_empty() {
        return Some(from.to_owned());
    }
    if address.contains(':') {
        return None;
    }
    let address = decode(address);
    let mut path: Vec<&str> = match address.strip_prefix('/') {
        Some(_) => Vec::new(),
        None => from
            .rsplit_once('/')
            .map_or(Vec::new(), |(directory, _)| directory.split('/').collect()),
    };
    for name in address.split('/') {
        match name {
            "" | "." => {}
            ".." => drop(path.pop()),
            name => path.push(name),
        }
    }
    Some(path.join("/"))
}

/// Reads `%20` and the like.
fn decode(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let code = bytes.get(at + 1..at + 3).filter(|_| *byte == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        if let Some(code) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            decoded.push(code);
            at += 3;
        } else {
            decoded.push(*byte);
            at += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn add(into: &mut Vec<String>, value: String) {
    if !value.is_empty() && !into.contains(&value) {
        into.push(value);
    }
}

impl Package {
    fn read(xml: &str) -> Self {
        let mut package = Self::default();
        let mut text = String::new();
        let mut property = None;
        let mut series_id = None;
        let mut listed = 0;
        for event in Events::of(xml) {
            match event {
                Event::Start(tag) => {
                    text.clear();
                    match tag.local_name().as_ref() {
                        "item" => {
                            let get = |name| attribute(&tag, name);
                            if let (Some(id), Some(href)) = (get("id"), get("href")) {
                                let item = Item {
                                    href,
                                    kind: get("media-type").unwrap_or_default(),
                                    properties: get("properties").unwrap_or_default(),
                                };
                                package.items.insert(id, item);
                            }
                        }
                        "spine" => package.old_contents = attribute(&tag, "toc"),
                        // What is not `linear` is reached from a link only.
                        "itemref" => {
                            if attribute(&tag, "linear").as_deref() != Some("no") {
                                let id = attribute(&tag, "idref");
                                package.spine.extend(id.map(|id| (listed, id)));
                            }
                            listed += 1;
                        }
                        "meta" => {
                            property = attribute(&tag, "property").map(|property| {
                                (property, attribute(&tag, "refines"), attribute(&tag, "id"))
                            });
                            let content = attribute(&tag, "content");
                            match attribute(&tag, "name").as_deref() {
                                Some("cover") => package.old_cover = content,
                                Some("calibre:series") => package.about.series = content,
                                Some("calibre:series_index") => package.about.number = content,
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
                Event::End(tag) => {
                    let value = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    let about = &mut package.about;
                    match tag.local_name().as_ref() {
                        "title" if about.title.is_empty() => about.title = value,
                        "creator" => add(&mut about.authors, value),
                        "subject" => add(&mut about.genres, value),
                        "description" => about.summary = plain(&value),
                        "language" if about.language.is_empty() => about.language = value,
                        "meta" => match property.take() {
                            Some((name, _, id)) if name == "belongs-to-collection" => {
                                if about.series.is_none() {
                                    about.series = Some(value);
                                    series_id = id.map(|id| format!("#{id}"));
                                }
                            }
                            Some((name, of, _))
                                if name == "group-position"
                                    && about.number.is_none()
                                    && of.is_some()
                                    && of == series_id =>
                            {
                                about.number = Some(value);
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                    text.clear();
                }
                event => text.extend(said(&event)),
            }
        }
        // Calibre writes 1.0.
        if let Some(number) = &mut package.about.number
            && let Some(whole) = number.strip_suffix(".0")
        {
            *number = whole.to_owned();
        }
        package
    }
}

/// A summary may be written as HTML.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for event in Events::of(text) {
        match event {
            Event::End(_) => plain.push(' '),
            event => plain.extend(said(&event)),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl<R: Read + Seek> Epub<R> {
    pub fn open(file: R) -> Result<Self> {
        let mut files = ZipArchive::new(file)?;
        if is_protected(&mut files) {
            return Err(Error::Protected);
        }
        let container = read_text(&mut files, CONTAINER)?;
        let name = package_name(&container)
            .ok_or_else(|| Error::Damaged("it does not say what it holds".to_owned()))?;
        let package = Package::read(&read_text(&mut files, &name)?);
        let file_of = |id: &String| resolve(&name, &package.items.get(id)?.href);

        let parts = package.spine.iter();
        let parts = parts.filter_map(|(number, id)| Some((*number, file_of(id)?)));
        let (numbers, parts): (Vec<usize>, Vec<String>) = parts.unzip();
        if parts.is_empty() {
            return Err(Error::Damaged("there is nothing to read in it".to_owned()));
        }
        let with = |property: &str| {
            let mut items = package.items.values();
            let found = items.find(|it| it.properties.split(' ').any(|it| it == property))?;
            resolve(&name, &found.href)
        };
        let old_cover = package.old_cover.as_ref();
        let old_cover = old_cover.filter(|id| {
            let item = package.items.get(*id);
            item.is_some_and(|item| item.kind.starts_with("image/"))
        });
        let cover = with("cover-image").or_else(|| file_of(old_cover?));
        let old_contents = package.old_contents.as_ref().and_then(file_of);
        let contents = [with("nav"), old_contents].into_iter().flatten();
        let mut contents = contents.map(|name| {
            let xml = read_text(&mut files, &name).unwrap_or_default();
            read_contents(&xml, &name, &parts)
        });
        let contents = contents.find(|contents| !contents.is_empty());
        Ok(Self {
            files,
            about: package.about,
            parts,
            numbers,
            contents: contents.unwrap_or_default(),
            cover,
            styles: HashMap::new(),
            pictures: HashMap::new(),
        })
    }

    /// The picture of the cover, as its file is.
    pub fn cover(&mut self) -> Option<Vec<u8>> {
        let name = self.cover.clone()?;
        self.file(&name).ok()
    }

    /// A file of the book, such as a picture of a chapter.
    pub fn file(&mut self, name: &str) -> Result<Vec<u8>> {
        read(&mut self.files, name, LARGEST_FILE)
    }

    /// One of the parts, by its index.
    pub fn chapter(&mut self, part: usize) -> Result<Chapter> {
        let name = self.parts.get(part);
        let name = name
            .ok_or_else(|| Error::Damaged("there is no such part".to_owned()))?
            .clone();
        let xml = read_text(&mut self.files, &name)?;
        let mut sheet = Sheet::default();
        let mut known = HashSet::new();
        for styles in crate::text::styles(&xml) {
            let link = match styles {
                Styles::Own(css) => {
                    sheet.add(&Sheet::read(&css));
                    continue;
                }
                Styles::Linked(link) => resolve(&name, &link),
            };
            let Some(link) = link.filter(|link| known.insert(link.clone())) else {
                continue;
            };
            if !self.styles.contains_key(&link) {
                let css = read_text(&mut self.files, &link).unwrap_or_default();
                self.styles.insert(link.clone(), Sheet::read(&css));
            }
            if let Some(style) = self.styles.get(&link) {
                sheet.add(style);
            }
        }
        let chapter = Chapter::read(&xml, sheet, &mut |address| {
            let name = resolve(&name, address)?;
            let size = match self.pictures.get(&name) {
                Some(known) => *known,
                None => {
                    let size = picture_size(&mut self.files, &name);
                    self.pictures.insert(name.clone(), size);
                    size
                }
            };
            Some((name, size?))
        });
        chapter.ok_or_else(|| Error::Damaged("a part of it is too long".to_owned()))
    }
}

fn read<R: Read + Seek>(files: &mut ZipArchive<R>, name: &str, most: u64) -> Result<Vec<u8>> {
    let mut content = Vec::new();
    let file = files.by_name(name)?;
    if file.take(most + 1).read_to_end(&mut content)? as u64 > most {
        return Err(Error::Damaged(format!("{name} is too long")));
    }
    Ok(content)
}

fn picture_size<R: Read + Seek>(files: &mut ZipArchive<R>, name: &str) -> Option<(u32, u32)> {
    let file = read(files, name, LARGEST_FILE).ok()?;
    let picture = ImageReader::new(Cursor::new(file)).with_guessed_format();
    picture.ok()?.into_dimensions().ok()
}

/// EPUB allows UTF-16 too.
fn read_text<R: Read + Seek>(files: &mut ZipArchive<R>, name: &str) -> Result<String> {
    let content = read(files, name, LARGEST_TEXT)?;
    let wide = |read: fn([u8; 2]) -> u16| {
        let (units, _) = content[2..].as_chunks::<2>();
        let units: Vec<u16> = units.iter().map(|unit| read(*unit)).collect();
        String::from_utf16_lossy(&units)
    };
    Ok(match content.as_slice() {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, text @ ..] => String::from_utf8_lossy(text).into_owned(),
        text => String::from_utf8_lossy(text).into_owned(),
    })
}

/// Whether more than its typefaces is encrypted.
fn is_protected<R: Read + Seek>(files: &mut ZipArchive<R>) -> bool {
    let Ok(xml) = read_text(files, ENCRYPTION) else {
        return false;
    };
    let mut is_data = false;
    for event in Events::of(&xml) {
        let Event::Start(tag) = event else {
            continue;
        };
        match tag.local_name().as_ref() {
            // That of a key is not that of a file.
            "EncryptedData" => is_data = true,
            "EncryptionMethod" if is_data => {
                let method = attribute(&tag, "Algorithm").unwrap_or_default();
                if !HIDDEN_FONTS.contains(&method.as_str()) {
                    return true;
                }
                is_data = false;
            }
            _ => {}
        }
    }
    false
}

fn package_name(container: &str) -> Option<String> {
    Events::of(container).find_map(|event| match event {
        Event::Start(tag) if tag.local_name().as_ref() == "rootfile" => {
            attribute(&tag, "full-path")
        }
        _ => None,
    })
}

/// The table of contents: a list of links in XHTML, or an NCX before EPUB 3.
fn read_contents(xml: &str, name: &str, parts: &[String]) -> Vec<Entry> {
    let mut contents = Vec::new();
    let mut depth = 0_usize;
    // There are other lists: of pages, and of landmarks.
    let mut is_within = false;
    let mut title = String::new();
    let mut link = None;
    let mut keep = |title: &str, link: String, depth: usize| {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let part = resolve(name, &link).and_then(|file| parts.iter().position(|it| *it == file));
        if let Some(part) = part
            && !title.is_empty()
        {
            let anchor = link.split_once('#').map(|(_, anchor)| decode(anchor));
            contents.push(Entry {
                title,
                part,
                anchor,
                depth,
            });
        }
    };
    for event in Events::of(xml) {
        match event {
            Event::Start(tag) => match tag.local_name().as_ref() {
                "nav" => is_within = attribute(&tag, "type").is_none_or(|kind| kind == "toc"),
                "navMap" => is_within = true,
                "ol" | "navPoint" if is_within => {
                    depth += 1;
                    title.clear();
                }
                "a" if is_within => {
                    title.clear();
                    link = attribute(&tag, "href");
                }
                // It comes after the title, and before the points under it.
                "content" if is_within => {
                    if let Some(link) = attribute(&tag, "src") {
                        keep(&title, link, depth.saturating_sub(1));
                    }
                }
                _ => {}
            },
            Event::End(tag) => match tag.local_name().as_ref() {
                "nav" | "navMap" => is_within = false,
                "ol" | "navPoint" if is_within => depth = depth.saturating_sub(1),
                "a" => {
                    if let Some(link) = link.take() {
                        keep(&title, link, depth.saturating_sub(1));
                    }
                }
                _ => {}
            },
            event => title.extend(said(&event)),
        }
    }
    contents
}
