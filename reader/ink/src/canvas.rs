//! A picture in greys, and what is drawn on it.

use kurbo::{BezPath, PathEl, Point};
use swash::zeno::{Command, Mask, PathBuilder, Placement, Transform, Vector};

/// From 0 for black to 255 for white, as the screens want it.
pub type Shade = u8;

pub const BLACK: Shade = 0;
pub const WHITE: Shade = 255;

/// In pixels, from the top left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The same, smaller by this much on each side, or larger when it is negative.
    pub const fn inset(self, by: i32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            self.width - 2 * by,
            self.height - 2 * by,
        )
    }

    /// What they have in common, which may be empty.
    pub fn within(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = self.right().min(other.right()) - x;
        let height = self.bottom().min(other.bottom()) - y;
        Self::new(x, y, width.max(0), height.max(0))
    }
}

/// How much of each pixel something covers, and where it goes.
#[derive(Debug, Clone, Copy)]
pub struct Stamp<'a> {
    pub place: Rect,
    /// From 0 to 255, row after row.
    pub cover: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Shade>,
}

impl Canvas {
    /// All white.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width: width.into(),
            height: height.into(),
            pixels: vec![WHITE; usize::from(width) * usize::from(height)],
        }
    }

    pub const fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    /// Row after row.
    pub fn pixels(&self) -> &[Shade] {
        &self.pixels
    }

    /// The pixels of a row, from one column to another, both of which are there.
    pub fn row(&self, y: i32, left: i32, right: i32) -> &[Shade] {
        &self.pixels[self.index(left, y)..self.index(right, y)]
    }

    fn row_mut(&mut self, y: i32, left: i32, right: i32) -> &mut [Shade] {
        let (start, end) = (self.index(left, y), self.index(right, y));
        &mut self.pixels[start..end]
    }

    /// Only for what is within the bounds.
    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    pub fn fill(&mut self, rect: Rect, shade: Shade) {
        let rect = rect.within(self.bounds());
        for y in rect.y..rect.bottom() {
            self.row_mut(y, rect.x, rect.right()).fill(shade);
        }
    }

    /// Black becomes white, for those who read in the dark.
    pub fn invert(&mut self, rect: Rect) {
        let rect = rect.within(self.bounds());
        for y in rect.y..rect.bottom() {
            for pixel in self.row_mut(y, rect.x, rect.right()) {
                *pixel = WHITE - *pixel;
            }
        }
    }

    /// Fills a rectangle whose corners are round.
    pub fn round(&mut self, rect: Rect, radius: i32, shade: Shade) {
        if rect.is_empty() {
            return;
        }
        let radius = radius.min(rect.width / 2).min(rect.height / 2) as f32;
        let mut path: Vec<Command> = Vec::new();
        let (width, height) = (rect.width as f32, rect.height as f32);
        path.add_round_rect((0.0, 0.0), width, height, radius, radius);
        let (cover, placement) = Mask::new(&path).render();
        self.stamp(&stamp(&cover, placement, (rect.x, rect.y)), shade);
    }

    /// Fills a shape given by the path data of an SVG file, whose square view box has
    /// this side, over a square of the picture.
    pub fn shape(&mut self, path: &str, view: f32, square: Rect, shade: Shade) {
        let Ok(path) = BezPath::from_svg(path) else {
            return;
        };
        let commands: Vec<Command> = path.iter().map(command).collect();
        let scale = square.width as f32 / view;
        let (cover, placement) = Mask::new(&commands)
            .transform(Some(Transform::scale(scale, scale)))
            .render();
        self.stamp(&stamp(&cover, placement, (square.x, square.y)), shade);
    }

    /// The same with an edge around what it is filled with.
    pub fn framed(&mut self, rect: Rect, radius: i32, edge: i32, inside: Shade) {
        self.round(rect, radius, BLACK);
        self.round(rect.inset(edge), radius - edge, inside);
    }

    /// Puts something in one shade, over what is there.
    pub fn stamp(&mut self, stamp: &Stamp<'_>, shade: Shade) {
        let place = stamp.place;
        let seen = place.within(self.bounds());
        if seen.is_empty() {
            return;
        }
        let rows = stamp.cover.chunks_exact(place.width as usize);
        for (y, row) in (place.y..).zip(rows) {
            if y < seen.y || y >= seen.bottom() {
                continue;
            }
            let start = (seen.x - place.x) as usize;
            let covers = &row[start..start + seen.width as usize];
            for (pixel, &cover) in self.row_mut(y, seen.x, seen.right()).iter_mut().zip(covers) {
                *pixel = mix(*pixel, shade, cover);
            }
        }
    }

    /// Puts another picture in greys, row after row, as wide as its place.
    pub fn picture(&mut self, place: Rect, pixels: &[Shade]) {
        let seen = place.within(self.bounds());
        if seen.is_empty() {
            return;
        }
        let rows = pixels.chunks_exact(place.width as usize);
        for (y, row) in (place.y..).zip(rows) {
            if y >= seen.y && y < seen.bottom() {
                let start = (seen.x - place.x) as usize;
                let shown = &row[start..start + seen.width as usize];
                self.row_mut(y, seen.x, seen.right()).copy_from_slice(shown);
            }
        }
    }

    /// The same with round corners and an edge.
    pub fn framed_picture(&mut self, place: Rect, radius: i32, edge: i32, pixels: &[Shade]) {
        self.framed(place, radius, edge, BLACK);
        let inside = place.inset(edge);
        let mut mask = Self::new(
            place.width.clamp(0, i32::from(u16::MAX)) as u16,
            place.height.clamp(0, i32::from(u16::MAX)) as u16,
        );
        let hole = Rect::new(edge, edge, inside.width, inside.height);
        mask.round(hole, radius - edge, BLACK);
        let seen = place.within(self.bounds());
        for y in seen.y..seen.bottom() {
            let row = (y - place.y) as usize * place.width as usize;
            let start = row + (seen.x - place.x) as usize;
            let end = start + seen.width as usize;
            let (Some(from), Some(masked)) = (pixels.get(start..end), mask.pixels.get(start..end))
            else {
                return;
            };
            let below = self.row_mut(y, seen.x, seen.right()).iter_mut();
            for ((pixel, from), masked) in below.zip(from).zip(masked) {
                *pixel = mix(*pixel, *from, WHITE - masked);
            }
        }
    }

    /// The smallest rectangle that has all that is not the same on the other,
    /// which is as large; `None` when nothing changed.
    pub fn changed(&self, other: &Self) -> Option<Rect> {
        let width = self.width.max(1) as usize;
        let rows = self.pixels.chunks_exact(width);
        let mut changed: Option<(i32, i32, i32, i32)> = None;
        for (y, (row, before)) in (0..).zip(rows.zip(other.pixels.chunks_exact(width))) {
            if row == before {
                continue;
            }
            let differs = |(one, two): (&Shade, &Shade)| one != two;
            let first = row.iter().zip(before).position(differs).unwrap_or(0) as i32;
            let last = row.iter().zip(before).rposition(differs).unwrap_or(0) as i32;
            let (left, right, top, _) = changed.unwrap_or((first, last, y, y));
            changed = Some((left.min(first), right.max(last), top, y));
        }
        let (left, right, top, bottom) = changed?;
        Some(Rect::new(left, top, right + 1 - left, bottom + 1 - top))
    }
}

/// What was drawn from an origin that goes there.
fn stamp(cover: &[u8], placement: Placement, (x, y): (i32, i32)) -> Stamp<'_> {
    let (width, height) = (placement.width as i32, placement.height as i32);
    Stamp {
        place: Rect::new(x + placement.left, y + placement.top, width, height),
        cover,
    }
}

fn mix(under: Shade, over: Shade, cover: u8) -> Shade {
    let cover = u16::from(cover);
    let sum = u16::from(under) * (255 - cover) + u16::from(over) * cover;
    ((sum + 127) / 255) as Shade
}

fn command(element: PathEl) -> Command {
    let at = |point: Point| Vector::new(point.x as f32, point.y as f32);
    match element {
        PathEl::MoveTo(to) => Command::MoveTo(at(to)),
        PathEl::LineTo(to) => Command::LineTo(at(to)),
        PathEl::QuadTo(control, to) => Command::QuadTo(at(control), at(to)),
        PathEl::CurveTo(first, second, to) => Command::CurveTo(at(first), at(second), at(to)),
        PathEl::ClosePath => Command::Close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_over_the_edge_is_not_drawn() {
        let mut canvas = Canvas::new(4, 3);
        canvas.fill(Rect::new(-2, -2, 3, 3), BLACK);
        canvas.fill(Rect::new(9, 9, 3, 3), BLACK);
        canvas.picture(Rect::new(3, 2, 2, 2), &[10, 20, 30, 40]);
        let cover = [255; 9];
        let place = Rect::new(-2, 1, 3, 3);
        canvas.stamp(
            &Stamp {
                place,
                cover: &cover,
            },
            50,
        );
        let expected = [0, 255, 255, 255, 50, 255, 255, 255, 50, 255, 255, 10];
        assert_eq!(canvas.pixels(), expected);
    }

    #[test]
    fn corners_are_round_and_the_middle_is_full() {
        let mut canvas = Canvas::new(40, 30);
        canvas.framed(Rect::new(0, 0, 40, 30), 10, 3, WHITE);
        assert_eq!(canvas.row(0, 0, 1), [WHITE]);
        assert_eq!(canvas.row(0, 20, 21), [BLACK]);
        assert_eq!(canvas.row(15, 0, 5), [BLACK, BLACK, BLACK, WHITE, WHITE]);
    }

    #[test]
    fn a_shape_is_drawn_to_its_size() {
        let mut canvas = Canvas::new(20, 20);
        canvas.shape("M2,2H6V6H2Z", 8.0, Rect::new(2, 2, 16, 16), BLACK);
        let expected = |x: i32| if (6..14).contains(&x) { BLACK } else { WHITE };
        let row: Vec<Shade> = (0..20).map(expected).collect();
        assert_eq!(canvas.row(10, 0, 20), row);
        assert_eq!(canvas.row(5, 0, 20), [WHITE; 20]);
    }

    /// The icons write one arc after the other so.
    #[test]
    fn arcs_that_follow_each_other_are_drawn() {
        let mut canvas = Canvas::new(8, 8);
        canvas.shape(
            "M8,4A4,4,0,0,1,0,4,4,4,0,0,1,8,4Z",
            8.0,
            canvas.bounds(),
            BLACK,
        );
        assert_eq!(canvas.row(1, 3, 5), [BLACK; 2]);
        assert_eq!(canvas.row(6, 3, 5), [BLACK; 2]);
    }

    #[test]
    fn only_what_changed_is_shown_again() {
        let before = Canvas::new(10, 10);
        let mut after = before.clone();
        assert_eq!(after.changed(&before), None);
        after.fill(Rect::new(6, 2, 2, 1), BLACK);
        after.fill(Rect::new(3, 5, 1, 2), BLACK);
        assert_eq!(after.changed(&before), Some(Rect::new(3, 2, 5, 5)));
    }
}
