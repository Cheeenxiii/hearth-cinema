//! The releases of the applications, which GitHub keeps: whether one is newer
//! than the version that runs, and its file.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use serde::Deserialize;

use crate::http;

/// Of all the applications, the newest first. GitHub redirects the address of a
/// repository that was renamed.
const RELEASES: &str =
    "https://api.github.com/repos/hearth-console/hearth-cinema/releases?per_page=100";
/// Where a person finds them.
pub const PAGE: &str = "github.com/hearth-console/hearth-cinema/releases";
/// A silent server is given up after so long, however large the file.
const SILENCE: Duration = Duration::from_secs(30);
/// How much is read at once, in bytes.
const PART: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

#[derive(Debug, thiserror::Error)]
#[error("this is not the number of a version")]
pub struct NotAVersion;

impl FromStr for Version {
    type Err = NotAVersion;

    fn from_str(text: &str) -> Result<Self, NotAVersion> {
        let numbers = text
            .split('.')
            .map(|number| number.parse().map_err(|_| NotAVersion))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self(numbers.try_into().map_err(|_| NotAVersion)?))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(text, "{major}.{minor}.{patch}")
    }
}

/// What is released of an application.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    /// What the tags of its versions start with, before their number.
    pub tag: &'static str,
    /// What its files start with.
    pub application: &'static str,
}

impl Line {
    /// The file for this system, if its releases have one.
    fn file(self) -> String {
        let application = self.application;
        if cfg!(target_os = "android") {
            format!("{application}-android.apk")
        } else if cfg!(windows) {
            format!("{application}-{}-setup.exe", std::env::consts::ARCH)
        } else {
            format!("{application}-{}.AppImage", std::env::consts::ARCH)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    address: String,
    /// In bytes.
    pub size: u64,
}

impl Release {
    /// Its file is at this address, and has so many bytes.
    pub fn new(version: Version, address: String, size: u64) -> Self {
        Self {
            version,
            address,
            size,
        }
    }
}

#[derive(Deserialize)]
struct Told {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// The newest release of an application that has a file for this system.
pub fn newest(line: Line) -> http::Result<Option<Release>> {
    newest_at(RELEASES, line)
}

fn newest_at(address: &str, line: Line) -> http::Result<Option<Release>> {
    let told: Vec<Told> = http::read(http::agent().get(address).call()?)?;
    Ok(newest_of(told, line.tag, &line.file()))
}

fn newest_of(told: Vec<Told>, tag: &str, file: &str) -> Option<Release> {
    told.into_iter()
        .filter(|release| !release.draft && !release.prerelease)
        .filter_map(|release| {
            let version = release.tag_name.strip_prefix(tag)?.parse().ok()?;
            let asset = release.assets.into_iter().find(|it| it.name == file)?;
            Some(Release::new(
                version,
                asset.browser_download_url,
                asset.size,
            ))
        })
        .max_by_key(|release| release.version)
}

#[derive(Debug, thiserror::Error)]
pub enum Halt {
    /// It is wanted no more.
    #[error("the download is not to go on")]
    Stopped,
    #[error(transparent)]
    Server(#[from] http::Error),
    #[error("the file does not have the size that was told")]
    Size,
    #[error(transparent)]
    Disk(#[from] io::Error),
}

/// Copies the file of a release to `file`. `go_on` is told how much of it is
/// there, from 0 to 1, and whether the rest is still wanted.
pub fn download(
    release: &Release,
    file: &Path,
    mut go_on: impl FnMut(f32) -> bool,
) -> Result<(), Halt> {
    let agent: ureq::Agent = http::config()
        .timeout_global(None)
        .timeout_per_read(Some(SILENCE))
        .build()
        .into();
    let answer = agent
        .get(&release.address)
        .call()
        .map_err(http::Error::from)?;
    let mut content = answer.into_body().into_reader();
    let mut copy = File::create(file)?;
    let mut part = vec![0; PART];
    let mut copied = 0;
    while go_on(share(copied, release.size)) {
        let read = content
            .read(&mut part)
            .map_err(|error| http::Error::from(ureq::Error::from(error)))?;
        if read == 0 {
            return if copied == release.size {
                Ok(copy.sync_all()?)
            } else {
                Err(Halt::Size)
            };
        }
        copied += read as u64;
        if copied > release.size {
            return Err(Halt::Size);
        }
        copy.write_all(&part[..read])?;
    }
    Err(Halt::Stopped)
}

#[allow(clippy::cast_precision_loss)]
fn share(copied: u64, size: u64) -> f32 {
    copied as f32 / size.max(1) as f32
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::{fs, thread};

    use serde_json::{Value, json};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn release(tag: &str, files: &[&str]) -> Value {
        let assets = files.iter().map(|name| {
            json!({ "name": name, "size": 4, "browser_download_url": format!("{tag}/{name}") })
        });
        json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": false,
            "assets": assets.collect::<Vec<_>>(),
        })
    }

    fn newest(told: Value, tag: &str, file: &str) -> serde_json::Result<Option<String>> {
        let newest = newest_of(serde_json::from_value(told)?, tag, file);
        Ok(newest.map(|release| format!("{} at {}", release.version, release.address)))
    }

    #[test]
    fn versions_are_compared_by_their_numbers() -> TestResult {
        assert!("0.10.0".parse::<Version>()? > "0.9.12".parse()?);
        assert_eq!("1.2.3".parse::<Version>()?.to_string(), "1.2.3");
        assert!("1.2".parse::<Version>().is_err());
        assert!("1.2.3-beta".parse::<Version>().is_err());
        Ok(())
    }

    #[test]
    fn each_application_has_its_own_releases() -> TestResult {
        let mut draft = release("v0.3.0", &["cinema.apk"]);
        draft["draft"] = true.into();
        let told = json!([
            draft,
            release("reader-v0.4.0", &["reader.AppImage"]),
            release("v0.1.9", &["cinema.apk"]),
            release("v0.1.10", &["cinema.AppImage", "cinema.apk"]),
            release("reader-v0.2.0", &["reader.apk"]),
        ]);
        let cinema = newest(told.clone(), "v", "cinema.apk")?;
        assert_eq!(cinema.as_deref(), Some("0.1.10 at v0.1.10/cinema.apk"));
        // The newer one has nothing for this system.
        let reader = newest(told.clone(), "reader-v", "reader.apk")?;
        assert_eq!(reader.as_deref(), Some("0.2.0 at reader-v0.2.0/reader.apk"));
        assert_eq!(newest(told, "music-v", "music.apk")?, None);
        Ok(())
    }

    /// A release of `size` bytes, whose server gives four.
    fn four_bytes_of(size: u64) -> Result<Release, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}", listener.local_addr()?);
        thread::spawn(move || -> io::Result<()> {
            let (mut stream, _) = listener.accept()?;
            let mut asked = BufReader::new(stream.try_clone()?);
            let mut line = String::new();
            while asked.read_line(&mut line)? > 2 {
                line.clear();
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nfile")
        });
        Ok(Release::new("1.0.0".parse()?, address, size))
    }

    #[test]
    fn a_whole_file_is_copied() -> TestResult {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("file");
        let mut last = 0.0;
        download(&four_bytes_of(4)?, &file, |share| {
            last = share;
            true
        })?;
        assert_eq!(fs::read(&file)?, b"file");
        assert!(last > 0.99);
        Ok(())
    }

    #[test]
    fn a_file_of_another_size_or_wanted_no_more_is_no_download() -> TestResult {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("file");
        for size in [3, 5] {
            let other = download(&four_bytes_of(size)?, &file, |_| true);
            assert!(matches!(other, Err(Halt::Size)));
        }
        let stopped = download(&four_bytes_of(4)?, &file, |_| false);
        assert!(matches!(stopped, Err(Halt::Stopped)));
        Ok(())
    }
}
