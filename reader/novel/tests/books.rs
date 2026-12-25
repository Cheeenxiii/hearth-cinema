//! Books that are made here, from their files to the picture of a page.

use std::io::{Cursor, Write};
use std::sync::Arc;

use hearth_novel::draw::{Pen, draw};
use hearth_novel::epub::{Epub, Error};
use hearth_novel::fonts::Fonts;
use hearth_novel::layout::{Settings, Sheet, lay};
use hearth_novel::place::{Lengths, Place};
use hearth_novel::text::{Block, Chapter, Content};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Book = Epub<Cursor<Vec<u8>>>;

const SHEET: Sheet = Sheet {
    width: 400,
    height: 600,
    sides: 30.0,
    top: 20.0,
    bottom: 20.0,
};
const SETTINGS: Settings = Settings {
    size: 20.0,
    line: 1.5,
    is_justified: true,
    cuts_words: true,
    weight: 400.0,
};
const CONTAINER: (&str, &str) = (
    "META-INF/container.xml",
    r#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#,
);

fn open(files: &[(&str, &[u8])]) -> TestResult<Result<Book, Error>> {
    let mut book = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        book.start_file(*name, SimpleFileOptions::default())?;
        book.write_all(content)?;
    }
    Ok(Epub::open(book.finish()?))
}

/// A book with one part, which has this body and this style.
fn chapter(body: &str, style: &str) -> TestResult<Chapter> {
    let package = r#"<package><manifest><item id="1" href="one%20part.xhtml"/></manifest>
        <spine><itemref idref="1"/></spine></package>"#;
    let part = format!(
        r#"<html><head><title>No</title><link rel="stylesheet" href="../style.css"/></head>
        <body>{body}</body></html>"#
    );
    let mut picture = Cursor::new(Vec::new());
    image::GrayImage::new(40, 30).write_to(&mut picture, image::ImageFormat::Png)?;
    let mut book = open(&[
        (CONTAINER.0, CONTAINER.1.as_bytes()),
        ("OPS/book.opf", package.as_bytes()),
        ("OPS/one part.xhtml", part.as_bytes()),
        ("OPS/boat.png", &picture.into_inner()),
        ("style.css", style.as_bytes()),
    ])??;
    Ok(book.chapter(0)?)
}

fn said(block: &Block) -> String {
    match &block.content {
        Content::Text(runs) => runs.iter().map(|run| run.text.as_str()).collect(),
        Content::Picture(name, _) => format!("[{name}]"),
        Content::Rule => "---".to_owned(),
    }
}

fn fonts() -> TestResult<Fonts> {
    let file: &[u8] = include_bytes!("../../../kit-ui/assets/manrope/Manrope.ttf");
    Ok(Fonts::new([Arc::from(file)]).ok_or("no typeface")?)
}

fn novel() -> TestResult<Chapter> {
    let paragraph = "The lighthouse keeper remembered extraordinary, incomprehensible storms. ";
    let body: String = (0..40)
        .map(|index| format!("<p>{index} {}</p>", paragraph.repeat(1 + index % 5)))
        .collect();
    chapter(&format!("<h1>One</h1>{body}"), "")
}

#[test]
fn a_book_tells_about_itself() -> TestResult {
    let package = r##"<package xmlns:dc="http://purl.org/dc/elements/1.1/"><metadata>
          <dc:title>The &amp; sea</dc:title><dc:creator>Ada</dc:creator><dc:creator>Bo</dc:creator>
          <dc:language>en-GB</dc:language><dc:subject>Sea</dc:subject>
          <dc:description>&lt;p&gt;Long &lt;b&gt;ago&lt;/b&gt;&lt;/p&gt;</dc:description>
          <meta property="belongs-to-collection" id="c">Boats</meta>
          <meta property="group-position" refines="#c">2.0</meta></metadata>
        <manifest><item id="nav" href="nav.xhtml" properties="nav"/>
          <item id="b" href="b.xhtml"/><item id="a" href="a.xhtml"/><item id="n" href="notes.xhtml"/>
          <item id="c" href="c.png" media-type="image/png" properties="cover-image"/></manifest>
        <spine><itemref idref="a"/><itemref idref="n" linear="no"/><itemref idref="b"/></spine>
        </package>"##;
    let nav = r##"<html><body><nav epub:type="toc"><ol>
          <li><a href="a.xhtml">First <i>part</i></a>
            <ol><li><a href="b.xhtml#here">Second</a></li></ol></li>
          <li><a href="https://elsewhere/">Elsewhere</a></li></ol></nav>
        <nav epub:type="page-list"><ol><li><a href="a.xhtml#1">1</a></li></ol></nav></body></html>"##;
    let mut book = open(&[
        (CONTAINER.0, CONTAINER.1.as_bytes()),
        ("OPS/book.opf", package.as_bytes()),
        ("OPS/nav.xhtml", nav.as_bytes()),
        ("OPS/c.png", b"a cover"),
    ])??;
    let about = &book.about;
    assert_eq!(
        (about.title.as_str(), about.language.as_str()),
        ("The & sea", "en-GB")
    );
    assert_eq!(
        (&about.authors[..], &about.genres[..]),
        (&["Ada".into(), "Bo".into()][..], &["Sea".into()][..])
    );
    assert_eq!(about.summary, "Long ago");
    assert_eq!(
        (about.series.as_deref(), about.number.as_deref()),
        (Some("Boats"), Some("2"))
    );
    assert_eq!(book.parts, ["OPS/a.xhtml", "OPS/b.xhtml"]);
    let contents = book.contents.iter();
    let contents = contents.map(|it| (it.title.as_str(), it.part, it.anchor.as_deref(), it.depth));
    let expected = [("First part", 0, None, 0), ("Second", 1, Some("here"), 1)];
    assert_eq!(contents.collect::<Vec<_>>(), expected);
    assert_eq!(book.cover().as_deref(), Some(&b"a cover"[..]));
    Ok(())
}

#[test]
fn an_older_book_has_its_contents_too() -> TestResult {
    let package = r#"<package><metadata><meta name="calibre:series" content="Boats"/>
          <meta name="calibre:series_index" content="3.5"/></metadata>
        <manifest><item id="ncx" href="toc.ncx"/><item id="a" href="a.html"/></manifest>
        <spine toc="ncx"><itemref idref="a"/></spine></package>"#;
    let contents = r##"<ncx><docTitle><text>No</text></docTitle><navMap>
          <navPoint><navLabel><text>One</text></navLabel><content src="a.html"/>
            <navPoint><navLabel><text>Two</text></navLabel><content src="a.html#two"/></navPoint>
          </navPoint></navMap></ncx>"##;
    let book = open(&[
        (CONTAINER.0, CONTAINER.1.as_bytes()),
        ("OPS/book.opf", package.as_bytes()),
        ("OPS/toc.ncx", contents.as_bytes()),
    ])??;
    assert_eq!(
        (book.about.series.as_deref(), book.about.number.as_deref()),
        (Some("Boats"), Some("3.5"))
    );
    let contents = book.contents.iter();
    let contents = contents.map(|it| (it.title.as_str(), it.anchor.as_deref(), it.depth));
    assert_eq!(
        contents.collect::<Vec<_>>(),
        [("One", None, 0), ("Two", Some("two"), 1)]
    );
    Ok(())
}

#[test]
fn only_a_protected_text_is_refused() -> TestResult {
    let package = r#"<package><manifest><item id="1" href="1.xhtml"/></manifest>
        <spine><itemref idref="1"/></spine></package>"#;
    let open_with = |method: &str| {
        let encryption = format!(
            r#"<encryption><EncryptedData><EncryptionMethod Algorithm="{method}"/></EncryptedData></encryption>"#
        );
        open(&[
            (CONTAINER.0, CONTAINER.1.as_bytes()),
            ("OPS/book.opf", package.as_bytes()),
            ("META-INF/encryption.xml", encryption.as_bytes()),
        ])
    };
    assert!(open_with("http://www.idpf.org/2008/embedding")?.is_ok());
    let protected = open_with("http://www.w3.org/2001/04/xmlenc#aes128-cbc")?;
    assert!(matches!(protected, Err(Error::Protected)));
    assert!(matches!(open(&[("else", b"")])?, Err(Error::Damaged(_))));
    Ok(())
}

#[test]
fn a_part_that_does_not_unpack_is_damaged() -> TestResult {
    let package = r#"<package><manifest><item id="1" href="part.xhtml"/></manifest>
        <spine><itemref idref="1"/></spine></package>"#;
    let part = "<p>Tyger Tyger, burning bright</p>".repeat(50);
    let mut book = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        CONTAINER,
        ("OPS/book.opf", package),
        ("OPS/part.xhtml", &part),
    ] {
        book.start_file(name, SimpleFileOptions::default())?;
        book.write_all(content.as_bytes())?;
    }
    let mut file = book.finish()?.into_inner();
    let name = b"OPS/part.xhtml";
    let packed = file.windows(name.len()).position(|it| it == name);
    let packed = packed.ok_or("no part")? + name.len();
    for byte in &mut file[packed + 10..packed + 20] {
        *byte ^= 0xff;
    }
    let read = Epub::open(Cursor::new(file))?.chapter(0);
    assert!(matches!(read, Err(Error::Damaged(_))), "{read:?}");
    Ok(())
}

#[test]
fn a_chapter_is_read_even_when_it_is_badly_written() -> TestResult {
    let body = r##"<h1 id="top">One</h1>
        <p>Caf&eacute;   &amp;
          <i>cr&egrave;me</i>, A & B<br>end</p><script>no()</script>
        <div>Loose <p>inside</p> after</div><hr/>
        <p id="boat"><img src="boat.png"/></p><p><b>never closed</p>
        <ol><li>a</li><li>b</li></ol></i>"##;
    let chapter = chapter(body, "")?;
    let said: Vec<String> = chapter.blocks.iter().map(said).collect();
    let expected = [
        "One",
        "Café & crème, A & B\nend",
        "Loose",
        "inside",
        "after",
        "---",
        "[OPS/boat.png]",
        "never closed",
        "1.\u{a0}a",
        "2.\u{a0}b",
    ];
    assert_eq!(said, expected);
    assert_eq!(chapter.anchors["top"], 0);
    assert_eq!(chapter.words(3, 6), "Café &");
    let boat = &chapter.blocks[6];
    assert_eq!(chapter.anchors["boat"], boat.start);
    assert_eq!(
        boat.content,
        Content::Picture("OPS/boat.png".to_owned(), (40, 30))
    );
    let length: usize = said.iter().map(|it| it.chars().count()).sum();
    // The rule and the picture take the place of a character.
    assert_eq!(chapter.length, length - 2 - 13);
    Ok(())
}

#[test]
fn the_style_of_a_book_is_kept_where_it_tells_something() -> TestResult {
    let style = r#"
        @font-face { font-family: x; src: url(x) }
        @media print { p { display: none } }
        /* p { display: none } */
        .page { position: absolute }
        p.letter, .none { margin-left: 2em; font-style: italic }
        section > .letter i { font-style: normal }
        #end { text-align: right; page-break-before: always }"#;
    let body = r#"<section><p class="letter other">Dear <i>friend</i><span class="page">12</span></p></section>
        <p id="end" style="font-weight: bold">Yours</p>"#;
    let chapter = chapter(body, style)?;
    let [letter, end] = &chapter.blocks[..] else {
        return Err("other blocks".into());
    };
    let Content::Text(runs) = &letter.content else {
        return Err("not a text".into());
    };
    let runs: Vec<_> = runs
        .iter()
        .map(|it| (it.text.as_str(), it.look.italic))
        .collect();
    assert_eq!(runs, [("Dear ", true), ("friend", false)]);
    assert!((letter.left - 2.0).abs() < f32::EPSILON);
    assert!(end.starts_page && !letter.starts_page);
    let Content::Text(runs) = &end.content else {
        return Err("not a text".into());
    };
    assert!(runs[0].look.bold);
    Ok(())
}

#[test]
fn the_pages_hold_the_whole_chapter_once() -> TestResult {
    let (chapter, mut fonts) = (novel()?, fonts()?);
    for size in [12.0, 20.0, 90.0] {
        let settings = Settings { size, ..SETTINGS };
        let laid = lay(&chapter, &mut fonts, SHEET, settings, "en", || true).ok_or("stopped")?;
        let starts: Vec<usize> = (0..laid.page_count())
            .map(|page| laid.start(page))
            .collect();
        assert!(starts.len() > 1 && starts[0] == 0);
        assert!(starts.is_sorted_by(|a, b| a < b));
        for (page, start) in starts.iter().enumerate() {
            assert_eq!(laid.page_of(*start), page);
            assert_eq!(
                laid.page_of(start.saturating_sub(1)),
                page.saturating_sub(1)
            );
        }
        assert_eq!(laid.page_of(chapter.length), starts.len() - 1);
    }
    assert!(lay(&chapter, &mut fonts, SHEET, SETTINGS, "en", || false).is_none());
    Ok(())
}

#[test]
fn a_page_is_drawn_within_its_sides() -> TestResult {
    let (chapter, mut fonts) = (novel()?, fonts()?);
    let laid = lay(&chapter, &mut fonts, SHEET, SETTINGS, "en", || true).ok_or("stopped")?;
    let page = draw(&laid, 1, &fonts, &mut Pen::default());
    assert_eq!(page.ink.len(), 400 * 600);
    let columns = |range: std::ops::Range<usize>| {
        let mut rows = page.ink.chunks(400);
        rows.any(|row| row[range.clone()].iter().any(|ink| *ink > 128))
    };
    // The text goes from one side to the other, and no further.
    assert!(columns(30..34) && columns(364..370));
    assert!(!columns(0..28) && !columns(373..400));
    Ok(())
}

#[test]
fn a_place_is_the_same_whatever_the_pages_are() -> TestResult {
    let chapter = novel()?;
    let place = Place::at("part", &chapter, 1234);
    assert_eq!(place.character(&chapter), 1234);
    // Another device does not count as precisely.
    let near = Place {
        progression: place.progression + 0.01,
        words: chapter.words(1200, 200),
        ..place
    };
    assert_eq!(near.character(&chapter), 1200);

    let lengths = Lengths(vec![100, 0, 300]);
    assert_eq!(lengths.at(lengths.fraction(2, 100)), (2, 100));
    assert_eq!(lengths.at(0.25), (2, 0));
    assert_eq!(lengths.at(1.0), (2, 300));
    assert_eq!(Lengths::default().at(0.5), (0, 0));
    Ok(())
}

/// The first blocks of a chapter, as text.
fn blocks(body: &str) -> TestResult<Vec<String>> {
    Ok(chapter(body, "")?.blocks.iter().map(said).collect())
}

#[test]
fn what_books_often_do_is_read_as_they_mean_it() -> TestResult {
    let notes = blocks("<ol><li>\n<p>First</p><p>more</p></li><li><p>Second</p></li></ol>")?;
    assert_eq!(notes, ["1.\u{a0}First", "more", "2.\u{a0}Second"]);
    assert_eq!(blocks("<p>one <br/><br/> two</p>")?, ["one\n\ntwo"]);
    assert_eq!(blocks("<ul><li></li></ul><p>one</p>")?, ["one"]);
    // A tag that makes no sense.
    assert_eq!(blocks("<p>one</p><!- x><p>two</p>")?, ["one", "two"]);
    let own = "<p>12</p><style>p { display: none }</style>";
    assert_eq!(blocks(own)?, ["12"]);
    Ok(())
}

/// How many pixels of a page have ink, in each of its columns.
fn columns(page: &hearth_novel::draw::Page) -> Vec<usize> {
    let count = |x: usize| {
        let rows = page.ink.chunks(page.width as usize);
        rows.filter(|row| row[x] > 128).count()
    };
    (0..page.width as usize).map(count).collect()
}

#[test]
fn a_word_that_is_wider_than_the_page_goes_on_below() -> TestResult {
    let mut fonts = fonts()?;
    let word = "https://".to_owned() + &"w".repeat(100);
    let chapter = chapter(&format!("<p>See {word} there</p>"), "")?;
    let laid = lay(&chapter, &mut fonts, SHEET, SETTINGS, "en", || true).ok_or("stopped")?;
    let page = draw(&laid, 0, &fonts, &mut Pen::default());
    let columns = columns(&page);
    assert!(columns[372..].iter().all(|ink| *ink == 0));
    // Five lines or more: none of it is lost.
    let rows: Vec<bool> = page
        .ink
        .chunks(400)
        .map(|row| row.iter().any(|it| *it > 128))
        .collect();
    let lines = rows.windows(2).filter(|rows| !rows[0] && rows[1]).count();
    assert!(lines >= 5, "{lines} lines");
    Ok(())
}

#[test]
fn a_hyphen_shows_where_the_book_lets_a_word_be_cut() -> TestResult {
    let mut fonts = fonts()?;
    let sheet = Sheet {
        width: 150,
        ..SHEET
    };
    let settings = Settings {
        is_justified: false,
        ..SETTINGS
    };
    let mut ink = |text: &str| -> TestResult<usize> {
        let chapter = chapter(&format!("<p>{text}</p>"), "")?;
        let laid = lay(&chapter, &mut fonts, sheet, settings, "", || true).ok_or("stopped")?;
        let page = draw(&laid, 0, &fonts, &mut Pen::default());
        Ok(columns(&page).iter().sum())
    };
    let whole = ink("extra<br/>ordinary")?;
    assert!(ink("extra&shy;ordinary")? > whole);
    assert_eq!(ink("ex&shy;tra")?, ink("extra")?);
    Ok(())
}

#[test]
fn no_paragraph_leaves_a_line_alone() -> TestResult {
    let mut fonts = fonts()?;
    // Three lines each, on pages of ten.
    let body = "<p>one<br/>two<br/>three</p>".repeat(30);
    let chapter = chapter(&body, "p { margin: 0 }")?;
    let sheet = Sheet {
        height: 340,
        ..SHEET
    };
    let laid = lay(&chapter, &mut fonts, sheet, SETTINGS, "", || true).ok_or("stopped")?;
    assert_eq!(laid.page_count(), 10);
    for page in 0..laid.page_count() {
        let start = laid.start(page);
        assert!(chapter.blocks.iter().any(|block| block.start == start));
    }
    Ok(())
}

#[test]
fn a_hostile_book_does_not_hold_the_reader() -> TestResult {
    let mut fonts = fonts()?;
    let bodies = [
        "&#x200b;&#x301;".repeat(40_000),
        "<a>".repeat(50_000) + &"</b>".repeat(50_000),
        "w".repeat(200_000),
        "<!-".repeat(100_000),
    ];
    for body in bodies {
        let start = std::time::Instant::now();
        let chapter = chapter(&body, "")?;
        lay(&chapter, &mut fonts, SHEET, SETTINGS, "en", || true).ok_or("stopped")?;
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    }
    assert!(chapter(&"<p>a</p>".repeat(200_000), "").is_err());
    Ok(())
}
