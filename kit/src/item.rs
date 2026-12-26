//! What has the focus on the page of a title: one of the things that can be done
//! with it, or something that it holds, in lines below.

use hearth_controller::buttons::Button;

use crate::grid::{self, Step};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Actions,
    Held,
}

/// What the page has at this moment.
#[derive(Debug, Clone, Copy)]
pub struct Layout<'a, A> {
    /// The main one first.
    pub actions: &'a [A],
    /// How many things the title holds, and in how many columns.
    pub held: usize,
    pub columns: usize,
    /// The main action is over the others, and not beside them.
    pub is_upright: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Focus<A> {
    part: Part,
    action: A,
    place: usize,
}

impl<A: Copy + PartialEq> Focus<A> {
    /// On this action, which the page may have only later.
    pub fn new(action: A) -> Self {
        Self {
            part: Part::Actions,
            action,
            place: 0,
        }
    }

    pub fn part(&self) -> Part {
        self.part
    }

    /// The action that has the focus, or gets it back.
    pub fn action(&self) -> A {
        self.action
    }

    /// The place of [`Self::action`] among these.
    pub fn place_among(&self, actions: &[A]) -> usize {
        let place = actions.iter().position(|it| *it == self.action);
        place.unwrap_or_default()
    }

    /// What the title holds that has the focus, or gets it back.
    pub fn place(&self) -> usize {
        self.place
    }

    /// The same, only while it has the focus.
    pub fn held(&self) -> Option<usize> {
        (self.part == Part::Held).then_some(self.place)
    }

    pub fn point_at_action(&mut self, action: A) {
        self.part = Part::Actions;
        self.action = action;
    }

    pub fn point_at_held(&mut self, place: usize) {
        self.part = Part::Held;
        self.place = place;
    }

    /// The page has changed. The main action stands for one that it has no more; as
    /// long as it has none at all, they are only awaited.
    pub fn keep_within(&mut self, layout: &Layout<A>) {
        if !layout.actions.contains(&self.action)
            && let Some(first) = layout.actions.first()
        {
            self.action = *first;
        }
        self.keep_place(self.place, layout.held);
    }

    /// What had the focus among what the title holds is now at this place, or was
    /// there.
    pub fn keep_place(&mut self, place: usize, held: usize) {
        self.place = place.min(held.saturating_sub(1));
        if held == 0 {
            self.part = Part::Actions;
        }
    }

    /// Moves the focus, and tells whether it did. A direction that `repeats` stays in
    /// its part.
    pub fn press(&mut self, button: Button, repeats: bool, layout: &Layout<A>) -> bool {
        match self.part {
            Part::Actions => self.press_on_actions(button, repeats, layout),
            Part::Held => self.press_on_held(button, repeats, layout),
        }
    }

    fn press_on_actions(&mut self, button: Button, repeats: bool, layout: &Layout<A>) -> bool {
        let actions = layout.actions;
        let place = self.place_among(actions);
        // The first of those that are on one line with others.
        let beside = usize::from(layout.is_upright);
        let next = match button {
            Button::Up if place > 0 && layout.is_upright => 0,
            Button::Down if place < beside && actions.len() > beside => beside,
            Button::Down if !repeats && layout.held > 0 => {
                self.part = Part::Held;
                return true;
            }
            Button::Left if place > beside => place - 1,
            Button::Right if place >= beside => place + 1,
            _ => return false,
        };
        let action = actions.get(next);
        if let Some(action) = action {
            self.action = *action;
        }
        action.is_some()
    }

    fn press_on_held(&mut self, button: Button, repeats: bool, layout: &Layout<A>) -> bool {
        let columns = layout.columns.max(1);
        let step = match button {
            Button::Up if self.place < columns => {
                if !repeats {
                    self.part = Part::Actions;
                }
                return !repeats;
            }
            Button::Up => Step::Up,
            Button::Down => Step::Down,
            Button::Left => Step::Left,
            Button::Right => Step::Right,
            Button::Previous => Step::Previous,
            Button::Next => Step::Next,
            _ => return false,
        };
        let next = grid::walk(self.place, layout.held, columns, step);
        if let Some(next) = next {
            self.place = next;
        }
        next.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(held: usize, columns: usize, is_upright: bool) -> Layout<'static, char> {
        Layout {
            actions: &['a', 'b', 'c'],
            held,
            columns,
            is_upright,
        }
    }

    fn go(focus: &mut Focus<char>, layout: &Layout<char>, buttons: &[Button]) -> (Part, char) {
        for button in buttons {
            focus.press(*button, false, layout);
        }
        (focus.part(), focus.action())
    }

    #[test]
    fn the_main_action_is_over_the_others_of_an_upright_window() {
        use Button::{Down, Left, Right, Up};
        let layout = layout(5, 3, true);
        let mut focus = Focus::new('a');
        assert_eq!(go(&mut focus, &layout, &[Right]), (Part::Actions, 'a'));
        assert_eq!(go(&mut focus, &layout, &[Down]), (Part::Actions, 'b'));
        assert_eq!(go(&mut focus, &layout, &[Left]), (Part::Actions, 'b'));
        assert_eq!(
            go(&mut focus, &layout, &[Right, Right]),
            (Part::Actions, 'c')
        );
        assert_eq!(go(&mut focus, &layout, &[Down]), (Part::Held, 'c'));
        assert_eq!(go(&mut focus, &layout, &[Up]), (Part::Actions, 'c'));
        assert_eq!(go(&mut focus, &layout, &[Up]), (Part::Actions, 'a'));
    }

    #[test]
    fn the_actions_are_on_one_line_of_another_window() {
        use Button::{Down, Left, Right, Up};
        let layout = layout(5, 3, false);
        let mut focus = Focus::new('a');
        assert_eq!(go(&mut focus, &layout, &[Right]), (Part::Actions, 'b'));
        assert!(!focus.press(Up, false, &layout));
        assert_eq!(go(&mut focus, &layout, &[Left]), (Part::Actions, 'a'));
        assert_eq!(go(&mut focus, &layout, &[Down]), (Part::Held, 'a'));
        go(&mut focus, &layout, &[Right, Down]);
        assert_eq!(focus.held(), Some(4));
        assert_eq!(go(&mut focus, &layout, &[Up, Up]), (Part::Actions, 'a'));
        assert_eq!((focus.held(), focus.place()), (None, 1));
    }

    #[test]
    fn a_direction_that_repeats_stays_in_its_part() {
        let layout = layout(5, 1, false);
        let mut focus = Focus::new('a');
        assert!(!focus.press(Button::Down, true, &layout));
        focus.press(Button::Down, false, &layout);
        assert!(focus.press(Button::Down, true, &layout));
        assert!(focus.press(Button::Up, true, &layout));
        assert!(!focus.press(Button::Up, true, &layout));
        assert_eq!(focus.held(), Some(0));
    }

    #[test]
    fn the_focus_stays_near_what_is_gone() {
        let mut focus = Focus::new('c');
        focus.point_at_held(4);
        focus.keep_within(&layout(2, 1, false));
        assert_eq!(focus.held(), Some(1));
        let fewer = Layout {
            actions: &['a', 'b'],
            ..layout(0, 1, false)
        };
        focus.keep_within(&fewer);
        assert_eq!((focus.part(), focus.action()), (Part::Actions, 'a'));
        focus.keep_within(&layout(0, 1, false));
        assert_eq!(focus.action(), 'a');
    }

    #[test]
    fn a_page_without_anything_keeps_its_focus() {
        let empty = Layout::<char> {
            actions: &[],
            held: 0,
            columns: 0,
            is_upright: true,
        };
        let mut focus = Focus::new('b');
        focus.keep_within(&empty);
        for button in [Button::Up, Button::Down, Button::Left, Button::Right] {
            assert!(!focus.press(button, false, &empty));
        }
        assert_eq!((focus.part(), focus.action()), (Part::Actions, 'b'));
    }
}
