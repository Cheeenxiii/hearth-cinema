//! Reads the pictures of drives, some of whose films the `ffmpeg` command
//! generates.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use ffmpeg_next::frame::Video as Picture;
use hearth_cinema::artwork::{Art, Place};
use hearth_cinema::descriptions::{self, Nfo};
use hearth_cinema::drive::{self, Contents, Drive, Written};
use hearth_cinema::frames::{self, Frames};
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
    let drive = Drive::new(
        &drive::find(&[drive.path().into()]),
        |_| Some(&films),
        |_| None,
    );
    let library = drive.library(|_| None);
    let names = names(&library);
    let mut pictures = Vec::new();
    for ((kind, of), art) in drive.gallery().iter() {
        let shown = if art.place == Place::Image {
            String::from_utf8(art.read(0)?)?
        } else {
            let name = art.path.file_name().and_then(|it| it.to_str());
            format!("from {}", name.unwrap_or_default())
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
fn the_files_beside_the_videos_tell_what_they_are() -> Result<(), Error> {
    let root = tempfile::tempdir()?;
    for (file, text) in [
        ("One/one.mkv", ""),
        (
            "One/movie.nfo",
            "<movie><title>First</title><plot>A film.</plot></movie>",
        ),
        ("Two/two.mkv", ""),
        ("Two/three.mkv", ""),
        // Of which of them, nobody knows.
        ("Two/movie.nfo", "<movie><title>Wrong</title></movie>"),
        (
            "Two/three.nfo",
            "<movie><title>Third</title><director>Ann Lee</director></movie>",
        ),
        ("Show/S01E01.mkv", ""),
        (
            "Show/S01E01.nfo",
            "<episodedetails><title>Pilot</title><plot>It starts.</plot></episodedetails>",
        ),
        (
            "Show/tvshow.nfo",
            "<tvshow><title>The Show</title><year>2001</year></tvshow>",
        ),
        ("Show/poster.jpg", "poster"),
        // Of the one that has the name of the directory.
        ("Show/Other/Other S01E01.mkv", ""),
        ("One/one.nfo", "https://films.example.org/1"),
    ] {
        let path = root.path().join(file);
        fs::create_dir_all(path.parent().ok_or("no directory")?)?;
        if text.is_empty() {
            File::create(&path)?.set_len(1 << 20)?;
        } else {
            fs::write(&path, text)?;
        }
    }
    let files = drive::find(&[root.path().into()]);
    let read = files
        .videos
        .iter()
        .map(|video| (video.id.clone(), Contents::Video(Written::default())));
    let read: HashMap<_, _> = read.collect();
    let told = files
        .descriptions()
        .map(|nfo| Ok((nfo.path.clone(), descriptions::read(&nfo.path)?)));
    let told: HashMap<_, _> = told.collect::<Result<_, Error>>()?;
    let bare = Drive::new(&files, |video| read.get(&video.id), |_| None).library(|_| None);
    let told = |nfo: &Nfo| told.get(&nfo.path)?.as_ref();
    let library = Drive::new(&files, |video| read.get(&video.id), told).library(|_| None);
    let ids = |library: &Library| -> BTreeSet<_> {
        library
            .titles
            .iter()
            .map(|title| title.id.clone())
            .collect()
    };
    assert_eq!(ids(&library), ids(&bare));
    let names: Vec<_> = library.titles.iter().map(|title| &title.name).collect();
    assert_eq!(names, ["First", "Other", "The Show", "Third", "two"]);
    let [first, _, show, third, _] = &library.titles[..] else {
        return Err("other titles".into());
    };
    assert_eq!(first.synopsis, "A film.");
    assert_eq!(library.people[&third.id].makers, ["Ann Lee"]);
    assert_eq!(show.year, Some(2001));
    // The name of the directory still finds them.
    assert!(show.pictures.poster.is_some());
    let pilot = &library.episodes(&show.id)[0];
    assert_eq!(
        (&*pilot.episode.name, &*pilot.synopsis),
        ("Pilot", "It starts.")
    );
    Ok(())
}

/// Where the picture of a film is, on a drive that has only this one.
fn art_of(film: &Path, kind: Kind) -> Result<Option<Art>, Error> {
    // A drive has larger videos than these.
    let file = File::options().write(true).open(film)?;
    file.set_len(file.metadata()?.len().max(1 << 20))?;
    let contents = drive::read(film)?;
    let root = film.parent().ok_or("no directory")?;
    let drive = Drive::new(&drive::find(&[root.into()]), |_| Some(&contents), |_| None);
    let gallery = drive.gallery();
    let mut arts = gallery.iter().filter(|((of, _), _)| *of == kind);
    Ok(arts.next().map(|(_, art)| art.clone()))
}

#[test]
fn a_film_has_the_upright_cover_that_it_holds() -> Result<(), Error> {
    let film = "testsrc=size=64x36:duration=1";
    for (size, format, is_shown) in [
        ("20x30", "png", true),
        ("20x30", "jpeg", true),
        ("30x20", "png", false),
        ("20x30", "bmp", false),
    ] {
        let directory = tempfile::tempdir()?;
        let aside = tempfile::tempdir()?;
        let cover = aside.path().join(format!("cover.{format}"));
        let cover = cover.to_str().ok_or("path")?;
        let picture = format!("color=red:size={size}");
        let one = ["-f", "lavfi", "-i", &picture, "-frames:v", "1", cover];
        ffmpeg(&one, aside.path())?;
        let kind = format!("mimetype=image/{format}");
        let attached = ["-attach", cover, "-metadata:s:t", &kind];
        ffmpeg(
            &[&["-f", "lavfi", "-i", film], &attached[..], &["film.mkv"]].concat(),
            directory.path(),
        )?;
        let film = directory.path().join("film.mkv");
        let shown = art_of(&film, Kind::Poster)?.map(|art| art.read(0));
        let expected = is_shown.then(|| fs::read(cover));
        assert_eq!(
            shown.transpose()?,
            expected.transpose()?,
            "{size}, {format}"
        );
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
    let art = art_of(&film, Kind::Backdrop)?.ok_or("no picture")?;
    let shown = art.read(160)?;
    let moment = |at| -> Result<Vec<u8>, Error> {
        let picture = Frames::open(&film)?.picture(at, 160)?;
        Ok(frames::jpeg(&picture)?)
    };
    assert_eq!(shown, moment(8.8)?);
    assert_ne!(shown, moment(6.0)?);
    Ok(())
}

/// The color of a film that is wholly of `color`, written with the
/// coefficients `matrix`, once `alter` has changed its file.
fn color_of(
    color: &str,
    matrix: &str,
    alter: impl Fn(&mut Vec<u8>) -> Result<(), Error>,
) -> Result<[u8; 3], Error> {
    let directory = tempfile::tempdir()?;
    let picture = format!("color={color}:size=64x36:duration=1");
    let written = format!("scale=out_color_matrix={matrix}:out_range=tv,format=yuv420p");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            &picture,
            "-vf",
            &written,
            "-colorspace",
            matrix,
            "-c:v",
            "mpeg4",
            "-q:v",
            "2",
            "film.mkv",
        ],
        directory.path(),
    )?;
    let film = directory.path().join("film.mkv");
    let mut content = fs::read(&film)?;
    alter(&mut content)?;
    fs::write(&film, content)?;
    let picture = Frames::open(&film)?.picture(0.0, 64)?;
    center(&picture)
}

/// The color in the middle of a picture.
fn center(picture: &Picture) -> Result<[u8; 3], Error> {
    let line = picture.stride(0) * (picture.height() / 2) as usize;
    let middle = line + (picture.width() / 2) as usize * 3;
    Ok(picture.data(0)[middle..middle + 3].try_into()?)
}

#[test]
fn a_picture_has_the_colors_of_the_film() -> Result<(), Error> {
    for matrix in ["bt709", "smpte170m"] {
        let shown = color_of("0x20C040", matrix, |_| Ok(()))?;
        for (shown, written) in shown.into_iter().zip([0x20, 0xC0, 0x40]) {
            assert!(shown.abs_diff(written) < 6, "{matrix}: {shown} {written}");
        }
    }
    Ok(())
}

#[test]
fn a_film_of_high_dynamic_range_is_not_pale() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    let red = 220..=255;
    let none = 0..=60;
    // The value of a white sheet by each curve, and that of a red one in PQ,
    // whose film does not tell the coefficients.
    for (curve, matrix, color, expected) in [
        (
            "smpte2084",
            "bt2020nc",
            "0x949494",
            [225..=245, 225..=245, 225..=245],
        ),
        (
            "arib-std-b67",
            "bt2020nc",
            "0xBFBFBF",
            [225..=245, 225..=245, 225..=245],
        ),
        (
            "smpte2084",
            "unknown",
            "0x874F30",
            [red, none.clone(), none],
        ),
    ] {
        let picture = format!("color={color}:size=66x38:duration=1");
        let written = format!(
            "scale=out_color_matrix=bt2020nc:out_range=tv,format=yuv420p10le,\
             setparams=colorspace={matrix}:color_trc={curve}"
        );
        let film = ["-c:v", "libx264", "-y", "film.mkv"];
        let source = ["-f", "lavfi", "-i", &picture, "-vf", &written];
        ffmpeg(&[&source[..], &film].concat(), directory.path())?;
        let film = directory.path().join("film.mkv");
        let shown = center(&Frames::open(&film)?.picture(0.0, 55)?)?;
        let is_expected = shown
            .iter()
            .zip(&expected)
            .all(|(it, range)| range.contains(it));
        assert!(is_expected, "{curve}, {matrix}, {color}: {shown:?}");
    }
    Ok(())
}

/// Fine details raise the contrast of a large picture alone.
#[test]
fn the_same_moment_is_shown_at_every_width() -> Result<(), Error> {
    let directory = tempfile::tempdir()?;
    // A fine checkerboard, then large stripes.
    let fine = "geq=lum='if(mod(X+Y,2),255,0)':cb=128:cr=128";
    let large = "geq=lum='if(mod(floor(X/80),2),235,60)':cb=128:cr=128";
    let whole = format!(
        "color=black:size=640x360:duration=8:rate=5,{fine}[fine];\
         color=black:size=640x360:duration=32:rate=5,{large}[large];[fine][large]concat"
    );
    ffmpeg(
        &["-filter_complex", &whole, "-q:v", "2", "film.mkv"],
        directory.path(),
    )?;
    let film = directory.path().join("film.mkv");
    let art = art_of(&film, Kind::Backdrop)?.ok_or("no picture")?;
    for width in [160, 640] {
        let stripes = frames::jpeg(&Frames::open(&film)?.picture(8.8, width)?)?;
        assert!(art.read(width)? == stripes, "{width}");
    }
    Ok(())
}

/// The file tells them by a number, which can be any.
#[test]
fn a_picture_has_colors_even_written_in_an_unknown_way() -> Result<(), Error> {
    let shown = color_of("0x808080", "bt709", |content| {
        // The coefficients BT.709, in Matroska.
        let told = [0x55, 0xB1, 0x81, 0x01];
        let mut windows = content.windows(told.len());
        let place = windows.position(|it| it == told).ok_or("not told")?;
        content[place + 3] = 99;
        Ok(())
    })?;
    assert!(shown.iter().all(|it| it.abs_diff(0x80) < 6), "{shown:?}");
    Ok(())
}
