//! Where the viewer is in each film, kept from one run to the next.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tracing::warn;

#[derive(Debug)]
pub struct Places {
    file: PathBuf,
    /// Seconds, by film.
    places: BTreeMap<String, f64>,
}

impl Places {
    /// The places kept in `file`, which is written with the first one. None are
    /// left in a damaged file.
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let places = match fs::read(&file) {
            Ok(kept) => serde_json::from_slice(&kept).unwrap_or_else(|error| {
                warn!(%error, "the places in the films are lost");
                BTreeMap::new()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => return Err(error),
        };
        Ok(Self { file, places })
    }

    pub fn of(&self, film: &Path) -> Option<f64> {
        self.places.get(&key(film)).copied()
    }

    pub fn keep(&mut self, film: &Path, position: f64) -> io::Result<()> {
        self.places.insert(key(film), position);
        self.write()
    }

    /// The film is over: the next time starts from its beginning.
    pub fn forget(&mut self, film: &Path) -> io::Result<()> {
        self.places.remove(&key(film));
        self.write()
    }

    /// Replaces the file at once, so that it is never half written.
    fn write(&self) -> io::Result<()> {
        if let Some(directory) = self.file.parent() {
            fs::create_dir_all(directory)?;
        }
        let written = self.file.with_extension("new");
        let mut file = File::create(&written)?;
        file.write_all(&serde_json::to_vec(&self.places)?)?;
        file.sync_all()?;
        fs::rename(written, &self.file)
    }
}

fn key(film: &Path) -> String {
    film.to_string_lossy().into_owned()
}

/// The file of the user who runs the application; `None` without a home.
pub fn file() -> Option<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".local/state")))?;
    Some(state.join("hearth-cinema/places.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_place_is_found_again_until_the_film_is_over() -> TestResult {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("state/places.json");
        let film = Path::new("/films/a film.mkv");

        let mut places = Places::open(file.clone())?;
        assert_eq!(places.of(film), None);
        places.keep(film, 100.0)?;
        places.keep(film, 252.3)?;
        places.keep(Path::new("/films/other.mkv"), 10.0)?;

        let mut places = Places::open(file.clone())?;
        assert_eq!(places.of(film), Some(252.3));
        places.forget(film)?;
        let places = Places::open(file)?;
        assert_eq!(places.of(film), None);
        assert_eq!(places.of(Path::new("/films/other.mkv")), Some(10.0));
        Ok(())
    }

    #[test]
    fn a_damaged_file_does_not_last() -> TestResult {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("places.json");
        fs::write(&file, "{\"/films/a")?;
        let film = Path::new("/films/a film.mkv");
        Places::open(file.clone())?.keep(film, 100.0)?;
        assert_eq!(Places::open(file)?.of(film), Some(100.0));
        Ok(())
    }
}
