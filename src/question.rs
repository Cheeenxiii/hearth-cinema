//! A question to the viewer, whose two answers are side by side: no, and yes on
//! its right.

use hearth_controller::buttons::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    /// Whether the focus is on yes.
    pub is_agreed: bool,
}

impl Question {
    /// The answer, once the viewer gives it. To go back is to say no.
    pub fn press(&mut self, button: Button) -> Option<bool> {
        match button {
            Button::Confirm => return Some(self.is_agreed),
            Button::Back => return Some(false),
            Button::Left => self.is_agreed = false,
            Button::Right => self.is_agreed = true,
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_the_one_that_has_the_focus() {
        let mut question = Question { is_agreed: true };
        assert_eq!(question.press(Button::Confirm), Some(true));
        assert_eq!(question.press(Button::Back), Some(false));
        assert_eq!(question.press(Button::Left), None);
        assert_eq!(question.press(Button::Up), None);
        assert_eq!(question.press(Button::Confirm), Some(false));
        assert_eq!(question.press(Button::Right), None);
        assert_eq!(question.press(Button::Confirm), Some(true));
    }
}
