//! The parts that the screens are made of: buttons, bars and lines of text, each
//! with what a touch on it does.

use hearth_ink::canvas::{BLACK, Canvas, Rect, Shade, WHITE};
use hearth_ink::text::{Align, Look, Writer};
use hearth_ink::touch::Places;

use crate::action::Side;
use crate::icons;
use crate::pictures::Seen;

/// The width that the measures are given for, in pixels: the others follow.
pub const DRAWN_FOR: i32 = 1236;

/// What is less important, still dark enough for ink.
pub const FADED: Shade = 85;
/// Of what is only there to be told apart.
pub const LINE: Shade = 187;

/// The space at the sides of a screen.
pub const SIDE: i32 = 56;
/// The height of a button.
pub const BUTTON: i32 = 92;
pub const EDGE: i32 = 3;
const ICON: i32 = 52;
const BAR: i32 = 10;
const KNOB: i32 = 52;

/// The sizes of the text: that of a title, of the heading of a row, of most of it,
/// and of what is under a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Title,
    Heading,
    Body,
    Caption,
}

/// Draws one screen.
pub struct Painter<'a, A> {
    pub canvas: Canvas,
    writer: &'a mut Writer,
    places: Places<A>,
}

/// A button: an icon, a label, or both.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pill<'a> {
    pub icon: Option<&'a str>,
    pub label: Option<&'a str>,
    /// White on black: the first thing to do, or what is chosen.
    pub is_on: bool,
}

impl<'a, A> Painter<'a, A> {
    /// Over a white page.
    pub fn new((width, height): (u16, u16), writer: &'a mut Writer) -> Self {
        Self::over(Canvas::new(width, height), writer)
    }

    pub fn over(canvas: Canvas, writer: &'a mut Writer) -> Self {
        Self {
            canvas,
            writer,
            places: Places::default(),
        }
    }

    pub fn finish(self) -> (Canvas, Places<A>) {
        (self.canvas, self.places)
    }

    /// A measure on this screen, in pixels.
    pub fn px(&self, measure: i32) -> i32 {
        measure * self.canvas.bounds().width / DRAWN_FOR
    }

    pub fn look(&self, size: Size, shade: Shade) -> Look {
        let (size, line) = match size {
            Size::Title => (64, 76),
            Size::Heading => (44, 56),
            Size::Body => (40, 52),
            Size::Caption => (34, 44),
        };
        Look {
            size: self.px(size) as f32,
            line: self.px(line),
            weight: 500.0,
            shade,
        }
    }

    /// What a touch there does, over what was put before.
    pub fn answer(&mut self, rect: Rect, action: A) {
        self.places.put(rect, action);
    }

    /// Several lines at most as high as the rectangle; tells how high they are.
    pub fn text(&mut self, text: &str, size: Size, shade: Shade, rect: Rect) -> i32 {
        let look = self.look(size, shade);
        self.writer
            .write_all(&mut self.canvas, text, look, rect, Align::Left)
    }

    /// How many lines a text takes in this width, up to so many.
    pub fn count_lines(&mut self, text: &str, size: Size, width: i32, most: usize) -> i32 {
        let look = self.look(size, BLACK);
        self.writer.lines(text, look, width, most).len() as i32
    }

    /// One line, from the top of the rectangle.
    pub fn line(&mut self, text: &str, size: Size, shade: Shade, rect: Rect, align: Align) {
        let look = self.look(size, shade);
        self.writer.write(&mut self.canvas, text, look, rect, align);
    }

    /// One line, half way down the rectangle.
    pub fn middle_line(&mut self, text: &str, size: Size, shade: Shade, rect: Rect) {
        let line = self.look(size, shade).line;
        let top = rect.y + (rect.height - line) / 2;
        let place = Rect::new(rect.x, top, rect.width, line);
        self.line(text, size, shade, place, Align::Left);
    }

    pub fn width(&mut self, text: &str, size: Size) -> i32 {
        let look = self.look(size, BLACK);
        self.writer.width(text, look)
    }

    /// An icon and what it stands for, at the left of a line.
    pub fn labelled(&mut self, icon: &str, label: &str, row: Rect) {
        let side = self.px(ICON);
        self.icon(icon, side, BLACK, Rect::new(row.x, row.y, side, row.height));
        let left = row.x + side + self.px(18);
        let place = Rect::new(left, row.y, row.right() - left, row.height);
        self.middle_line(label, Size::Body, BLACK, place);
    }

    /// The shape of a button, black when it is on.
    pub fn frame(&mut self, rect: Rect, is_on: bool) {
        let edge = self.px(EDGE).max(1);
        let inside = if is_on { BLACK } else { WHITE };
        self.canvas.framed(rect, rect.height / 2, edge, inside);
    }

    /// In the middle of a rectangle.
    pub fn icon(&mut self, name: &str, side: i32, shade: Shade, rect: Rect) {
        let square = Rect::new(
            rect.x + (rect.width - side) / 2,
            rect.y + (rect.height - side) / 2,
            side,
            side,
        );
        self.canvas
            .shape(icons::path(name), icons::VIEW, square, shade);
    }

    pub fn pill_width(&mut self, pill: Pill<'_>) -> i32 {
        let icon = if pill.icon.is_some() {
            self.px(ICON)
        } else {
            0
        };
        match pill.label {
            None => self.px(BUTTON),
            Some(label) => {
                let gap = if icon > 0 { self.px(16) } else { 0 };
                2 * self.px(36) + icon + gap + self.width(label, Size::Body)
            }
        }
    }

    /// Puts a button at this place, and tells where it is.
    pub fn pill(&mut self, (x, y): (i32, i32), pill: Pill<'_>, action: A) -> Rect {
        let rect = Rect::new(x, y, self.pill_width(pill), self.px(BUTTON));
        self.frame(rect, pill.is_on);
        let shade = if pill.is_on { WHITE } else { BLACK };
        let side = self.px(ICON);
        match (pill.icon, pill.label) {
            (Some(icon), None) => self.icon(icon, side, shade, rect),
            (icon, Some(label)) => {
                let mut left = rect.x + self.px(36);
                if let Some(icon) = icon {
                    self.icon(icon, side, shade, Rect::new(left, y, side, rect.height));
                    left += side + self.px(16);
                }
                let place = Rect::new(left, y, rect.right() - left, rect.height);
                self.middle_line(label, Size::Body, shade, place);
            }
            (None, None) => {}
        }
        self.answer(rect, action);
        rect
    }

    /// How much of something is done, from 0 to 1.
    pub fn bar(&mut self, place: (i32, i32), width: i32, share: f64) {
        self.bar_from(place, width, share, Side::Left);
    }

    /// Tells where the bar is, and where what is done ends.
    fn bar_from(&mut self, (x, y): (i32, i32), width: i32, share: f64, from: Side) -> (Rect, i32) {
        let rect = Rect::new(x, y, width, self.px(BAR));
        let radius = rect.height / 2;
        self.canvas.framed(rect, radius, self.px(2).max(1), WHITE);
        let done = (f64::from(width) * share.clamp(0.0, 1.0)).round() as i32;
        let (left, end) = match from {
            Side::Left => (x, x + done),
            Side::Right => (rect.right() - done, rect.right() - done),
        };
        let done = Rect::new(left, y, done, rect.height);
        self.canvas.round(done, radius, BLACK);
        (rect, end)
    }

    /// The same, that a finger moves, from the side where it starts. It answers over a
    /// height that a finger does not miss.
    pub fn slider(
        &mut self,
        (x, y): (i32, i32),
        width: i32,
        (share, from): (f64, Side),
        action: A,
    ) {
        let (bar, end) = self.bar_from((x, y), width, share, from);
        let knob = self.px(KNOB);
        let round = Rect::new(end - knob / 2, y + (bar.height - knob) / 2, knob, knob);
        self.canvas.round(round, knob / 2, BLACK);
        // The knob goes past the ends by its half.
        let reach = self.px(BUTTON);
        let place = Rect::new(
            x - knob / 2,
            y + (bar.height - reach) / 2,
            width + knob,
            reach,
        );
        self.answer(place, action);
    }

    pub fn toggle(&mut self, (x, y): (i32, i32), is_on: bool) -> Rect {
        let rect = Rect::new(x, y, self.px(112), self.px(60));
        let inside = if is_on { BLACK } else { WHITE };
        let edge = self.px(EDGE).max(1);
        self.canvas.framed(rect, rect.height / 2, edge, inside);
        let knob = rect.inset(self.px(9)).height;
        let left = if is_on {
            rect.right() - self.px(9) - knob
        } else {
            x + self.px(9)
        };
        let round = Rect::new(left, y + self.px(9), knob, knob);
        self.canvas.round(round, knob / 2, WHITE - inside);
        rect
    }

    /// A thin line across a rectangle, at its top.
    pub fn rule(&mut self, rect: Rect) {
        let thick = self.px(2).max(1);
        self.canvas
            .fill(Rect::new(rect.x, rect.y, rect.width, thick), LINE);
    }

    /// A picture in the middle of this place, or its empty shape until it is there.
    pub fn cover(&mut self, place: Rect, seen: &Seen) {
        let (radius, edge) = (self.px(14), self.px(2).max(1));
        if let Seen::There(picture) = seen {
            let (width, height) = (picture.width as i32, picture.height as i32);
            let left = place.x + (place.width - width) / 2;
            let top = place.y + (place.height - height) / 2;
            let rect = Rect::new(left, top, width, height);
            self.canvas
                .framed_picture(rect, radius, edge, &picture.pixels);
        } else {
            self.canvas.framed(place, radius, edge, WHITE);
            if matches!(seen, Seen::Missing) {
                self.icon("book-open", self.px(96), LINE, place);
            }
        }
    }

    /// A white sheet over the screen, with an edge.
    pub fn card(&mut self, rect: Rect) {
        let edge = self.px(EDGE).max(1);
        let radius = self.px(32);
        self.canvas.framed(rect, radius, edge, WHITE);
    }
}

/// Where a finger is on a slider that answers over this place, on a screen of this
/// width, from 0 at its left end to 1.
pub fn share_at(place: Rect, screen: i32, x: i32) -> f64 {
    let knob = KNOB * screen / DRAWN_FOR;
    let share = f64::from(x - place.x - knob / 2) / f64::from((place.width - knob).max(1));
    share.clamp(0.0, 1.0)
}
