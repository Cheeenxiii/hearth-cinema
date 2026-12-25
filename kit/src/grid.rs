//! How the focus moves among cards in lines.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    Left,
    Right,
    /// Up by [`LEAP`] lines.
    Previous,
    /// Down by [`LEAP`] lines.
    Next,
}

/// How many lines the longest steps go over.
pub const LEAP: usize = 3;

/// Where a step leads in a grid of `count` cards.
pub fn walk(focus: usize, count: usize, columns: usize, step: Step) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let next = match step {
        Step::Left if !focus.is_multiple_of(columns) => focus - 1,
        Step::Right if focus % columns + 1 < columns => focus + 1,
        Step::Up | Step::Previous => {
            let rows = if step == Step::Up { 1 } else { LEAP };
            focus.checked_sub(rows * columns).or_else(|| {
                (step == Step::Previous && focus >= columns).then_some(focus % columns)
            })?
        }
        // From above the last row, which may be shorter.
        Step::Down if focus / columns < last / columns => (focus + columns).min(last),
        Step::Next if focus / columns < last / columns => (focus + LEAP * columns).min(last),
        _ => return None,
    };
    (next <= last).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_walks_through_a_grid() {
        // Three rows of four cards, the last with two.
        let to = |focus, step| walk(focus, 10, 4, step);
        assert_eq!(to(3, Step::Right), None);
        assert_eq!(to(4, Step::Left), None);
        assert_eq!(to(9, Step::Right), None);
        assert_eq!(to(2, Step::Down), Some(6));
        assert_eq!(to(6, Step::Down), Some(9));
        assert_eq!(to(9, Step::Down), None);
        assert_eq!(to(1, Step::Up), None);
        assert_eq!(to(2, Step::Next), Some(9));
        assert_eq!(to(9, Step::Previous), Some(1));
        assert_eq!(walk(0, 0, 4, Step::Right), None);
    }
}
