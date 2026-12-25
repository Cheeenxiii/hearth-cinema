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
/// that is twice as wide. The last lines say this of the file.
fn pdf(trailer: &str) -> String {
    let draw = "0 0 100 100 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] /Contents 5 0 R >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut places = String::new();
    for (index, object) in objects.iter().enumerate() {
        places += &format!("{:010} 00000 n \n", pdf.len());
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let start = pdf.len();
    pdf + &format!(
        "xref\n0 6\n0000000000 65535 f \n{places}\
         trailer\n<< /Size 6 /Root 1 0 R {trailer} >>\nstartxref\n{start}\n%%EOF"
    )
}

#[test]
fn the_pages_are_drawn() -> TestResult {
    let file = file(pdf("").as_bytes())?;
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
    let protected = sizes(program(), &file(pdf(&lock).as_bytes())?);
    assert!(matches!(protected, Err(Error::Protected)));
    Ok(())
}
