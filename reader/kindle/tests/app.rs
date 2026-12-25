//! A finger goes through the application, on a screen that is only in memory.

use std::fs::{self, File};
use std::io::{self, Cursor, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::anyhow;
use hearth_ink::canvas::{Canvas, Rect, Shade};
use hearth_ink::touch::{Phase, Touch};
use hearth_reader_kindle::app::{self, App, Happening};
use hearth_reader_kindle::device::{Device, Event, Light, Network, Refresh, Status};
use hearth_reader_kindle::words::Language;
use image::{ImageFormat, Luma, Pixel};
use zip::write::SimpleFileOptions;

const SCREEN: (u16, u16) = (1236, 1648);
const MIDDLE: (i32, i32) = (618, 1000);
const PATIENCE: Duration = Duration::from_secs(20);

struct Screen(Sender<(Canvas, Refresh)>);

impl Device for Screen {
    fn size(&self) -> (u16, u16) {
        SCREEN
    }

    fn show(&mut self, canvas: &Canvas, _: Rect, refresh: Refresh) -> io::Result<()> {
        // The test may have seen enough.
        self.0.send((canvas.clone(), refresh)).ok();
        Ok(())
    }

    fn status(&self) -> Status {
        Status {
            battery: Some(80),
            is_charging: false,
            network: Network::Away,
        }
    }

    fn light(&self) -> Light {
        Light {
            brightness: 0,
            warmth: 0,
        }
    }

    fn look(&mut self) {}

    fn set_light(&mut self, _: Light) {}

    fn set_airplane(&mut self, _: bool) {}

    fn stay_awake(&mut self) {}
}

struct Run {
    happen: Sender<Happening>,
    screens: Receiver<(Canvas, Refresh)>,
    app: JoinHandle<anyhow::Result<()>>,
}

impl Run {
    fn start(kept: &Path, books: &Path) -> Self {
        let (happen, happenings) = mpsc::channel();
        let (show, screens) = mpsc::channel();
        let (kept, books) = (kept.to_owned(), vec![books.to_owned()]);
        let tell = happen.clone();
        let app = thread::spawn(move || {
            let session = app::open(&kept, "en")?;
            let words = Language::English.words();
            App::start(Screen(show), words, session, books, &tell)?.run(&happenings)?;
            Ok(())
        });
        Self {
            happen,
            screens,
            app,
        }
    }

    fn tap(&self, (x, y): (i32, i32)) -> anyhow::Result<()> {
        for phase in [Phase::Down, Phase::Up] {
            let touch = Event::Touch(Touch { phase, x, y });
            self.happen.send(Happening::Device(touch))?;
        }
        Ok(())
    }

    /// Until this is in this shade; tells how it came.
    fn wait_for(&self, (x, y): (i32, i32), shade: Shade) -> anyhow::Result<Refresh> {
        let at = y as usize * usize::from(SCREEN.0) + x as usize;
        loop {
            let (screen, refresh) = self.screens.recv_timeout(PATIENCE)?;
            if screen.pixels()[at].abs_diff(shade) < 4 {
                return Ok(refresh);
            }
        }
    }

    fn quit(self) -> anyhow::Result<()> {
        self.happen.send(Happening::Device(Event::Quit))?;
        let ended = self.app.join();
        ended.map_err(|_| anyhow!("the application panicked"))?
    }
}

/// A comic whose pages are each of one grey, which the screen has.
fn comic(path: &Path, greys: &[Shade]) -> anyhow::Result<()> {
    let mut archive = zip::ZipWriter::new(File::create(path)?);
    for (number, grey) in greys.iter().enumerate() {
        let page = image::GrayImage::from_pixel(300, 400, *Luma::from_slice(&[*grey]));
        let mut file = Cursor::new(Vec::new());
        page.write_to(&mut file, ImageFormat::Png)?;
        let options = SimpleFileOptions::default();
        archive.start_file(format!("{number}.png"), options)?;
        archive.write_all(file.get_ref())?;
    }
    archive.finish()?;
    Ok(())
}

#[test]
fn a_comic_is_read_and_opens_again_where_it_was_left() -> anyhow::Result<()> {
    let place = tempfile::tempdir()?;
    let (kept, books) = (place.path().join("kept"), place.path().join("books"));
    fs::create_dir_all(books.join("Harbour"))?;
    let greys = [51, 102, 153, 204];
    comic(&books.join("Harbour/Harbour T01.cbz"), &greys)?;

    let run = Run::start(&kept, &books);
    let first_card = (180, 500);
    run.wait_for(first_card, 51)?;
    run.tap(first_card)?;
    // The black button that reads, once the series is there.
    let read = (415, 536);
    run.wait_for(read, 0)?;
    run.tap(read)?;
    assert_eq!(run.wait_for(MIDDLE, 51)?, Refresh::Clean);
    let (left, right) = ((100, 1000), (1100, 1000));
    run.tap(right)?;
    assert_eq!(run.wait_for(MIDDLE, 102)?, Refresh::Page);
    run.tap(right)?;
    run.wait_for(MIDDLE, 153)?;
    run.tap(left)?;
    run.wait_for(MIDDLE, 102)?;

    // Asleep, the screen is not its own, and no finger is for it.
    run.happen.send(Happening::Device(Event::Asleep))?;
    run.happen.send(Happening::Device(Event::Status))?;
    run.tap(right)?;
    let shown = run.screens.recv_timeout(Duration::from_millis(500));
    assert!(shown.is_err());
    run.happen.send(Happening::Device(Event::Awake))?;
    assert_eq!(run.wait_for(MIDDLE, 102)?, Refresh::Clean);
    run.quit()?;

    let run = Run::start(&kept, &books);
    // The cover of the book that was read last, at the top.
    let last = (220, 500);
    run.wait_for(last, 51)?;
    run.tap(last)?;
    run.wait_for(MIDDLE, 102)?;
    run.quit()?;
    Ok(())
}
