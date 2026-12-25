//! Draws a page of a book: `page BOOK SIZE PLACE PICTURE FONT…`, where the place is
//! a fraction of the book, or `#` and the number of a line of its contents.

use std::fs::{self, File};
use std::sync::Arc;
use std::time::Instant;

use hearth_novel::draw::{Pen, draw};
use hearth_novel::epub::Epub;
use hearth_novel::fonts::Fonts;
use hearth_novel::layout::{Settings, Sheet, lay};
use hearth_novel::place::Lengths;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [book, size, place, picture, files @ ..] = arguments.as_slice() else {
        return Err("page BOOK SIZE PLACE PICTURE FONT…".into());
    };
    let files: Result<Vec<Arc<[u8]>>, _> =
        files.iter().map(|it| fs::read(it).map(Arc::from)).collect();
    let mut fonts = Fonts::new(files?).ok_or("no typeface")?;
    let start = Instant::now();
    let mut epub = Epub::open(File::open(book)?)?;
    println!("{:#?}\n{:?}", epub.about, start.elapsed());
    for entry in &epub.contents {
        println!("{:1$}{2}", "", entry.depth * 2, entry.title);
    }

    let sheet = Sheet {
        width: 1236,
        height: 1648,
        sides: 110.0,
        top: 90.0,
        bottom: 110.0,
    };
    let settings = Settings {
        size: size.parse()?,
        line: 1.45,
        is_justified: true,
        cuts_words: true,
        weight: 400.0,
    };
    let language = epub.about.language.clone();
    let start = Instant::now();
    let mut chapters = Vec::new();
    for part in 0..epub.parts.len() {
        chapters.push(epub.chapter(part)?);
    }
    println!("read in {:?}", start.elapsed());
    let lengths = Lengths(chapters.iter().map(|it| it.length).collect());
    let start = Instant::now();
    let mut pages = 0;
    for chapter in &chapters {
        let laid = lay(chapter, &mut fonts, sheet, settings, &language, || true);
        pages += laid.ok_or("stopped")?.page_count();
    }
    println!("{pages} pages in {:?}", start.elapsed());

    let (part, character) = match place.strip_prefix('#') {
        Some(line) => {
            let entry = epub.contents.get(line.parse::<usize>()?);
            let entry = entry.ok_or("no such line")?;
            let anchor = entry.anchor.as_ref();
            let at = anchor.and_then(|it| chapters[entry.part].anchors.get(it));
            (entry.part, at.copied().unwrap_or_default())
        }
        None => lengths.at(place.parse()?),
    };
    let laid = lay(
        &chapters[part],
        &mut fonts,
        sheet,
        settings,
        &language,
        || true,
    );
    let laid = laid.ok_or("stopped")?;
    let start = Instant::now();
    let page = draw(&laid, laid.page_of(character), &fonts, &mut Pen::default());
    println!("drawn in {:?}, {:?}", start.elapsed(), page.pictures);
    let mut image = image::GrayImage::from_fn(page.width, page.height, |x, y| {
        let at = y as usize * page.width as usize + x as usize;
        image::Luma([255 - page.ink[at]])
    });
    for placed in &page.pictures {
        let file = image::load_from_memory(&epub.file(&placed.name)?)?.to_luma8();
        let filter = image::imageops::FilterType::Triangle;
        let file = image::imageops::resize(&file, placed.width, placed.height, filter);
        image::imageops::overlay(&mut image, &file, placed.x.into(), placed.y.into());
    }
    image.save(picture)?;
    Ok(())
}
