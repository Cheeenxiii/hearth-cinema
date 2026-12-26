//! Titles in lines of the same length, one of which has the focus.

use hearth_controller::buttons::Button;

use crate::library::Library;

#[derive(Debug)]
pub struct Grid {
    /// How many titles are side by side: what the window has room for.
    columns: usize,
    /// The places in [`Library::titles`].
    items: Vec<usize>,
    /// The one of these that has the focus, or gets it back.
    place: usize,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            columns: 1,
            items: Vec::new(),
            place: 0,
        }
    }
}

impl Grid {
    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns.max(1);
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn items(&self) -> &[usize] {
        &self.items
    }

    pub fn place(&self) -> usize {
        self.place
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The identifier of the title that has the focus.
    pub fn title<'a>(&self, library: &'a Library) -> Option<&'a str> {
        let item = *self.items.get(self.place)?;
        Some(&library.titles.get(item)?.id)
    }

    /// Shows other titles, from the first.
    pub fn show(&mut self, items: Vec<usize>) {
        self.items = items;
        self.place = 0;
    }

    /// Shows the titles of a library that was `before`. The focus stays on its
    /// title, or near it when it is gone.
    pub fn renew(&mut self, items: Vec<usize>, before: &Library, library: &Library) {
        let focused = self.title(before).map(|title| library.twin_of(title));
        let same = items
            .iter()
            .position(|&item| Some(&*library.titles[item].id) == focused);
        self.place = same.unwrap_or(self.place.min(items.len().saturating_sub(1)));
        self.items = items;
    }

    /// Gives the focus to this place, if it has a title.
    pub fn point(&mut self, place: usize) -> bool {
        let is_there = place < self.items.len();
        if is_there {
            self.place = place;
        }
        is_there
    }

    pub fn is_at_top(&self) -> bool {
        self.place < self.columns
    }

    pub fn is_at_bottom(&self) -> bool {
        self.place / self.columns == self.items.len().saturating_sub(1) / self.columns
    }

    pub fn is_at_left(&self) -> bool {
        self.place.is_multiple_of(self.columns)
    }

    pub fn move_focus(&mut self, button: Button) {
        let Some(last) = self.items.len().checked_sub(1) else {
            return;
        };
        match button {
            Button::Left if !self.is_at_left() => self.place -= 1,
            Button::Right if self.place % self.columns + 1 < self.columns => {
                self.place = (self.place + 1).min(last);
            }
            Button::Up if !self.is_at_top() => self.place -= self.columns,
            // The last line may be shorter.
            Button::Down if !self.is_at_bottom() => {
                self.place = (self.place + self.columns).min(last);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_stays_in_the_lines() {
        let mut grid = Grid::default();
        grid.set_columns(4);
        grid.move_focus(Button::Down);
        assert_eq!(grid.place(), 0);
        grid.show((0..6).collect());
        for (button, place) in [
            (Button::Left, 0),
            (Button::Up, 0),
            (Button::Right, 1),
            (Button::Right, 2),
            (Button::Right, 3),
            (Button::Right, 3),
            (Button::Down, 5),
            (Button::Down, 5),
            (Button::Right, 5),
            (Button::Up, 1),
        ] {
            grid.move_focus(button);
            assert_eq!(grid.place(), place, "{button:?}");
        }
    }

    #[test]
    fn the_focus_follows_a_copy_to_its_film() -> serde_json::Result<()> {
        let of = |titles: [&str; 3]| -> serde_json::Result<Library> {
            let titles = titles.map(|id| {
                serde_json::json!({
                    "id": id, "kind": "Film", "name": id, "synopsis": "", "genres": [],
                    "watched": "Never", "pictures": {},
                })
            });
            serde_json::from_value(serde_json::json!({ "titles": titles, "started": [] }))
        };
        let before = of(["copy", "one", "two"])?;
        let mut library = of(["one", "two", "film"])?;
        library.twins.insert("copy".to_owned(), "film".to_owned());
        let mut grid = Grid::default();
        grid.show(vec![0, 1, 2]);
        grid.renew(vec![0, 1, 2], &before, &library);
        assert_eq!(grid.place(), 2);
        Ok(())
    }
}
