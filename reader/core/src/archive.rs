//! A book in a file: the pictures of a CBZ or a CBR, those of a directory, the
//! pages of a PDF, or an EPUB.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};

use image::ImageReader;
use quick_xml::events::Event;
use rar_reader::{Format, Limits, Method, Unsupported};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::naming;
use crate::novel::{self, Text};
use crate::shelf::{self, Error, Flow, Pages, Result, Size};

/// The extensions of the files that are books, in small letters: their pages are
/// pictures, or a text.
const COMICS: [&str; 5] = ["cbz", "zip", "cbr", "rar", "pdf"];
const NOVEL: &str = "epub";
/// The start of a RAR file. What a file is called does not tell: many CBR are
/// ZIP files.
const RAR: &[u8] = b"Rar!\x1a\x07";
const ZIP: &[u8] = b"PK";
/// Something else may come before it, in the first bytes.
const PDF: &[u8] = b"%PDF-";
const START: u64 = 1024;
const PICTURES: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];
/// What tells about a book, among its pictures.
const ABOUT: &str = "comicinfo.xml";
/// Larger than any page, in bytes: an archive may tell any size.
const LARGEST_FILE: u64 = 256 << 20;
/// How much of the file of a page is read for its size, in bytes: a little first, which
/// is enough for most, or a book of hundreds of pages would be read almost whole; then
/// more, as there may be a preview, a profile and notes before it.
const HEADS: [u64; 2] = [16 << 10, 1 << 20];

/// What a book tells about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub authors: Vec<String>,
    pub genres: Vec<String>,
    pub summary: String,
    pub flow: Option<Flow>,
}

/// An open book.
pub enum Archive {
    Pictures(Pictures),
    Pdf(Pdf),
    /// Its pages are laid out by [`crate::novel`]: there is only its cover here.
    Novel(Box<Text>),
}

/// A book that another program draws.
pub struct Pdf {
    file: File,
    /// Those of its pages, once they were asked for.
    sizes: Option<Vec<Option<Size>>>,
}

/// A book that is made of files.
pub struct Pictures {
    inside: Inside,
    /// The names of its pictures, in order.
    pages: Vec<String>,
    /// The name of what tells about it.
    about: Option<String>,
}

enum Inside {
    Directory(PathBuf),
    Zip(Box<ZipArchive<Bytes>>),
    /// With where each file is, by its name.
    Rar(Box<rar_reader::Archive<Bytes>>, HashMap<String, usize>),
}

type Bytes = BufReader<Box<dyn Source>>;

/// What a book is read from.
pub trait Source: Read + Seek + Send {
    /// The whole of it, for another program.
    fn whole(&self) -> io::Result<File>;
}

impl Source for File {
    fn whole(&self) -> io::Result<File> {
        self.try_clone()
    }
}

pub fn is_book(file: &Path) -> bool {
    has_extension(file, &COMICS) || is_novel(file)
}

pub fn is_novel(file: &Path) -> bool {
    has_extension(file, &[NOVEL])
}

pub fn is_picture(file: &Path) -> bool {
    has_extension(file, &PICTURES)
}

fn has_extension(file: &Path, among: &[&str]) -> bool {
    let extension = file.extension().and_then(|it| it.to_str());
    extension.is_some_and(|it| among.contains(&it.to_ascii_lowercase().as_str()))
}

/// What systems put beside the files of the user.
pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.') || name == "__MACOSX"
}

impl From<ZipError> for Error {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error) => Self::File(error),
            error => Self::Damaged(error.to_string()),
        }
    }
}

impl From<rar_reader::Error> for Error {
    fn from(error: rar_reader::Error) -> Self {
        match error {
            rar_reader::Error::Io(error) => Self::File(error),
            // A book in several files is of a kind that is not read either.
            rar_reader::Error::Unsupported(_)
            | rar_reader::Error::Limit(_)
            | rar_reader::Error::MissingVolume(_)
            | rar_reader::Error::NotFirstVolume => Self::Unsupported(error.to_string()),
            error => Self::Damaged(error.to_string()),
        }
    }
}

impl From<hearth_reader_pdf::Error> for Error {
    fn from(error: hearth_reader_pdf::Error) -> Self {
        match error {
            hearth_reader_pdf::Error::Program(error) => Self::File(error),
            hearth_reader_pdf::Error::Protected => Self::Unsupported(error.to_string()),
            hearth_reader_pdf::Error::Damaged(_) => Self::Damaged(error.to_string()),
        }
    }
}

/// The program that draws a PDF. Android only runs what is installed with the
/// libraries, whose place the activity gives.
#[cfg(target_os = "android")]
fn drawer() -> io::Result<PathBuf> {
    let libraries = std::env::var_os("HEARTH_LIBRARIES").ok_or(io::ErrorKind::NotFound)?;
    let name = format!("lib{}.so", hearth_reader_pdf::PROGRAM);
    Ok(PathBuf::from(libraries).join(name))
}

/// The program that draws a PDF is installed beside this one.
#[cfg(not(target_os = "android"))]
fn drawer() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(hearth_reader_pdf::PROGRAM))
}

/// RAR files from Windows may have its separator.
fn path_of(entry: &rar_reader::Entry) -> String {
    entry.name.replace('\\', "/")
}

/// Takes the start of a file, and fails after it.
struct Start {
    bytes: Vec<u8>,
    most: usize,
}

impl Write for Start {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(self.most - self.bytes.len());
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A page, apart from its book: others can use the book while it is drawn.
pub enum Page {
    Read(Vec<u8>),
    Undrawn(File, usize),
}

impl Page {
    /// The file of its picture.
    pub fn picture(self) -> Result<Vec<u8>> {
        match self {
            Self::Read(file) => Ok(file),
            Self::Undrawn(pdf, index) => Ok(hearth_reader_pdf::page(&drawer()?, &pdf, index)?),
        }
    }
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        if is_novel(path) {
            let text = novel::open(Box::new(File::open(path)?))?;
            return Ok(Self::Novel(Box::new(text)));
        }
        if !path.is_dir() {
            return Self::of(File::open(path)?);
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            // Something else than a file may never be read to its end.
            if entry.file_type()?.is_file() {
                names.extend(entry.file_name().into_string().ok());
            }
        }
        let inside = Inside::Directory(path.to_owned());
        Ok(Self::Pictures(Pictures::new(inside, names)))
    }

    /// The book that this file holds.
    pub fn of(mut file: impl Source + 'static) -> Result<Self> {
        let mut start = Vec::new();
        file.by_ref().take(START).read_to_end(&mut start)?;
        file.rewind()?;
        let mut parts = start.windows(PDF.len());
        if !start.starts_with(ZIP) && parts.any(|part| part == PDF) {
            return Ok(Self::Pdf(Pdf {
                file: file.whole()?,
                sizes: None,
            }));
        }
        let file: Bytes = BufReader::new(Box::new(file));
        if start.starts_with(RAR) {
            return Pictures::of_rar(file).map(Self::Pictures);
        }
        let archive = ZipArchive::new(file)?;
        let names = archive.file_names().flatten().map(Cow::into_owned);
        let names = names.collect();
        let inside = Inside::Zip(Box::new(archive));
        Ok(Self::Pictures(Pictures::new(inside, names)))
    }

    /// What it shows before its first picture is read.
    pub fn describe(&mut self) -> Result<Pages> {
        let outline = self.outline()?;
        Ok(match self {
            Self::Pictures(pictures) => Pages {
                sizes: pictures.sizes(),
                ..outline
            },
            Self::Pdf(_) | Self::Novel(_) => outline,
        })
    }

    /// The same without the sizes of the pages where they take a part of each file.
    pub fn outline(&mut self) -> Result<Pages> {
        let (sizes, flow) = match self {
            Self::Pictures(pictures) => (vec![None; pictures.pages.len()], pictures.about()?.flow),
            Self::Pdf(pdf) => (pdf.sizes()?.to_vec(), None),
            Self::Novel(_) => (vec![None; novel::PAGES], None),
        };
        if sizes.is_empty() {
            return Err(Error::Damaged("there is no picture in it".to_owned()));
        }
        Ok(Pages {
            sizes,
            flow,
            version: None,
        })
    }

    pub fn page_count(&mut self) -> Result<usize> {
        Ok(match self {
            Self::Pictures(pictures) => pictures.pages.len(),
            Self::Pdf(pdf) => pdf.sizes()?.len(),
            Self::Novel(_) => novel::PAGES,
        })
    }

    pub fn page(&mut self, index: usize) -> Result<Page> {
        match self {
            Self::Pictures(pictures) => {
                let name = pictures.pages.get(index).ok_or(Error::Gone)?.clone();
                pictures.read(&name, LARGEST_FILE).map(Page::Read)
            }
            Self::Pdf(pdf) => Ok(Page::Undrawn(pdf.file.try_clone()?, index)),
            Self::Novel(text) if index == 0 => text.cover().map(Page::Read).ok_or(Error::Gone),
            Self::Novel(_) => Err(Error::Gone),
        }
    }

    /// What the book tells about itself; nothing when it does not. What a PDF tells
    /// is about the program that made it more often than about the book.
    pub fn about(&mut self) -> Result<About> {
        match self {
            Self::Pictures(pictures) => pictures.about(),
            Self::Pdf(_) => Ok(About::default()),
            Self::Novel(text) => Ok(About {
                authors: text.about.authors.clone(),
                genres: text.about.genres.clone(),
                summary: text.about.summary.clone(),
                flow: None,
            }),
        }
    }
}

impl Pdf {
    fn sizes(&mut self) -> Result<&[Option<Size>]> {
        let sizes = match self.sizes.take() {
            Some(sizes) => sizes,
            None => hearth_reader_pdf::sizes(&drawer()?, &self.file)?
                .into_iter()
                .map(|(width, height)| Size::new(width, height))
                .collect(),
        };
        Ok(self.sizes.insert(sizes))
    }
}

impl Pictures {
    fn of_rar(file: Bytes) -> Result<Self> {
        let mut limits = Limits::default();
        limits.max_entry_size = LARGEST_FILE;
        // A page may be read as many times as the reader wants.
        limits.max_total_size = u64::MAX;
        let archive = rar_reader::Archive::with_limits(file, limits)?;
        let is_old = archive.format() == Format::Rar4;
        let mut places = HashMap::new();
        for (index, entry) in archive.entries().iter().enumerate() {
            if !entry.is_file() {
                continue;
            }
            if entry.encrypted {
                return Err(rar_reader::Error::Unsupported(Unsupported::EncryptedData).into());
            }
            if is_old && entry.solid && entry.method != Method::Store {
                return Err(rar_reader::Error::Unsupported(Unsupported::Rar4Solid).into());
            }
            places.insert(path_of(entry), index);
        }
        let names = places.keys().cloned().collect();
        let mut book = Self::new(Inside::Rar(Box::new(archive), places), names);
        // Some ways to compress are only known from the file itself.
        if let Some(first) = book.pages.first().cloned()
            && let Err(error @ Error::Unsupported(_)) = book.read(&first, 1)
        {
            return Err(error);
        }
        Ok(book)
    }

    fn new(inside: Inside, mut pages: Vec<String>) -> Self {
        // Names that only differ by a zero or a capital always come the same way.
        pages.sort_by(|a, b| naming::order(a, b).then_with(|| a.cmp(b)));
        let is_about = |name: &&String| {
            let last = name.rsplit('/').next();
            last.is_some_and(|last| last.eq_ignore_ascii_case(ABOUT))
        };
        let about = pages.iter().find(is_about).cloned();
        pages.retain(|name| is_picture(Path::new(name)) && !name.split('/').any(is_hidden));
        Self {
            inside,
            pages,
            about,
        }
    }

    /// The size of each page, from the start of its file. Not in a solid RAR,
    /// where a file is only read after all those before it.
    fn sizes(&mut self) -> Vec<Option<Size>> {
        if matches!(&self.inside, Inside::Rar(archive, _) if archive.is_solid()) {
            return vec![None; self.pages.len()];
        }
        let pages = self.pages.clone();
        let mut within = |name: &str, head| size(&self.read(name, head).ok()?);
        pages
            .iter()
            .map(|name| HEADS.iter().find_map(|head| within(name, *head)))
            .collect()
    }

    fn about(&mut self) -> Result<About> {
        match self.about.clone() {
            Some(name) => Ok(about(&self.read(&name, LARGEST_FILE)?)),
            None => Ok(About::default()),
        }
    }

    /// Reads a file of the book, up to this many bytes.
    fn read(&mut self, name: &str, most: u64) -> Result<Vec<u8>> {
        let mut content = Vec::new();
        match &mut self.inside {
            Inside::Directory(directory) => File::open(directory.join(name))?
                .take(most)
                .read_to_end(&mut content)?,
            Inside::Zip(archive) => archive
                .by_name(name)?
                .take(most)
                .read_to_end(&mut content)?,
            Inside::Rar(archive, places) => {
                let index = *places.get(name).ok_or(Error::Gone)?;
                let mut start = Start {
                    bytes: Vec::new(),
                    most: usize::try_from(most).unwrap_or(usize::MAX),
                };
                let done = archive.extract(index, &mut start);
                if start.bytes.len() < start.most {
                    done?;
                }
                return Ok(start.bytes);
            }
        };
        Ok(content)
    }
}

/// `None` when it cannot be read: the page then tells when it is shown.
fn size(head: &[u8]) -> Option<Size> {
    let reader = ImageReader::new(io::Cursor::new(head)).with_guessed_format();
    let (width, height) = reader.ok()?.into_dimensions().ok()?;
    Size::new(width, height)
}

/// Reads a `ComicInfo.xml`
/// (<https://anansi-project.github.io/docs/comicinfo/documentation>), as far as
/// it is well written.
fn about(xml: &[u8]) -> About {
    let mut about = About::default();
    let mut reader = quick_xml::Reader::from_reader(xml);
    let mut within = String::new();
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                within = tag.local_name().as_ref().to_owned();
                text.clear();
            }
            Ok(Event::Text(part)) => {
                text.push_str(&part.xml10_content());
            }
            Ok(Event::CData(part)) => {
                text.push_str(&part.xml10_content());
            }
            Ok(Event::GeneralRef(entity)) => {
                if let Ok(it) = quick_xml::escape::unescape(&format!("&{};", &*entity)) {
                    text.push_str(&it);
                }
            }
            Ok(Event::End(_)) => {
                let value = text.trim();
                match within.as_str() {
                    "Writer" | "Penciller" => {
                        let names = value.split(',').map(|name| name.trim().to_owned());
                        about.authors = shelf::once_each(about.authors.into_iter().chain(names));
                    }
                    "Genre" => {
                        let names = value.split(',').map(|name| name.trim().to_owned());
                        about.genres = shelf::once_each(names);
                    }
                    "Summary" => about.summary = value.to_owned(),
                    "Manga" => {
                        about.flow = match value {
                            "YesAndRightToLeft" => Some(Flow::RightToLeft),
                            "No" => Some(Flow::LeftToRight),
                            _ => None,
                        }
                    }
                    _ => {}
                }
                within.clear();
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => return about,
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    impl<T: AsRef<[u8]> + Send> Source for io::Cursor<T> {
        fn whole(&self) -> io::Result<File> {
            let mut file = tempfile::tempfile()?;
            file.write_all(self.get_ref().as_ref())?;
            Ok(file)
        }
    }

    #[test]
    fn a_book_tells_about_itself() {
        let xml = b"<?xml version=\"1.0\"?><ComicInfo><Writer>Ada, Bo</Writer>\
            <Penciller>Bo</Penciller><Summary>Cats &amp; witches</Summary>\
            <Genre>Magic, Comedy</Genre><Manga>YesAndRightToLeft</Manga><Pages><Page Image=\"0\"/></Pages></ComicInfo>";
        let expected = About {
            authors: vec!["Ada".to_owned(), "Bo".to_owned()],
            genres: vec!["Magic".to_owned(), "Comedy".to_owned()],
            summary: "Cats & witches".to_owned(),
            flow: Some(Flow::RightToLeft),
        };
        assert_eq!(about(xml), expected);
        assert_eq!(about(b"<ComicInfo><Summary>Cut"), About::default());
        assert_eq!(about(b"\xff\xfe"), About::default());
    }

    #[test]
    fn pages_that_go_by_the_same_number_keep_their_order() -> Result<()> {
        let names = ["01.png", "1.png", "A1.png", "a1.png"];
        let mut files = names.map(str::to_owned).to_vec();
        for _ in 0..names.len() {
            files.rotate_left(1);
            let inside = Inside::Directory(PathBuf::new());
            assert_eq!(Pictures::new(inside, files.clone()).pages, names);
        }
        Ok(())
    }

    const STORED: u8 = 0x30;
    const COMPRESSED: u8 = 0x33;

    /// A RAR 4 file that holds these files as they are, but says that they have
    /// these flags and were written this way.
    fn rar(
        files: &[(&str, &[u8])],
        flags: u8,
        method: u8,
    ) -> std::result::Result<Vec<u8>, std::num::TryFromIntError> {
        let block = |start: Vec<u8>| {
            let check = crc32(&start).to_le_bytes();
            [check[..2].to_vec(), start].concat()
        };
        let mut rar = [RAR, b"\0"].concat();
        rar.extend(block(vec![0x73, 0, 0, 13, 0, 0, 0, 0, 0, 0, 0]));
        for (name, content) in files {
            let length = u32::try_from(content.len())?.to_le_bytes();
            let mut start = vec![0x74, flags, 0x80];
            start.extend(u16::try_from(32 + name.len())?.to_le_bytes());
            start.extend([length, length].concat());
            // From Unix.
            start.push(3);
            start.extend(crc32(content).to_le_bytes());
            // When, the version and the method.
            start.extend([0, 0, 0x21, 0, 29, method]);
            start.extend(u16::try_from(name.len())?.to_le_bytes());
            start.extend([0; 4]);
            start.extend(name.as_bytes());
            rar.extend(block(start));
            rar.extend(*content);
        }
        Ok(rar)
    }

    fn crc32(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(u32::MAX, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xEDB8_8320 * (crc & 1))
            })
        })
    }

    #[test]
    fn a_cbr_is_read_as_a_cbz_is() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let picture = |width| -> image::ImageResult<Vec<u8>> {
            let mut file = io::Cursor::new(Vec::new());
            image::GrayImage::new(width, 30).write_to(&mut file, image::ImageFormat::Png)?;
            Ok(file.into_inner())
        };
        let (first, second) = (picture(10)?, picture(20)?);
        let about = b"<ComicInfo><Manga>YesAndRightToLeft</Manga></ComicInfo>";
        let files: [(&str, &[u8]); 4] = [
            ("Blake\\p10.png", &second),
            ("Blake\\p2.png", &first),
            ("Blake\\cut.png", b"not a picture"),
            ("ComicInfo.xml", about),
        ];
        let mut book = Archive::of(io::Cursor::new(rar(&files, 0, STORED)?))?;
        let pages = book.describe()?;
        let sizes = [None, Size::new(10, 30), Size::new(20, 30)];
        assert_eq!(pages.sizes, sizes);
        assert_eq!(pages.flow, Some(Flow::RightToLeft));
        assert_eq!(book.page(1)?.picture()?, first);
        assert_eq!(book.page(2)?.picture()?, second);
        let Archive::Pictures(mut book) = book else {
            return Err("not made of pictures".into());
        };
        assert_eq!(book.read("Blake/p2.png", 8)?, first[..8]);
        Ok(())
    }

    /// A file that counts how much of it is read.
    struct Counted(io::Cursor<Vec<u8>>, Arc<AtomicUsize>);

    impl Read for Counted {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            let count = self.0.read(into)?;
            self.1.fetch_add(count, Ordering::Relaxed);
            Ok(count)
        }
    }

    impl Seek for Counted {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.0.seek(to)
        }
    }

    impl Source for Counted {
        fn whole(&self) -> io::Result<File> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }

    #[test]
    fn the_sizes_of_the_pages_take_little_of_each_file()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        const LARGE: usize = 1 << 20;
        let mut picture = io::Cursor::new(Vec::new());
        image::GrayImage::new(10, 30).write_to(&mut picture, image::ImageFormat::Jpeg)?;
        let (start, rest) = picture.get_ref().split_at(2);
        // An application segment, which comes before the size.
        let notes = [&[0xff, 0xe1, 0xea, 0x62][..], &[0; 60_000]].concat();
        let whole = [start, rest, &vec![0; LARGE]].concat();
        let noted = [start, &notes, rest, &vec![0; LARGE]].concat();

        let mut book = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let stored = zip::CompressionMethod::Stored;
        let options = zip::write::SimpleFileOptions::default().compression_method(stored);
        for page in 0..20 {
            book.start_file(format!("{page}.jpg"), options)?;
            book.write_all(if page == 7 { &noted } else { &whole })?;
        }
        let read = Arc::new(AtomicUsize::new(0));
        let mut book = Archive::of(Counted(book.finish()?, Arc::clone(&read)))?;
        assert_eq!(book.describe()?.sizes, vec![Size::new(10, 30); 20]);
        assert!(read.load(Ordering::Relaxed) < 2 * LARGE);
        Ok(())
    }

    #[test]
    fn a_cbr_that_cannot_be_read_says_so_when_it_opens()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        const ENCRYPTED: u8 = 0x04;
        const SOLID: u8 = 0x10;
        const UNKNOWN: u8 = 0x36;
        let files: [(&str, &[u8]); 1] = [("1.png", b"a page")];
        for (flags, method) in [(ENCRYPTED, STORED), (SOLID, COMPRESSED), (0, UNKNOWN)] {
            let book = Archive::of(io::Cursor::new(rar(&files, flags, method)?));
            assert!(matches!(book, Err(Error::Unsupported(_))));
        }
        assert!(Archive::of(io::Cursor::new(rar(&files, SOLID, STORED)?)).is_ok());
        // One damaged page does not hide the others.
        assert!(Archive::of(io::Cursor::new(rar(&files, 0, COMPRESSED)?)).is_ok());
        Ok(())
    }

    #[test]
    fn compressed_cbr_are_read_in_any_order() -> Result<()> {
        let old: &[u8] = include_bytes!("../tests/rar/compressed.rar");
        let solid: &[u8] = include_bytes!("../tests/rar/solid.rar");
        for file in [old, solid] {
            let Archive::Pictures(mut book) = Archive::of(io::Cursor::new(file))? else {
                return Err(Error::Gone);
            };
            let Inside::Rar(_, places) = &book.inside else {
                return Err(Error::Gone);
            };
            let mut names: Vec<String> = places.keys().cloned().collect();
            names.sort();
            assert!(names.len() > 2);
            let read = |book: &mut Pictures, name: &String| book.read(name, LARGEST_FILE);
            let forth: Result<Vec<_>> = names.iter().map(|it| read(&mut book, it)).collect();
            let back: Result<Vec<_>> = names.iter().rev().map(|it| read(&mut book, it)).collect();
            let mut back = back?;
            back.reverse();
            assert_eq!(forth?, back);
            assert!(back.iter().all(|it| !it.is_empty()));
        }
        Ok(())
    }
}
