//! The battery, the network and the time, in one button at the top right, and what
//! it opens: the light and airplane mode.

use hearth_ink::canvas::{BLACK, Rect, WHITE};
use hearth_ink::text::Align;

use crate::action::{Action, Side};
use crate::device::{Light, MOST_LIGHT, Network, Status};
use crate::paint::{FADED, Painter, SIDE, Size};
use crate::words::Words;

/// The height of the button, and where it is.
const HEIGHT: i32 = 76;
pub const TOP: i32 = 28;
/// The first line under it.
pub const UNDER: i32 = TOP + HEIGHT;

/// What the button and its card show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub status: Status,
    pub light: Light,
    /// As the reader reads it.
    pub time: String,
    pub is_open: bool,
}

const fn battery(status: Status) -> &'static str {
    match status.battery {
        _ if status.is_charging => "battery-charging",
        None | Some(88..) => "battery-full",
        Some(63..) => "battery-high",
        Some(38..) => "battery-medium",
        Some(13..) => "battery-low",
        Some(_) => "battery-empty",
    }
}

const fn network(network: Network) -> &'static str {
    match network {
        Network::Off => "airplane",
        Network::Away => "wifi-none",
        Network::Connected => "wifi-high",
    }
}

pub fn button(paint: &mut Painter<'_, Action>, now: &Now, words: &Words) {
    let level = now.status.battery.map(|level| words.percent(level));
    let level = level.unwrap_or_default();
    let icon = paint.px(44);
    let (gap, side) = (paint.px(14), paint.px(28));
    let (level_width, time_width) = (
        paint.width(&level, Size::Caption),
        paint.width(&now.time, Size::Caption),
    );
    let width = 2 * side + 2 * icon + 4 * gap + level_width + time_width;
    let right = paint.canvas.bounds().right() - paint.px(SIDE);
    let rect = Rect::new(right - width, paint.px(TOP), width, paint.px(HEIGHT));
    paint.frame(rect, now.is_open);
    let shade = if now.is_open { WHITE } else { BLACK };
    let mut left = rect.x + side;
    for name in [network(now.status.network), battery(now.status)] {
        let place = Rect::new(left, rect.y, icon, rect.height);
        paint.icon(name, icon, shade, place);
        left += icon + gap;
    }
    paint.middle_line(
        &level,
        Size::Caption,
        shade,
        Rect::new(left, rect.y, level_width, rect.height),
    );
    left += level_width + 2 * gap;
    paint.middle_line(
        &now.time,
        Size::Caption,
        shade,
        Rect::new(left, rect.y, time_width, rect.height),
    );
    paint.answer(rect, Action::Status);
}

/// What the button opens, over all the rest.
pub fn card(paint: &mut Painter<'_, Action>, now: &Now, words: &Words) {
    let screen = paint.canvas.bounds();
    // Anywhere else closes it.
    paint.answer(screen, Action::Status);
    let (width, padding) = (paint.px(720), paint.px(40));
    let right = screen.right() - paint.px(SIDE);
    let rect = Rect::new(right - width, paint.px(UNDER + 18), width, paint.px(444));
    paint.card(rect);
    paint.answer(rect, Action::Nothing);
    let inside = rect.inset(padding);
    let mut top = inside.y;
    let line = paint.px(52);
    for (icon, label, step, action) in [
        (
            "sun",
            words.brightness,
            now.light.brightness,
            Action::Brightness,
        ),
        ("moon", words.warmth, now.light.warmth, Action::Warmth),
    ] {
        let row = Rect::new(inside.x, top, inside.width, line);
        paint.labelled(icon, label, row);
        let share = f64::from(step) / f64::from(MOST_LIGHT);
        let level = words.percent((share * 100.0).round() as u8);
        paint.line(&level, Size::Body, FADED, row, Align::Right);
        paint.slider(
            (inside.x, top + line + paint.px(24)),
            inside.width,
            (share, Side::Left),
            action,
        );
        top += paint.px(130);
    }
    paint.rule(Rect::new(inside.x, top, inside.width, 0));
    let row = Rect::new(inside.x, top + paint.px(34), inside.width, line);
    paint.labelled("airplane", words.airplane, row);
    let is_off = now.status.network == Network::Off;
    let left = inside.right() - paint.px(112);
    paint.toggle((left, row.y - paint.px(4)), is_off);
    paint.answer(row.inset(-paint.px(20)), Action::Airplane);
}

/// Said over a page once the battery is nearly empty.
pub fn low_battery(paint: &mut Painter<'_, Action>, level: u8, words: &Words) {
    let text = words.low_battery(level);
    let (icon, gap) = (paint.px(56), paint.px(16));
    let width = paint.width(&text, Size::Body);
    let whole = 2 * paint.px(40) + icon + gap + width;
    let left = (paint.canvas.bounds().width - whole) / 2;
    let rect = Rect::new(left, paint.px(40), whole, paint.px(100));
    paint.frame(rect, false);
    let place = Rect::new(left + paint.px(40), rect.y, icon, rect.height);
    paint.icon("battery-low", icon, BLACK, place);
    let place = Rect::new(place.right() + gap, rect.y, width, rect.height);
    paint.middle_line(&text, Size::Body, BLACK, place);
    paint.answer(rect, Action::Notice);
}
