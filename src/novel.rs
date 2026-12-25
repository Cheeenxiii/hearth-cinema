//! The novels that are read: their text is laid out in pages here, for the screen
//! and for what the reader chose.

pub mod reading;
pub mod text;

use std::collections::{HashMap, VecDeque};
use std::io::BufReader;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use hearth_novel::draw::{self, Pen};
use hearth_novel::epub::{self, Entry, Epub};
use hearth_novel::fonts::Fonts;
use hearth_novel::layout::{self, Laid, Settings, Sheet};
use tracing::warn;

use crate::archive::Source;
use crate::picture::{self, Picture};
use crate::room::Room;
use crate::shelf::{Error, Key, Result, ShelfId};
use crate::shelves::Shelves;
use crate::state::Request;

/// A novel has no pages of its own: where the reader is in it is kept as one of so
/// many, and the first of them is 0.
pub const PAGES: usize = 1001;

/// Those of the text, the regular one first.
static TYPEFACES: [&[u8]; 2] = [
    include_bytes!("../assets/literata/Literata.ttf"),
    include_bytes!("../assets/literata/Literata-Italic.ttf"),
];

/// The part that is read, and those beside it.
const MOST_LAID: usize = 3;

pub type Text = Epub<BufReader<Box<dyn Source>>>;

/// What is known of a novel once it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    /// How many parts it has.
    pub parts: usize,
    pub contents: Vec<Entry>,
}

/// How the text is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub settings: Settings,
    pub sheet: Sheet,
}

/// What tells the pages of a part from one another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    /// The character that each page starts with. There is always one.
    pub starts: Vec<usize>,
    /// In characters.
    pub length: usize,
    /// Where the entries of the contents lead in it, by their index.
    pub entries: Vec<(usize, usize)>,
}

/// Told each part as soon as it is laid out; false when nobody listens any more.
pub type Tell = Box<dyn Fn(usize, Part) -> bool + Send>;

/// The page of a novel, by its place in a layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sight {
    pub layout: Request,
    pub part: usize,
    pub page: usize,
}

pub struct Novels {
    shelves: Arc<Shelves>,
    /// Those that are read or waited for, and what draws them once they are open.
    held: Mutex<HashMap<Key, Option<Arc<Mutex<Desk>>>>>,
    /// The last layout that was asked for: the others are given up.
    last: AtomicU64,
}

/// What draws the pages of a novel.
struct Desk {
    /// `None` while its drive may be unplugged.
    text: Option<Text>,
    language: String,
    fonts: Fonts,
    pen: Pen,
    layout: Option<(Request, Layout)>,
    /// The last parts that were asked for.
    laid: VecDeque<(usize, Arc<Laid>)>,
}

impl From<epub::Error> for Error {
    fn from(error: epub::Error) -> Self {
        match error {
            epub::Error::File(error) => Self::File(error),
            epub::Error::Protected => Self::Unsupported(error.to_string()),
            epub::Error::Damaged(_) => Self::Damaged(error.to_string()),
        }
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the file of a novel.
pub fn open(file: Box<dyn Source>) -> Result<Text> {
    Ok(Epub::open(BufReader::new(file))?)
}

fn fonts() -> Result<Fonts> {
    let files = TYPEFACES.iter().map(|file| Arc::from(*file));
    Fonts::new(files).ok_or_else(|| Error::Unsupported("there is no typeface".to_owned()))
}

impl Novels {
    pub fn new(shelves: Arc<Shelves>) -> Self {
        Self {
            shelves,
            held: Mutex::default(),
            last: AtomicU64::default(),
        }
    }

    /// Somebody will read this book, or gives it up with [`Self::close`].
    pub fn hold(&self, book: &Key) {
        lock(&self.held).entry(book.clone()).or_default();
    }

    pub fn close(&self, book: &Key) {
        lock(&self.held).remove(book);
    }

    /// The drives can be unmounted; what is laid out stays to be seen.
    pub fn let_go(&self, shelf: ShelfId) {
        let held = lock(&self.held);
        let desks = held.iter().filter(|(book, _)| book.shelf == shelf);
        for desk in desks.filter_map(|(_, desk)| desk.as_ref()) {
            lock(desk).text = None;
        }
    }

    /// Opens a book that is held.
    pub fn open(&self, book: &Key, file: Box<dyn Source>) -> Result<Outline> {
        let text = open(file)?;
        let outline = Outline {
            parts: text.parts.len(),
            contents: text.contents.clone(),
        };
        let desk = Desk {
            language: text.about.language.clone(),
            text: Some(text),
            fonts: fonts()?,
            pen: Pen::default(),
            layout: None,
            laid: VecDeque::new(),
        };
        // It may have been given up in the meantime.
        if let Some(place) = lock(&self.held).get_mut(book) {
            *place = Some(Arc::new(Mutex::new(desk)));
        }
        Ok(outline)
    }

    fn desk(&self, book: &Key) -> Result<Arc<Mutex<Desk>>> {
        let held = lock(&self.held);
        held.get(book).cloned().flatten().ok_or(Error::Unwanted)
    }

    fn file(&self, book: &Key) -> Result<Text> {
        let file = self.shelves.of(book.shelf)?.novel(&book.id)?;
        open(file.ok_or(Error::Replaced)?)
    }

    /// Lays out a whole book on a thread of its own, the part that is read first,
    /// then those beside it.
    pub fn lay(
        self: &Arc<Self>,
        request: Request,
        book: Key,
        layout: Layout,
        first: usize,
        tell: Tell,
    ) -> Result<()> {
        self.last.store(request, Ordering::Relaxed);
        {
            let desk = self.desk(&book)?;
            let mut desk = lock(&desk);
            desk.layout = Some((request, layout));
            desk.laid.clear();
        }
        let novels = Arc::clone(self);
        thread::Builder::new()
            .name("layout".to_owned())
            .spawn(move || {
                let done = novels.lay_all(request, &book, layout, first, &tell);
                if let Err(error) = done
                    && novels.is_last(request)
                {
                    warn!(%error, "the pages of a novel are not all counted");
                }
            })?;
        Ok(())
    }

    fn is_last(&self, request: Request) -> bool {
        self.last.load(Ordering::Relaxed) == request
    }

    /// It has a file of its own: the pages are drawn at the same time.
    fn lay_all(
        &self,
        request: Request,
        book: &Key,
        layout: Layout,
        first: usize,
        tell: &Tell,
    ) -> Result<()> {
        let mut text = self.file(book)?;
        let mut fonts = fonts()?;
        let language = text.about.language.clone();
        let count = text.parts.len();
        let near = [Some(first), first.checked_add(1), first.checked_sub(1)];
        let near: Vec<usize> = near
            .into_iter()
            .flatten()
            .filter(|it| *it < count)
            .collect();
        let others = (0..count).filter(|part| !near.contains(part));
        for part in near.iter().copied().chain(others) {
            let chapter = match text.chapter(part) {
                Ok(chapter) => chapter,
                Err(epub::Error::File(error)) => return Err(error.into()),
                // One that is damaged does not hide the others.
                Err(error) => {
                    warn!(%error, part, "a part of a novel is not shown");
                    let blank = Part {
                        starts: vec![0],
                        ..Part::default()
                    };
                    if !tell(part, blank) {
                        return Ok(());
                    }
                    continue;
                }
            };
            let Layout { settings, sheet } = layout;
            let goes_on = || self.is_last(request);
            let laid = layout::lay(&chapter, &mut fonts, sheet, settings, &language, goes_on);
            let laid = laid.ok_or(Error::Unwanted)?;
            let entries = text.contents.iter().enumerate();
            let entries = entries.filter(|(_, entry)| entry.part == part);
            let told = Part {
                starts: (0..laid.page_count())
                    .map(|page| laid.start(page))
                    .collect(),
                length: chapter.length,
                entries: entries
                    .map(|(index, entry)| {
                        let anchor = entry.anchor.as_ref();
                        let place = anchor.and_then(|anchor| chapter.anchors.get(anchor));
                        (index, place.copied().unwrap_or_default())
                    })
                    .collect(),
            };
            if near.contains(&part) {
                lock(&*self.desk(book)?).keep(request, part, Arc::new(laid));
            }
            if !tell(part, told) {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Draws a page, with the ink of this colour on nothing.
    pub fn draw(&self, book: &Key, sight: Sight, ink: [u8; 3], room: &Room) -> Result<Picture> {
        let desk = self.desk(book)?;
        let mut desk = lock(&desk);
        let laid = match desk.laid(sight) {
            Err(Error::File(_)) => {
                // Its drive may be there again.
                desk.text = Some(self.file(book)?);
                desk.laid(sight)?
            }
            laid => laid?,
        };
        let Desk {
            text, fonts, pen, ..
        } = &mut *desk;
        let page = draw::draw(&laid, sight.page, fonts, pen);
        let mut picture = Picture::inked(page.width, page.height, &page.ink, ink);
        for placed in &page.pictures {
            if text.is_none() {
                *text = Some(self.file(book)?);
            }
            let file = text.as_mut().and_then(|text| text.file(&placed.name).ok());
            let decoded = file.map(|file| {
                let (whole, _place) = picture::decode(&file, room)?;
                picture::fit(&whole, placed.width)
            });
            match decoded {
                Some(Ok(it)) => {
                    picture.put(&it, (placed.x, placed.y), (placed.width, placed.height));
                }
                Some(Err(error)) => warn!(%error, "a picture of a novel is not shown"),
                None => warn!("a picture of a novel is missing"),
            }
        }
        Ok(picture)
    }
}

impl Desk {
    fn keep(&mut self, request: Request, part: usize, laid: Arc<Laid>) {
        if self.layout.is_some_and(|(last, _)| last == request) {
            self.laid.retain(|(known, _)| *known != part);
            self.laid.push_back((part, laid));
            if self.laid.len() > MOST_LAID {
                self.laid.pop_front();
            }
        }
    }

    /// The part of a page, laid out again if it was a while ago.
    fn laid(&mut self, sight: Sight) -> Result<Arc<Laid>> {
        let layout = self.layout.filter(|(last, _)| *last == sight.layout);
        let (request, Layout { settings, sheet }) = layout.ok_or(Error::Unwanted)?;
        if let Some((_, laid)) = self.laid.iter().find(|(part, _)| *part == sight.part) {
            return Ok(Arc::clone(laid));
        }
        let gone = || Error::File(std::io::ErrorKind::NotFound.into());
        let chapter = match self.text.as_mut().ok_or_else(gone)?.chapter(sight.part) {
            Err(epub::Error::Damaged(_)) => Default::default(),
            chapter => chapter?,
        };
        let fonts = &mut self.fonts;
        let laid = layout::lay(&chapter, fonts, sheet, settings, &self.language, || true);
        let laid = Arc::new(laid.ok_or(Error::Unwanted)?);
        self.keep(request, sight.part, Arc::clone(&laid));
        Ok(laid)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::Path;
    use std::sync::mpsc;

    use super::text::{Sheets, Text as Choices};
    use super::*;
    use crate::copies::Store;
    use crate::drive::Drives;
    use crate::notes::Notes;
    use crate::shelf::{Cover, Progress, Shelf, Spot};
    use crate::state::DRIVES;

    type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

    const PACKAGE: &str = r##"<package xmlns:dc="dc"><metadata>
        <dc:title>Songs</dc:title><dc:creator>Blake</dc:creator><dc:language>en</dc:language>
        </metadata><manifest>
        <item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/><item id="c" href="c.xhtml"/>
        <item id="p" href="p.png" properties="cover-image"/>
        <item id="n" href="n.xhtml" properties="nav"/></manifest>
        <spine><itemref idref="a"/><itemref idref="b"/><itemref idref="c"/></spine></package>"##;
    const CONTENTS: &str = r##"<nav><ol><li><a href="b.xhtml">Two</a></li>
        <li><a href="b.xhtml#x">Three</a></li></ol></nav>"##;

    fn write_book(path: &Path) -> TestResult {
        let text = "<p>Tyger Tyger, burning bright, in the forests of the night.</p>".repeat(200);
        let marked = format!("{text}<p id=\"x\">Little lamb</p>{text}");
        let mut picture = std::io::Cursor::new(Vec::new());
        image::GrayImage::new(40, 60).write_to(&mut picture, image::ImageFormat::Png)?;
        let container = r#"<container><rootfile full-path="p.opf"/></container>"#;
        let files: [(&str, &[u8]); 7] = [
            ("META-INF/container.xml", container.as_bytes()),
            ("p.opf", PACKAGE.as_bytes()),
            ("n.xhtml", CONTENTS.as_bytes()),
            ("a.xhtml", br#"<p><img src="p.png"/></p>"#),
            ("b.xhtml", marked.as_bytes()),
            // More than any book has: it is damaged.
            ("c.xhtml", &vec![b' '; (8 << 20) + 1]),
            ("p.png", &picture.into_inner()),
        ];
        let mut book = zip::ZipWriter::new(File::create(path)?);
        for (name, content) in files {
            book.start_file(name, zip::write::SimpleFileOptions::default())?;
            book.write_all(content)?;
        }
        book.finish()?;
        Ok(())
    }

    #[test]
    fn a_novel_is_read_from_a_drive_that_comes_and_goes() -> TestResult {
        let (drive, state) = (tempfile::tempdir()?, tempfile::tempdir()?);
        let path = drive.path().join("Songs.epub");
        write_book(&path)?;
        let places = Notes::open(state.path().join("places.json"))?;
        let drives = Arc::new(Drives::new(DRIVES, places));
        drives.show(&[drive.path().to_owned()]);
        let series = drives.latest(None)?.series;
        let details = drives.details(&series[0].key.id)?;
        assert_eq!(details.authors, ["Blake"]);
        let book = details.books[0].key.clone();
        assert!(!drives.cover(&Cover::Book(book.id.clone()))?.is_empty());
        let shelves = Arc::new(Shelves::new(
            Arc::clone(&drives),
            Store::new(state.path().join("books")),
            state.path().join("read.json"),
        ));
        let novels = Arc::new(Novels::new(shelves));
        let file = || -> TestResult<_> { Ok(drives.novel(&book.id)?.ok_or("no novel")?) };

        // One that is given up while it is opened is not held.
        novels.open(&book, file()?)?;
        assert!(novels.desk(&book).is_err());
        novels.hold(&book);
        let outline = novels.open(&book, file()?)?;
        assert_eq!((outline.parts, outline.contents.len()), (3, 2));

        let layout = Sheets::new(&Choices::default(), (800.0, 600.0), 1.0, true).layout();
        let (tells, told) = mpsc::channel();
        let tell = move |part, laid| tells.send((part, laid)).is_ok();
        novels.lay(5, book.clone(), layout, 1, Box::new(tell))?;
        let laid: Vec<(usize, Part)> = told.iter().collect();
        let order: Vec<usize> = laid.iter().map(|(part, _)| *part).collect();
        assert_eq!(order, [1, 2, 0]);
        let (_, text) = &laid[0];
        assert!(text.starts.len() > 10);
        assert_eq!(text.entries, [(0, 0), (1, 200 * 57)]);
        assert_eq!(laid[1].1.starts, [0]);

        let room = Room::new(1 << 20, 1);
        let draw = |layout, part, page| {
            let sight = Sight { layout, part, page };
            novels.draw(&book, sight, [255, 0, 0], &room)
        };
        let picture = draw(5, 1, 3)?;
        assert_eq!((picture.width, picture.height), (layout.sheet.width, 600));
        let pixels = picture.rows(0, 600);
        assert!(pixels.as_chunks().0.contains(&[255, 0, 0, 255]));
        // The picture of the first part is black, and hides the paper.
        let pixels = draw(5, 0, 0)?.rows(0, 600);
        assert!(pixels.as_chunks().0.contains(&[0, 0, 0, 255]));
        // One that is damaged is empty, and those of another layout are not drawn.
        assert!(draw(5, 2, 0)?.rows(0, 600).iter().all(|it| *it == 0));
        assert!(matches!(draw(4, 1, 0), Err(Error::Unwanted)));

        // What is laid out stays to be seen without its drive.
        let away = drive.path().join("away");
        fs::rename(&path, &away)?;
        novels.let_go(DRIVES);
        draw(5, 1, 4)?;
        assert!(draw(5, 0, 0).is_err());
        fs::rename(&away, &path)?;
        draw(5, 0, 0)?;

        let spot = Some(Spot::new(1, 300, 600));
        let progress = Progress {
            page: 400,
            spot,
            ..Progress::default()
        };
        drives.mark(&book.id, progress)?;
        let kept = &drives.started()?[0];
        assert_eq!((kept.progress.spot, kept.pages), (spot, PAGES));
        novels.close(&book);
        assert!(draw(5, 1, 4).is_err());
        Ok(())
    }
}
