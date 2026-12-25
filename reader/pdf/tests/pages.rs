//! Files that are made here, read by the program itself.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use hearth_reader_pdf::{Error, page, sizes};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn program() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_hearth-reader-pdf"))
}

fn file(content: &[u8]) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    file.write_all(content)?;
    Ok(file)
}

/// A page twice as high as it is wide, whose lower half is black, and then a page
/// that is twice as wide.
const PAGES: &str = include_str!("../../core/tests/pdf/pages.pdf");

#[test]
fn the_pages_are_drawn() -> TestResult {
    let file = file(PAGES.as_bytes())?;
    assert_eq!(sizes(program(), &file)?, [(1920, 3840), (3840, 1920)]);
    let first = image::load_from_memory(&page(program(), &file, 0)?)?.to_luma8();
    assert_eq!(first.dimensions(), (1920, 3840));
    assert_eq!(first.get_pixel(960, 900).0, [255]);
    assert_eq!(first.get_pixel(960, 2900).0, [0]);
    assert!(page(program(), &file, 2).is_err());
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_says_why() -> TestResult {
    let damaged = sizes(program(), &file(b"%PDF-1.4 and nothing else")?);
    assert!(matches!(damaged, Err(Error::Damaged(_))));
    let id = "0".repeat(32);
    let key = "0".repeat(64);
    let lock = format!(
        "/ID [<{id}> <{id}>] /Encrypt << /Filter /Standard /V 2 /R 3 /Length 128 \
         /P -4 /O <{key}> /U <{key}> >>"
    );
    let locked = PAGES.replace("/Size 6", &format!("/Size 6 {lock}"));
    let protected = sizes(program(), &file(locked.as_bytes())?);
    assert!(matches!(protected, Err(Error::Protected)));
    Ok(())
}
