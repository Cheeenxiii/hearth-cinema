//! What is copied to the drive of a Kindle: the programs, what opens them, and the
//! licences.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::bail;

use super::{append, copy, copy_directory, crate_licences, notices, output};

/// The system, as Rust names it.
const SYSTEM: &str = "armv7-unknown-linux-musleabihf";

const PROGRAM: &str = "hearth-reader-kindle";

/// `fbink` is its source, which the program was built with.
pub fn make(root: &Path, fbink: &Path, directory: &Path) -> anyhow::Result<()> {
    if directory.try_exists()? {
        bail!("{} exists already", directory.display());
    }
    let packaging = root.join("packaging/kindle");
    let extension = directory.join("extensions/hearth-reader");
    copy_directory(&packaging.join("extension"), &extension)?;
    let built = root.join("target").join(SYSTEM).join("release");
    for program in [PROGRAM, "hearth-reader-pdf"] {
        copy(&built.join(program), &extension.join(program))?;
    }
    copy(
        &packaging.join("hearth-reader.sh"),
        &directory.join("documents/hearth-reader.sh"),
    )?;
    fs::create_dir_all(directory.join("books"))?;

    let licences = extension.join("licenses");
    let own = licences.join("hearth-reader");
    copy(&root.join("LICENSE"), &own.join("LICENSE"))?;
    notices(&root.join("reader/core/assets"), &own)?;
    notices(&root.join("kit-ui/assets"), &own)?;
    notices(fbink, &licences.join("fbink"))?;
    // Of what is in the programs without being a crate.
    notices(&packaging.join("notices"), &licences)?;
    let revision = output(
        Command::new("git")
            .arg("-C")
            .arg(fbink)
            .args(["rev-parse", "HEAD"]),
    )?;
    let revision = revision.trim();
    // The crate of the other program is among those of this one.
    let mut sources = crate_licences(root, PROGRAM, SYSTEM, &licences.join("crates"))?;
    sources.insert(format!(
        "fbink https://github.com/NiLuJe/FBInk/tree/{revision}"
    ));
    append(&licences.join("sources.txt"), &sources)
}
