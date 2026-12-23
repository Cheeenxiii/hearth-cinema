//! Reads the pictures of drives, some of whose films the `ffmpeg` command
//! generates.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use hearth_cinema::artwork::Art;
use hearth_cinema::drive::{self, Contents, Drive, Written};
use hearth_cinema::frames::Frames;
use hearth_cinema::library::Library;
use hearth_cinema::pictures::Kind;

type Error = Box<dyn std::error::Error>;

fn ffmpeg(arguments: &[&str], directory: &Path) -> Result<(), Error> {
    let status = Command::new("ffmpeg")
        .args(["-loglevel", "error"])
        .args(arguments)
        .current_dir(directory)
        .status()?;
    assert!(status.success());
    Ok(())
}

/// The drive whose files are `files`. An image holds its own place.
fn drive(files: &[&str]) -> Result<Vec<(String, Kind, String)>, Error> {
    let drive = tempfile::tempdir()?;
    for place in files {
        let path = drive.path().join(place);
        fs::create_dir_all(path.parent().ok_or("no directory")?)?;
        if path.extension().is_some_and(|it| it == "mkv") {
            File::create(path)?.set_len(1 << 20)?;
        } else {
            fs::write(path, place)?;
        }
    }
    let films = Contents::Video(Written::default());
    let drive = Drive::new(&drive::find(&[drive.path().into()]), |_| Some(&films));
    let library = drive.library(|_| None);
    let names = names(&library);
    let mut pictures = Vec::new();
    for ((kind, of), art) in drive.gallery().iter() {
        let shown = match art {
            Art::Image(_) => String::from_utf8(art.read(0)?)?,
            Art::Cover(film) | Art::Frame(film) => {
                let name = film.file_name().and_then(|it| it.to_str());
                format!("from {}", name.unwrap_or_default())
            }
        };
        pictures.push((names[of.as_str()].clone(), *kind, shown));
    }
    pictures.sort_by_key(|(of, kind, _)| (of.clone(), format!("{kind:?}")));
    Ok(pictures)
}

/// By the identifiers of the titles and of the episodes.
fn names(library: &Library) -> BTreeMap<&str, String> {
    let titles = library.titles.iter();
    let titles = titles.map(|title| (title.id.as_str(), title.name.clone()));
    let episodes = library.episodes.values().flatten();
    let episodes = episodes.map(|it| {
        let number = it.episode.number.unwrap_or_default();
        (it.video.as_str(), number.to_string())
    });
    titles.chain(episodes).collect()
}

fn expected(pictures: &[(&str, Kind, &str)]) -> Vec<(String, Kind, String)> {
    let pictures = pictures.iter();
    pictures
        .map(|(of, kind, shown)| ((*of).to_owned(), *kind, (*shown).to_owned()))
        .collect()
}

#[test]
fn a_film_has_the_images_beside_it() -> Result<(), Error> {
    let pictures = drive(&[
        "poster.jpg",
        "Films/folder.jpg",
        "Films/Bare.mkv",
        "Films/Named.mkv",
        "Films/named.JPG",
        "Films/Named-fanart.png",
        "Films/Alone/Alone.mkv",
        "Films/Alone/Poster.jpg",
        "Films/Alone/cover.jpg",
        "Films/Alone/logo.png",
        "Films/Alone/notes.txt",
    ])?;
    assert_eq!(
        pictures,
        expected(&[
            ("Alone", Kind::Backdrop, "from Alone.mkv"),
            ("Alone", Kind::Logo, "Films/Alone/logo.png"),
            ("Alone", Kind::Poster, "Films/Alone/Poster.jpg"),
            ("Bare", Kind::Backdrop, "from Bare.mkv"),
            ("Named", Kind::Backdrop, "Films/Named-fanart.png"),
            ("Named", Kind::Poster, "Films/named.JPG"),
        ])
    );
    Ok(())
}

#[test]
fn a_series_has_the_images_of_its_directory() -> Result<(), Error> {
    let pictures = drive(&[
        "Series/poster.jpg",
        "Series/Example (2005)/poster.jpg",
        "Series/Example (2005)/fanart.jpg",
        "Series/Example (2005)/Season 1/Example S01E01.mkv",
        "Series/Example (2005)/Season 1/Example S01E01-thumb.jpg",
        "Series/Example (2005)/Season 1/Example S01E02.mkv",
    ])?;
    assert_eq!(
        pictures,
        expected(&[
            (
                "1",
                Kind::Still,
                "Series/Example (2005)/Season 1/Example S01E01-thumb.jpg"
            ),
            ("2", Kind::Still, "from Example S01E02.mkv"),
            (
                "Example",
                Kind::Backdrop,
                "Series/Example (2005)/fanart.jpg"
            ),
            ("Example", Kind::Poster, "Series/Example (2005)/poster.jpg"),
        ])
    );
    Ok(())
}

#[test]
fn a_film_has_the_upright_cover_that_it_holds() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let at = directory.path();
    let film = "testsrc=size=64x36:duration=1";
    ffmpeg(&["-f", "lavfi", "-i", film, "film.mkv"], at)?;
    for (size, is_upright) in [("20x30", true), ("30x20", false)] {
        let picture = format!("color=red:size={size}");
        let one = ["-frames:v", "1", "-y", "cover.png"];
        ffmpeg(&[&["-f", "lavfi", "-i", &picture], &one[..]].concat(), at)?;
        let attached = [
            "-attach",
            "cover.png",
            "-metadata:s:t",
            "mimetype=image/png",
        ];
        let copy = ["-c", "copy", "-y", "covered.mkv"];
        ffmpeg(&[&["-i", "film.mkv"], &attached[..], &copy].concat(), at)?;

        let covered = at.join("covered.mkv");
        let Contents::Video(written) = drive::read(&covered)? else {
            return Err("no video".into());
        };
        assert_eq!(written.has_cover, is_upright, "{size}");
        let cover = Art::Cover(covered).read(0)?;
        assert_eq!(cover, fs::read(at.join("cover.png"))?);
    }
    Ok(())
}

#[test]
fn a_film_is_shown_by_a_moment_that_is_not_dark() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let dark = "color=black:size=320x180:duration=8[dark]";
    let bright = "testsrc=size=320x180:duration=32[bright]";
    let whole = format!("{dark};{bright};[dark][bright]concat");
    ffmpeg(&["-filter_complex", &whole, "film.mkv"], directory.path())?;
    let film = directory.path().join("film.mkv");
    let shown = Art::Frame(film.clone()).read(160)?;
    let moment = |at| -> Result<Vec<u8>, Error> {
        let picture = Frames::open(&film)?.picture(at, 160)?;
        Ok(hearth_cinema::frames::jpeg(&picture)?)
    };
    assert_eq!(shown, moment(8.8)?);
    assert_ne!(shown, moment(6.0)?);
    Ok(())
}
