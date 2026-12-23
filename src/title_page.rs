//! Where the viewer is on the page of a film or of a series: what can be done
//! with it from top to bottom, the titles like it below, and for a series its
//! seasons, with their episodes on the right.

use std::ops::Range;

use hearth_controller::buttons::Button;

use crate::home::{MOST_ALIKE, alike};
use crate::library::{EpisodeVideo, Kind, Library, Started, seasons};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// From where the viewer is.
    Play,
    Restart,
    ListEpisodes,
    /// Puts the title in the list of the viewer, or takes it off.
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Actions,
    Alike,
    Seasons,
    Episodes,
}

/// What the confirm button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Play(Started),
    /// The page of this title.
    Open(String),
    /// Put this title in the list, or take it off.
    List {
        title: String,
        is_listed: bool,
    },
}

#[derive(Debug)]
pub struct TitlePage {
    title: String,
    part: Part,
    action: Action,
    /// By [`crate::library::Title::id`].
    alike: Vec<String>,
    column: usize,
    /// The video that has the focus among the episodes, or gets it back.
    episode: String,
    /// The episodes were read, or cannot be.
    settled: bool,
}

impl TitlePage {
    pub fn new(library: &Library, title: String) -> Self {
        let mut alike: Vec<_> = alike(library, &title)
            .into_iter()
            .map(|index| library.titles[index].id.clone())
            .collect();
        alike.truncate(MOST_ALIKE);
        Self {
            title,
            part: Part::Actions,
            action: Action::Play,
            alike,
            column: 0,
            episode: String::new(),
            settled: false,
        }
    }

    /// The library was read again: false when the title is gone. The focus
    /// stays where it is, or near it.
    pub fn renew(&mut self, library: &Library) -> bool {
        let focused = self.alike.get(self.column).cloned();
        self.alike.retain(|id| library.title(id).is_some());
        self.column = self
            .alike
            .iter()
            .position(|id| Some(id) == focused.as_ref())
            .unwrap_or(self.column.min(self.alike.len().saturating_sub(1)));
        if self.alike.is_empty() && self.part == Part::Alike {
            self.part = Part::Actions;
        }
        self.keep_action(library);
        library.title(&self.title).is_some()
    }

    /// What the title offers does not wait for its episodes any more.
    pub fn settle(&mut self, library: &Library) {
        self.settled = true;
        self.keep_action(library);
    }

    /// The episodes were read again, and were these before.
    pub fn renew_episodes(&mut self, before: &[EpisodeVideo], library: &Library) {
        self.settle(library);
        let episodes = library.episodes(&self.title);
        if episodes.is_empty() && matches!(self.part, Part::Seasons | Part::Episodes) {
            self.part = Part::Actions;
        }
        let place = place_of(before, &self.episode);
        let mut nearest: Vec<_> = before[place..]
            .iter()
            .chain(before[..place].iter().rev())
            .filter(|old| episodes.iter().any(|new| new.video == old.video))
            .collect();
        if let Some(focused) = before.get(place) {
            nearest.sort_by_key(|old| old.episode.season != focused.episode.season);
        }
        if let Some(nearest) = nearest.first() {
            self.episode.clone_from(&nearest.video);
        }
    }

    /// An action that is offered no more does not get the focus back later.
    fn keep_action(&mut self, library: &Library) {
        let actions = self.actions(library);
        if !actions.contains(&self.action) {
            self.action = actions.first().copied().unwrap_or(Action::Play);
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn part(&self) -> Part {
        self.part
    }

    pub fn alike(&self) -> &[String] {
        &self.alike
    }

    /// The title like this one that has the focus, or gets it back.
    pub fn column(&self) -> usize {
        self.column
    }

    /// A series has none until its episodes are known.
    pub fn actions(&self, library: &Library) -> Vec<Action> {
        let next = library.next(&self.title);
        [
            (Action::Play, next.is_some()),
            (
                Action::Restart,
                next.as_ref().is_some_and(|next| next.position > 0.0),
            ),
            (
                Action::ListEpisodes,
                !library.episodes(&self.title).is_empty(),
            ),
            // Not before the others, or it would take a press meant for them.
            (Action::List, next.is_some() || self.settled),
        ]
        .into_iter()
        .filter_map(|(action, offered)| offered.then_some(action))
        .collect()
    }

    /// The place of the action that has the focus, or gets it back.
    pub fn action(&self, library: &Library) -> usize {
        let actions = self.actions(library);
        let place = actions.iter().position(|action| *action == self.action);
        place.unwrap_or_default()
    }

    /// The place, among all the episodes, of the one that has the focus.
    pub fn episode(&self, library: &Library) -> usize {
        let episodes = library.episodes(&self.title);
        place_of(episodes, &self.episode)
    }

    pub fn confirm(&mut self, library: &Library) -> Option<Outcome> {
        match self.part {
            Part::Actions => {
                let action = *self.actions(library).get(self.action(library))?;
                match action {
                    Action::Play => library.next(&self.title).map(Outcome::Play),
                    Action::Restart => {
                        // Once the video is left, the viewer goes on from there.
                        self.action = Action::Play;
                        library.next(&self.title).map(|next| {
                            Outcome::Play(Started {
                                position: 0.0,
                                ..next
                            })
                        })
                    }
                    Action::ListEpisodes => {
                        self.episode = library.next(&self.title)?.video;
                        self.part = Part::Episodes;
                        None
                    }
                    Action::List => Some(Outcome::List {
                        title: self.title.clone(),
                        is_listed: !library.title(&self.title)?.is_listed,
                    }),
                }
            }
            Part::Alike => self.alike.get(self.column).cloned().map(Outcome::Open),
            Part::Seasons => {
                self.part = Part::Episodes;
                None
            }
            Part::Episodes => {
                let episode = library.episodes(&self.title).get(self.episode(library))?;
                Some(Outcome::Play(episode.start(&self.title)))
            }
        }
    }

    /// False when it leaves the page.
    pub fn back(&mut self) -> bool {
        let is_inside = matches!(self.part, Part::Seasons | Part::Episodes);
        if is_inside {
            self.part = Part::Actions;
        }
        is_inside
    }

    /// `held` when the direction repeats: it stays in the same part.
    pub fn move_focus(&mut self, button: Button, held: bool, library: &Library) {
        match self.part {
            Part::Actions => self.move_in_actions(button, held, library),
            Part::Alike => match button {
                Button::Up if !held => self.part = Part::Actions,
                Button::Left => self.column = self.column.saturating_sub(1),
                Button::Right if self.column + 1 < self.alike.len() => self.column += 1,
                _ => {}
            },
            Part::Seasons | Part::Episodes => self.move_in_episodes(button, held, library),
        }
    }

    fn move_in_actions(&mut self, button: Button, held: bool, library: &Library) {
        let actions = self.actions(library);
        let place = self.action(library);
        let moved = match button {
            Button::Up if place > 0 => place - 1,
            Button::Down => place + 1,
            _ => return,
        };
        if let Some(action) = actions.get(moved) {
            self.action = *action;
        } else if !held && !self.alike.is_empty() {
            self.part = Part::Alike;
        }
    }

    fn move_in_episodes(&mut self, button: Button, held: bool, library: &Library) {
        let episodes = library.episodes(&self.title);
        let seasons = seasons(episodes);
        let place = self.episode(library);
        let Some(season) = seasons.iter().position(|season| season.contains(&place)) else {
            return;
        };
        let moved = match (self.part, button) {
            (Part::Episodes, Button::Left) if !held && seasons.len() > 1 => {
                self.part = Part::Seasons;
                return;
            }
            (Part::Seasons, Button::Right) if !held => {
                self.part = Part::Episodes;
                return;
            }
            (Part::Episodes, Button::Up) if place > seasons[season].start => place - 1,
            (Part::Episodes, Button::Down) if place + 1 < seasons[season].end => place + 1,
            (Part::Seasons, Button::Up) if season > 0 => {
                self.first_of(&seasons[season - 1], library)
            }
            (Part::Seasons, Button::Down) if season + 1 < seasons.len() => {
                self.first_of(&seasons[season + 1], library)
            }
            _ => return,
        };
        self.episode.clone_from(&episodes[moved].video);
    }

    /// Where a season opens: on the episode to watch next, if it has it.
    fn first_of(&self, season: &Range<usize>, library: &Library) -> usize {
        library
            .next(&self.title)
            .map(|next| place_of(library.episodes(&self.title), &next.video))
            .filter(|next| season.contains(next))
            .unwrap_or(season.start)
    }

    /// Whether it is about a series, whose episodes are to be read.
    pub fn is_series(&self, library: &Library) -> bool {
        library
            .title(&self.title)
            .is_some_and(|title| title.kind == Kind::Series)
    }
}

fn place_of(episodes: &[EpisodeVideo], video: &str) -> usize {
    let place = episodes.iter().position(|episode| episode.video == video);
    place.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Episode, Title};

    /// A series of two seasons and a special, which the viewer has followed up
    /// to the first episode of the second, and a film like it.
    fn library() -> serde_json::Result<Library> {
        let title = |id, kind| {
            serde_json::json!({
                "id": id, "kind": kind, "name": id, "synopsis": "", "genres": ["Drama", "Comedy"],
                "watched": "Never", "pictures": {},
            })
        };
        let mut library: Library = serde_json::from_value(serde_json::json!({
            "titles": [title("series", "Series"), title("film", "Film")],
            "started": [],
            "episodes": {},
        }))?;
        let episodes = [(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (0, 1)]
            .into_iter()
            .map(|(season, number)| EpisodeVideo {
                video: format!("{season}-{number}"),
                episode: Episode {
                    name: String::new(),
                    season: Some(season),
                    number: Some(number),
                    still: None,
                },
                synopsis: String::new(),
                length: Some(1200.0),
                position: 0.0,
                watched: season == 1,
            })
            .collect();
        library.episodes.insert("series".to_owned(), episodes);
        Ok(library)
    }

    /// Presses the directions, and tells the episode that has the focus.
    fn episode_after<'a>(
        page: &mut TitlePage,
        library: &'a Library,
        directions: &[Button],
    ) -> &'a str {
        for &direction in directions {
            page.move_focus(direction, false, library);
        }
        &library.episodes("series")[page.episode(library)].video
    }

    /// Watches what comes next up to there, or to its end.
    fn leave(library: &mut Library, position: Option<f64>) {
        if let Some(next) = library.next("series") {
            library.leave(next, position);
        }
    }

    fn played(outcome: Option<Outcome>) -> Option<(String, f64)> {
        match outcome? {
            Outcome::Play(started) => Some((started.video, started.position)),
            Outcome::Open(_) | Outcome::List { .. } => None,
        }
    }

    #[test]
    fn a_series_goes_on_or_starts_its_episode_again() -> serde_json::Result<()> {
        let mut library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert_eq!(
            page.actions(&library),
            [Action::Play, Action::ListEpisodes, Action::List]
        );
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 0.0))
        );

        leave(&mut library, Some(300.0));
        assert_eq!(page.actions(&library)[1], Action::Restart);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 300.0))
        );
        page.move_focus(Button::Down, false, &library);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-1".to_owned(), 0.0))
        );
        // Starting it again is not what the viewer wants the next time.
        assert_eq!(page.actions(&library)[page.action(&library)], Action::Play);
        leave(&mut library, None);
        assert_eq!(page.action(&library), 0);
        assert_eq!(
            played(page.confirm(&library)),
            Some(("2-2".to_owned(), 0.0))
        );
        Ok(())
    }

    #[test]
    fn a_series_without_episodes_goes_in_the_list() -> serde_json::Result<()> {
        let mut library = library()?;
        let episodes = library.episodes("series").to_vec();
        library.episodes.clear();
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert!(page.actions(&library).is_empty());
        page.settle(&library);
        assert_eq!(page.actions(&library), [Action::List]);
        for is_listed in [true, false] {
            let title = "series".to_owned();
            let expected = Outcome::List { title, is_listed };
            assert_eq!(page.confirm(&library), Some(expected));
            library.list("series", is_listed);
        }

        // It keeps the focus when the episodes come after all.
        library.episodes.insert("series".to_owned(), episodes);
        page.renew_episodes(&[], &library);
        assert_eq!(page.actions(&library)[page.action(&library)], Action::List);
        Ok(())
    }

    #[test]
    fn the_episodes_open_on_the_next_one_in_its_season() -> serde_json::Result<()> {
        use Button::{Down, Left, Right, Up};
        let library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Down, false, &library);
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.part(), Part::Episodes);
        assert_eq!(episode_after(&mut page, &library, &[]), "2-1");
        assert_eq!(episode_after(&mut page, &library, &[Up]), "2-1");
        assert_eq!(
            episode_after(&mut page, &library, &[Down, Down, Down]),
            "2-3"
        );

        assert_eq!(episode_after(&mut page, &library, &[Left, Down]), "0-1");
        assert_eq!(page.part(), Part::Seasons);
        assert_eq!(episode_after(&mut page, &library, &[Up]), "2-1");
        assert_eq!(episode_after(&mut page, &library, &[Up, Up]), "1-1");
        assert_eq!(page.confirm(&library), None);
        assert_eq!(page.part(), Part::Episodes);
        assert_eq!(episode_after(&mut page, &library, &[Down]), "1-2");
        assert_eq!(
            played(page.confirm(&library)),
            Some(("1-2".to_owned(), 0.0))
        );
        assert_eq!(episode_after(&mut page, &library, &[Left, Right]), "1-2");

        assert!(page.back());
        assert_eq!(
            page.actions(&library)[page.action(&library)],
            Action::ListEpisodes
        );
        assert!(!page.back());
        Ok(())
    }

    #[test]
    fn the_focus_stays_near_an_episode_that_is_gone() -> serde_json::Result<()> {
        let mut library = library()?;
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Button::Down, false, &library);
        page.confirm(&library);
        page.move_focus(Button::Down, false, &library);
        for (gone, focused) in [("2-2", "2-3"), ("2-3", "2-1"), ("2-1", "0-1")] {
            let before = library.episodes("series").to_vec();
            if let Some(episodes) = library.episodes.get_mut("series") {
                episodes.retain(|episode| episode.video != gone);
            }
            page.renew_episodes(&before, &library);
            assert_eq!(episode_after(&mut page, &library, &[]), focused);
        }
        let before = library.episodes("series").to_vec();
        library.episodes.clear();
        page.renew_episodes(&before, &library);
        assert_eq!(page.part(), Part::Actions);
        Ok(())
    }

    #[test]
    fn the_focus_stays_near_what_the_library_has_no_more() -> serde_json::Result<()> {
        let mut library = library()?;
        for id in ["other", "last"] {
            let film = Title {
                id: id.to_owned(),
                ..library.titles[1].clone()
            };
            library.titles.push(film);
        }
        let mut page = TitlePage::new(&library, "series".to_owned());
        assert_eq!(page.alike(), ["film", "other", "last"]);
        page.column = 2;
        library.titles.retain(|title| title.id != "film");
        assert!(page.renew(&library));
        assert_eq!(page.alike()[page.column()], "last");
        library.titles.retain(|title| title.id != "last");
        page.renew(&library);
        assert_eq!(page.alike()[page.column()], "other");

        leave(&mut library, Some(300.0));
        page.move_focus(Button::Down, false, &library);
        assert_eq!(page.action, Action::Restart);
        leave(&mut library, None);
        page.renew(&library);
        leave(&mut library, Some(300.0));
        page.renew(&library);
        assert_eq!(page.action(&library), 0, "Restart had the focus before");
        assert!(!page.renew(&Library::default()));
        Ok(())
    }

    #[test]
    fn a_direction_held_stays_among_the_actions() -> serde_json::Result<()> {
        let library = library()?;
        let mut page = TitlePage::new(&library, "film".to_owned());
        page.move_focus(Button::Down, true, &library);
        assert_eq!(page.part(), Part::Actions);
        page.move_focus(Button::Down, false, &library);
        assert_eq!(
            page.confirm(&library),
            Some(Outcome::Open("series".to_owned()))
        );
        Ok(())
    }

    #[test]
    fn a_series_without_known_episodes_has_no_action() -> serde_json::Result<()> {
        let mut library = library()?;
        library.episodes.clear();
        let mut page = TitlePage::new(&library, "series".to_owned());
        page.move_focus(Button::Up, false, &library);
        assert_eq!(page.part(), Part::Actions);
        assert_eq!(page.confirm(&library), None);
        Ok(())
    }
}
