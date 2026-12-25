//! Songs made by the `ffmpeg` command.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

/// Runs `ffmpeg` with these arguments, separated by spaces, to write `output`.
pub fn make(arguments: &str, more: &[&str], output: &Path) -> io::Result<()> {
    if let Some(directory) = output.parent() {
        fs::create_dir_all(directory)?;
    }
    let made = Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-y"])
        .args(arguments.split(' '))
        .args(more)
        .arg(output)
        .status()?;
    assert!(made.success(), "ffmpeg does not write {}", output.display());
    Ok(())
}
