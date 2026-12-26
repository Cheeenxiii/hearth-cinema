//! What can be done with what has the focus, beside opening it.

use std::mem;

use hearth_controller::buttons::Button;

use crate::downloads::Progress;
use crate::track::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Play it after the song that plays.
    Next,
    /// Play it after all the others.
    Queue,
    /// Put it in the list of the listener, or take it out.
    List(bool),
    Download(Deed),
    Album,
    Artist,
}

/// What is done to the downloads of some songs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Start,
    /// Gives up those that are not whole.
    Cancel,
    Remove,
}

impl Deed {
    /// The first one to offer when the songs are this far.
    pub fn after(progress: Option<Progress>) -> Self {
        match progress {
            None => Self::Start,
            Some(Progress::Done) => Self::Remove,
            Some(_) => Self::Cancel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Artist,
    Album,
    Playlist,
    Song,
}

pub struct Options {
    pub about: Subject,
    /// None for the songs outside any album, and for the list of the listener.
    pub title: Option<String>,
    /// Those that it has, one at least.
    pub tracks: Vec<Track>,
    /// One at least.
    choices: Vec<Choice>,
    focus: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Done,
    Nowhere,
    Choose(Choice),
    Leave,
}

impl Options {
    /// `others` come after those that all have.
    pub fn new(
        about: Subject,
        title: Option<String>,
        tracks: Vec<Track>,
        others: impl IntoIterator<Item = Choice>,
    ) -> Self {
        let choices = [Choice::Next, Choice::Queue].into_iter().chain(others);
        Self {
            about,
            title,
            tracks,
            choices: choices.collect(),
            focus: 0,
        }
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Puts the focus on the one at this place. False when there is none.
    pub fn point(&mut self, place: usize) -> bool {
        let is_there = place < self.choices.len();
        if is_there {
            self.focus = place;
        }
        is_there
    }

    /// The one that has the focus.
    pub fn choice(&self) -> Option<Choice> {
        self.choices.get(self.focus).copied()
    }

    /// The one that does the opposite takes its place once it is gone.
    pub fn focus_on(&mut self, choice: Option<Choice>) {
        let kind = |choice: &Choice| mem::discriminant(choice);
        let same = self.choices.iter().position(|it| Some(*it) == choice);
        let opposite = || {
            let mut kinds = self.choices.iter().map(kind);
            kinds.position(|it| Some(it) == choice.as_ref().map(kind))
        };
        self.focus = same.or_else(opposite).unwrap_or_default();
    }

    pub fn focus(&self) -> usize {
        self.focus
    }

    pub fn press(&mut self, button: Button) -> Step {
        match button {
            Button::Up if self.focus > 0 => self.focus -= 1,
            Button::Down if self.focus + 1 < self.choices.len() => self.focus += 1,
            Button::Confirm => return self.choice().map_or(Step::Nowhere, Step::Choose),
            Button::Back | Button::Menu => return Step::Leave,
            _ => return Step::Nowhere,
        }
        Step::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_stays_on_what_is_done_to_the_downloads() {
        let focus = |held, deeds: &[Deed]| {
            let deeds = deeds.iter().copied().map(Choice::Download);
            let mut options = Options::new(Subject::Album, None, Vec::new(), deeds);
            options.focus_on(Some(Choice::Download(held)));
            options.choice()
        };
        let removal = Some(Choice::Download(Deed::Remove));
        let start = Some(Choice::Download(Deed::Start));
        assert_eq!(focus(Deed::Remove, &[Deed::Start, Deed::Remove]), removal);
        assert_eq!(focus(Deed::Cancel, &[Deed::Start, Deed::Remove]), start);
        assert_eq!(focus(Deed::Cancel, &[Deed::Remove]), removal);
        assert_eq!(focus(Deed::Start, &[]), Some(Choice::Next));
    }
}
