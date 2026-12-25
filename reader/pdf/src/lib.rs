//! The pages of a PDF, drawn by a program of its own: a file that is damaged or
//! hostile, or whose drive is unplugged, stops that program and not the one that
//! asks. It holds one page at a time, and reads the parts of the file that the
//! page needs.

use std::fs::File;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Stdio};

use rustix::process::Signal;

/// The name of the program.
pub const PROGRAM: &str = "hearth-reader-pdf";

/// The status of the program for a file that is protected.
pub const PROTECTED: u8 = 3;
/// The same for one that cannot be understood.
pub const DAMAGED: u8 = 4;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the PDF is not drawn: {0}")]
    Program(#[from] io::Error),
    #[error("the PDF is protected")]
    Protected,
    #[error("the PDF cannot be drawn: {0}")]
    Damaged(String),
}

/// The width and the height of each page, in pixels, as it is drawn.
pub fn sizes(program: &Path, file: &File) -> Result<Vec<(u32, u32)>, Error> {
    let said = run(program, file, &[])?;
    let said = String::from_utf8_lossy(&said);
    let sizes = said.lines().map(|line| {
        let (width, height) = line.split_once(' ')?;
        Some((width.parse().ok()?, height.parse().ok()?))
    });
    let sizes: Option<Vec<_>> = sizes.collect();
    sizes.ok_or_else(|| Error::Damaged("its pages have no size".to_owned()))
}

/// The picture of a page, as the content of a JPEG file.
pub fn page(program: &Path, file: &File, index: usize) -> Result<Vec<u8>, Error> {
    run(program, file, &[&index.to_string()])
}

fn run(program: &Path, file: &File, arguments: &[&str]) -> Result<Vec<u8>, Error> {
    let done = Command::new(program)
        .args(arguments)
        .stdin(Stdio::from(file.try_clone()?))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    if done.status.success() {
        return Ok(done.stdout);
    }
    if done.status.code() == Some(PROTECTED.into()) {
        return Err(Error::Protected);
    }
    // The drive is gone, or the system needs the memory: the file may be good.
    let is_stopped = |signal| {
        [Signal::BUS, Signal::KILL]
            .iter()
            .any(|it| it.as_raw() == signal)
    };
    if done.status.signal().is_some_and(is_stopped) {
        return Err(io::Error::other(done.status.to_string()).into());
    }
    let said = String::from_utf8_lossy(&done.stderr);
    Err(Error::Damaged(format!("{}, {}", done.status, said.trim())))
}
