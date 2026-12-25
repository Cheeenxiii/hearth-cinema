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
    Up,
    Down,
}

/// What a finger did, once it left the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// Where it was put, in pixels.
    Tap(i32, i32),
    /// It went this way over the screen.
    Swipe(Way),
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
        if touch.phase == Phase::Down {
            self.from = Some((touch.x, touch.y));
            self.has_moved = false;
            return None;
        }
        let (x, y) = self.from?;
        let (across, down) = (touch.x - x, touch.y - y);
        self.has_moved |= across.abs().max(down.abs()) > self.far;
        if touch.phase == Phase::Move {
            return None;
        }
        self.from = None;
        if !self.has_moved {
            return Some(Gesture::Tap(x, y));
        }
        let is_far = |way: i32, other: i32| way.abs() > self.far && way.abs() > 2 * other.abs();
        let way = if is_far(across, down) {
            if across < 0 { Way::Left } else { Way::Right }
        } else if is_far(down, across) {
            if down < 0 { Way::Up } else { Way::Down }
        } else {
            return None;
        };
        Some(Gesture::Swipe(way))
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
    fn a_finger_that_goes_over_the_screen_goes_one_way() {
        let left = Gesture::Swipe(Way::Left);
        assert_eq!(play(&[(300, 100), (200, 110), (120, 120)]), [left]);
        assert_eq!(play(&[(300, 100), (380, 90)]), [Gesture::Swipe(Way::Right)]);
        assert_eq!(play(&[(300, 100), (310, 20)]), [Gesture::Swipe(Way::Up)]);
        assert_eq!(play(&[(300, 100), (290, 200)]), [Gesture::Swipe(Way::Down)]);
        assert_eq!(play(&[(300, 100), (360, 160)]), []);
        // It came back: the reader changed their mind.
        assert_eq!(play(&[(300, 100), (200, 100), (300, 100)]), []);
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
