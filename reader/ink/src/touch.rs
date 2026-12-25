//! What a finger does on the screen, and what it finds there.

use crate::canvas::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// One finger, in pixels: those that come after it are not followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touch {
    pub phase: Phase,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
}

/// What a finger did, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Tap(i32, i32),
    /// It went this way over the screen, from there.
    Swipe(Way, (i32, i32)),
    /// It is on its way, from where it was put to where it is.
    Drag((i32, i32), (i32, i32)),
    /// It left the screen after that, and went neither way.
    Drop,
}

/// Follows a finger until it leaves the screen.
#[derive(Debug)]
pub struct Finger {
    /// How far it goes before it is no tap any more.
    far: i32,
    from: Option<(i32, i32)>,
    has_moved: bool,
}

impl Finger {
    pub const fn new(far: i32) -> Self {
        Self {
            far,
            from: None,
            has_moved: false,
        }
    }

    pub fn follow(&mut self, touch: Touch) -> Option<Gesture> {
        let to = (touch.x, touch.y);
        if touch.phase == Phase::Down {
            self.from = Some(to);
            self.has_moved = false;
            return None;
        }
        let from = self.from?;
        let (across, down) = (to.0 - from.0, to.1 - from.1);
        self.has_moved |= across.abs().max(down.abs()) > self.far;
        if touch.phase == Phase::Move {
            return self.has_moved.then_some(Gesture::Drag(from, to));
        }
        self.from = None;
        Some(if !self.has_moved {
            Gesture::Tap(from.0, from.1)
        } else if across.abs() > self.far && across.abs() > 2 * down.abs() {
            let way = if across < 0 { Way::Left } else { Way::Right };
            Gesture::Swipe(way, from)
        } else {
            Gesture::Drop
        })
    }
}

/// What answers a finger, and where: the last that was put is over the others.
#[derive(Debug, Clone)]
pub struct Places<T>(Vec<(Rect, T)>);

impl<T> Default for Places<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Places<T> {
    pub fn put(&mut self, rect: Rect, what: T) {
        self.0.push((rect, what));
    }

    /// What a finger finds there, and its whole place.
    pub fn at(&self, x: i32, y: i32) -> Option<(Rect, &T)> {
        let mut under = self.0.iter().rev();
        let (rect, what) = under.find(|(rect, _)| rect.has(x, y))?;
        Some((*rect, what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(moves: &[(i32, i32)]) -> Vec<Gesture> {
        let mut finger = Finger::new(20);
        let last = moves.len() - 1;
        let phase = |at: usize| match at {
            0 => Phase::Down,
            at if at == last => Phase::Up,
            _ => Phase::Move,
        };
        let touches = moves.iter().enumerate().map(|(at, &(x, y))| Touch {
            phase: phase(at),
            x,
            y,
        });
        touches.filter_map(|touch| finger.follow(touch)).collect()
    }

    #[test]
    fn a_finger_that_shakes_is_a_tap_where_it_was_put() {
        let gestures = play(&[(100, 100), (108, 95), (112, 99)]);
        assert_eq!(gestures, [Gesture::Tap(100, 100)]);
    }

    #[test]
    fn a_page_is_turned_by_a_finger_that_goes_across() {
        let last = |moves: &[(i32, i32)]| play(moves).last().copied();
        let left = Gesture::Swipe(Way::Left, (300, 100));
        assert_eq!(last(&[(300, 100), (200, 110), (120, 120)]), Some(left));
        let right = Gesture::Swipe(Way::Right, (300, 100));
        assert_eq!(last(&[(300, 100), (380, 90)]), Some(right));
        assert_eq!(last(&[(300, 100), (360, 200)]), Some(Gesture::Drop));
        // It came back: the reader changed their mind.
        let back = [(300, 100), (200, 100), (300, 100)];
        assert_eq!(last(&back), Some(Gesture::Drop));
    }

    #[test]
    fn a_finger_that_was_there_before_does_nothing() {
        let up = Touch {
            phase: Phase::Up,
            x: 5,
            y: 5,
        };
        assert_eq!(Finger::new(20).follow(up), None);
    }

    #[test]
    fn the_last_that_was_put_is_on_top() {
        let mut places = Places::default();
        places.put(Rect::new(0, 0, 100, 100), "page");
        places.put(Rect::new(50, 50, 20, 20), "button");
        assert_eq!(places.at(55, 55).map(|(_, it)| *it), Some("button"));
        assert_eq!(places.at(5, 5).map(|(_, it)| *it), Some("page"));
        assert_eq!(places.at(100, 5), None);
    }
}
