//! What the reader can change of the whole application.

use hearth_ink::canvas::{BLACK, Rect};
use hearth_ink::text::Align;
use hearth_reader_core::state::Setting;

use super::Scene;
use super::parts::{head, label};
use crate::action::Action;
use crate::paint::{BUTTON, FADED, Painter, Pill, SIDE, Size};

pub fn draw(paint: &mut Painter<'_, Action>, scene: &mut Scene<'_>) {
    let words = scene.words;
    let top = head(paint, scene, words.settings);
    let server = scene.state.server();
    let (detail, answer) = match server {
        Some(account) => (
            words.signed_in(&account.name, account.site()),
            words.sign_out,
        ),
        None => (words.server_detail.to_owned(), words.link),
    };
    let settings = scene.state.settings();
    let row = settings
        .iter()
        .position(|it| *it == Setting::Server)
        .unwrap_or_default();
    let side = paint.px(SIDE);
    let width = paint.canvas.bounds().width - 2 * side;
    paint.rule(Rect::new(side, top, width, 0));
    let pill = label(answer, false);
    let right = side + width - paint.pill_width(pill);
    let line = paint.look(Size::Body, BLACK).line;
    let text = right - paint.px(36) - side;
    let title = Rect::new(side, top + paint.px(32), text, line);
    paint.line(words.server, Size::Body, BLACK, title, Align::Left);
    let caption = paint.look(Size::Caption, FADED).line;
    let place = Rect::new(side, title.bottom() + paint.px(4), text, 3 * caption);
    let used = paint.text(&detail, Size::Caption, FADED, place);
    let bottom = place.y + used + paint.px(32);
    let middle = (top + bottom - paint.px(BUTTON)) / 2;
    paint.pill((right, middle), pill, Action::Choose(row, 0));
    paint.rule(Rect::new(side, bottom, width, 0));
    let quit = Pill {
        icon: Some("power"),
        label: Some(words.quit),
        ..Pill::default()
    };
    paint.pill((side, bottom + paint.px(48)), quit, Action::Quit);
}
