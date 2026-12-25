//! The pictures of the screen: what is asked of the gallery, and what came of it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hearth_reader_core::gallery::{Asked, Gallery, Reply, Subject};
use hearth_reader_core::shelf::ShelfId;

use crate::picture::Grey;

/// A picture, and how much of it is seen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Wanted {
    pub subject: Subject,
    pub fit: Fit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    /// As large as this allows, in its own shape.
    Within(u32, u32),
    /// This large.
    Exact(u32, u32),
    /// Some rows of it, at a size of their own.
    Rows {
        /// The first of them and how many there are, once it is no wider than this.
        width: u32,
        rows: (u32, u32),
        size: (u32, u32),
    },
    /// As it was drawn for the screen.
    Own,
}

/// What came of a picture: nothing when it is missing.
#[derive(Debug)]
pub struct Came {
    wanted: Wanted,
    picture: Option<Grey>,
}

pub type Tell = Arc<dyn Fn(Came) + Send + Sync>;

/// What there is to see of a picture.
#[derive(Debug, Clone)]
pub enum Seen {
    Awaited,
    Missing,
    There(Arc<Grey>),
}

struct Held {
    seen: Seen,
    /// Whether the last screen shows it.
    is_used: bool,
    /// Tells the gallery that nobody waits any more.
    is_given_up: Arc<AtomicBool>,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.is_given_up.store(true, Ordering::Relaxed);
    }
}

struct Waiter {
    wanted: Wanted,
    is_given_up: Arc<AtomicBool>,
    tell: Tell,
}

impl Reply for Waiter {
    fn is_wanted(&self) -> bool {
        !self.is_given_up.load(Ordering::Relaxed)
    }

    fn finish(self: Box<Self>, width: u32, height: u32, pixels: &[u8]) {
        let picture = self.wanted.fit.apply(Grey::of(width, height, pixels));
        (self.tell)(Came {
            wanted: self.wanted,
            picture,
        });
    }
}

impl Fit {
    fn width(self) -> u32 {
        match self {
            Self::Within(width, _) | Self::Exact(width, _) | Self::Rows { width, .. } => width,
            Self::Own => 0,
        }
    }

    fn apply(self, picture: Grey) -> Option<Grey> {
        if picture.pixels.is_empty() {
            return None;
        }
        let (width, height) = match self {
            Self::Within(width, height) => {
                let [own_width, own_height] = [picture.width, picture.height].map(f64::from);
                let ratio = (f64::from(width) / own_width).min(f64::from(height) / own_height);
                let side = |own: f64, most: u32| ((own * ratio).round() as u32).clamp(1, most);
                (side(own_width, width), side(own_height, height))
            }
            Self::Exact(width, height) => (width, height),
            Self::Rows { size, .. } => size,
            Self::Own => return Some(picture),
        };
        let mut picture = picture.resized(width, height)?;
        picture.dither();
        Some(picture)
    }
}

/// Those that the screen shows. The gallery keeps others, to show them again.
pub struct Pictures {
    gallery: Arc<Gallery>,
    tell: Tell,
    held: HashMap<Wanted, Held>,
}

impl Pictures {
    pub fn new(gallery: Arc<Gallery>, tell: Tell) -> Self {
        Self {
            gallery,
            tell,
            held: HashMap::new(),
        }
    }

    /// What there is of a picture that the screen is to show.
    pub fn get(&mut self, wanted: Wanted) -> Seen {
        if let Some(held) = self.held.get_mut(&wanted) {
            held.is_used = true;
            return held.seen.clone();
        }
        let is_given_up = Arc::new(AtomicBool::new(false));
        let waiter = Waiter {
            wanted: wanted.clone(),
            is_given_up: Arc::clone(&is_given_up),
            tell: Arc::clone(&self.tell),
        };
        let asked = Asked {
            subject: wanted.subject.clone(),
            width: wanted.fit.width(),
            rows: match wanted.fit {
                Fit::Rows { rows, .. } => Some(rows),
                _ => None,
            },
            ink: [0; 3],
        };
        let held = Held {
            seen: Seen::Awaited,
            is_used: true,
            is_given_up,
        };
        self.held.insert(wanted, held);
        self.gallery.show(asked, Box::new(waiter));
        Seen::Awaited
    }

    /// False when nobody waits for it any more.
    pub fn take(&mut self, came: Came) -> bool {
        let Some(held) = self.held.get_mut(&came.wanted) else {
            return false;
        };
        held.seen = match came.picture {
            Some(picture) => Seen::There(Arc::new(picture)),
            None => Seen::Missing,
        };
        true
    }

    /// Forgets those that were not asked for since the last time.
    pub fn tidy(&mut self) {
        self.held
            .retain(|_, held| std::mem::take(&mut held.is_used));
    }

    /// Others may have taken their places.
    pub fn forget(&mut self, shelf: ShelfId) {
        self.held.retain(|wanted, _| match &wanted.subject {
            Subject::Cover(of, _) => *of != shelf,
            Subject::Page(book, _) | Subject::Text(book, _) => book.shelf != shelf,
        });
    }

    /// Those that are missing are to be asked for again.
    pub fn retry(&mut self) {
        self.held
            .retain(|_, held| !matches!(held.seen, Seen::Missing));
    }
}
