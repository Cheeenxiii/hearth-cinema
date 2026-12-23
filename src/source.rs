//! What the player plays, and who remembers the place in it.

mod live;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tracing::warn;

use crate::jellyfin::{Moment, Server, Session};
use crate::notes::Notes;
use crate::playback::{Course, Dial};
use crate::preferences::Size;
use crate::tracks::{Choice, SubtitlesFile, Wishes};
use crate::worker::Worker;

pub use live::LiveChannel;

pub struct Source {
    /// `None` until it is found.
    pub reading: Option<Reading>,
    /// Finds it, which may take a while.
    pub find_reading: Option<FindReading>,
    /// For what a channel shows now, which has no start and no end.
    pub tuner: Option<Tuner>,
    /// The file, whose thumbnails can be made here.
    pub file: Option<PathBuf>,
    /// `None` to read it in the film.
    pub title: Option<String>,
    /// Where it starts, in seconds.
    pub start: f64,
    pub wishes: Wishes,
    pub subtitles_size: Size,
    /// Finds the course of the film while it plays.
    pub find_course: Option<FindCourse>,
    pub memory: Box<dyn Memory + Send>,
}

/// What libmpv reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// A path or an address.
    pub location: String,
    /// Those that are in files of their own.
    pub subtitles: Vec<SubtitlesFile>,
}

/// Gives `None` when there is nothing to play.
pub type FindReading = Box<dyn FnOnce() -> Option<Reading> + Send>;
pub type FindCourse = Box<dyn FnOnce() -> (Course, Option<NextVideo>) + Send>;

/// The other channels of the one that plays.
pub struct Tuner {
    pub dial: Dial,
    /// Opens the channel at this place, once this one is left.
    pub tune: Box<dyn FnOnce(usize) + Send>,
}

/// The video that follows another.
pub struct NextVideo {
    pub title: String,
    /// The address of its picture, for the view.
    pub still: Option<String>,
    /// Plays it, once the video before is left; told whether the viewer was
    /// there during that one.
    pub play: Box<dyn FnOnce(bool) + Send>,
}

/// Keeps the place of the viewer in one film, until it is dropped.
pub trait Memory {
    fn keep(&mut self, position: f64);
    /// The film does not play any more, and the viewer has not left it yet.
    fn fail(&mut self) {}
    /// The viewer chose voices or subtitles.
    fn choose(&mut self, choice: &Choice);
    /// The film is over: the next time starts from its beginning.
    fn finish(&mut self, length: f64);
}

/// What is remembered of the films on the disk; nothing without a directory
/// to keep it.
#[derive(Default)]
pub struct Notebook {
    pub places: Option<Notes<f64>>,
    pub choices: Option<Notes<Choice>>,
}

struct Kept {
    film: String,
    notebook: Notebook,
}

impl Memory for Kept {
    fn keep(&mut self, position: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.keep(&self.film, position)
        {
            warn!(%error, "the place in the film is not kept");
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &mut self.notebook.choices {
            keep_choice(choices, &self.film, choice);
        }
    }

    fn finish(&mut self, _length: f64) {
        if let Some(places) = &mut self.notebook.places
            && let Err(error) = places.forget(&self.film)
        {
            warn!(%error, "the film will not start from its beginning");
        }
    }
}

fn keep_choice(choices: &mut Notes<Choice>, title: &str, choice: &Choice) {
    if let Err(error) = choices.keep(title, choice.clone()) {
        warn!(%error, "the voices and the subtitles are not kept");
    }
}

/// What the viewer chose for the titles of the server.
pub type Choices = Arc<Mutex<Notes<Choice>>>;

/// What they chose for one of them.
#[derive(Clone)]
pub struct ChoiceOf {
    pub choices: Choices,
    pub title: String,
}

impl ChoiceOf {
    fn read(&self) -> Choice {
        let choices = self.choices.lock().unwrap_or_else(PoisonError::into_inner);
        choices.of(&self.title).unwrap_or_default()
    }

    fn keep(&self, choice: &Choice) {
        let mut choices = self.choices.lock().unwrap_or_else(PoisonError::into_inner);
        keep_choice(&mut choices, &self.title, choice);
    }
}

/// Where the viewer has left a video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    /// It never played: their place is what it was.
    Unplayed,
    /// In seconds.
    At(f64),
    AtTheEnd,
}

/// A video of the server, which is told where the viewer is.
pub struct Video {
    pub server: Server,
    pub session: Session,
    pub id: String,
    pub title: String,
    pub start: f64,
    pub wishes: Wishes,
    pub subtitles_size: Size,
}

struct Told {
    video: Video,
    choices: Option<ChoiceOf>,
    teller: Arc<Worker>,
    position: f64,
    /// The video gave a place at least once.
    has_played: bool,
    is_over: bool,
    /// Called once the viewer has left.
    left: Option<Box<dyn FnOnce(Left) + Send>>,
}

impl Told {
    fn tell(&self, moment: Moment) {
        let (server, session) = (self.video.server.clone(), self.video.session.clone());
        let (id, position) = (self.video.id.clone(), self.position);
        self.teller.run(move || {
            if let Err(error) = server.tell(&session, &id, moment, position) {
                warn!(%error, "the server does not know the place in the film");
            }
        });
    }
}

impl Memory for Told {
    fn keep(&mut self, position: f64) {
        self.position = position;
        self.has_played = true;
        // A slow server only hears of the latest.
        if self.teller.is_idle() {
            self.tell(Moment::Progress);
        }
    }

    fn choose(&mut self, choice: &Choice) {
        if let Some(choices) = &self.choices {
            choices.keep(choice);
        }
    }

    fn finish(&mut self, length: f64) {
        self.position = length;
        self.has_played = true;
        self.is_over = true;
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        let (moment, place) = if !self.has_played {
            (Moment::Fail, Left::Unplayed)
        } else if self.is_over {
            (Moment::Stop, Left::AtTheEnd)
        } else {
            (Moment::Stop, Left::At(self.position))
        };
        self.tell(moment);
        if let Some(left) = self.left.take() {
            left(place);
        }
    }
}

impl Source {
    /// A film on the disk.
    pub fn file(film: PathBuf, notebook: Notebook, wishes: Wishes) -> Self {
        let name = film.to_string_lossy().into_owned();
        let place = notebook.places.as_ref().and_then(|it| it.of(&name));
        let choice = notebook.choices.as_ref().and_then(|it| it.of(&name));
        Self {
            reading: Some(Reading {
                location: name.clone(),
                subtitles: Vec::new(),
            }),
            find_reading: None,
            tuner: None,
            file: Some(film),
            title: None,
            start: place.unwrap_or_default(),
            wishes: Wishes {
                choice: choice.unwrap_or_default(),
                ..wishes
            },
            subtitles_size: Size::default(),
            find_course: None,
            memory: Box::new(Kept {
                film: name,
                notebook,
            }),
        }
    }

    /// Tells the server through `teller`, keeps the choice of the viewer in
    /// `choices`, and calls `left` once they have left the video,
    /// whatever the reason.
    pub fn video(
        video: Video,
        teller: Arc<Worker>,
        choices: Option<ChoiceOf>,
        find_course: FindCourse,
        left: impl FnOnce(Left) + Send + 'static,
    ) -> Self {
        let wishes = chosen(&video.wishes, choices.as_ref());
        let (server, session, id) = (
            video.server.clone(),
            video.session.clone(),
            video.id.clone(),
        );
        let told = Told {
            position: video.start,
            video,
            choices,
            teller,
            has_played: false,
            is_over: false,
            left: Some(Box::new(left)),
        };
        told.tell(Moment::Start);
        Self {
            reading: None,
            find_reading: Some(Box::new(move || {
                let subtitles = server.subtitles(&session, &id).unwrap_or_else(|error| {
                    warn!(%error, "the film may lack subtitles");
                    Vec::new()
                });
                Some(Reading {
                    location: server.video(&id),
                    subtitles,
                })
            })),
            tuner: None,
            file: None,
            title: Some(told.video.title.clone()),
            start: told.video.start,
            wishes,
            subtitles_size: told.video.subtitles_size,
            find_course: Some(find_course),
            memory: Box::new(told),
        }
    }
}

fn chosen(wishes: &Wishes, choices: Option<&ChoiceOf>) -> Wishes {
    Wishes {
        choice: choices.map(ChoiceOf::read).unwrap_or_default(),
        ..wishes.clone()
    }
}
