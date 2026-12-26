//! What a finger does.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use hearth_controller::buttons::Button;
use hearth_design::text_entry::{Input, TouchPhase, char_index};
use hearth_kit_ui::keyboard::retype;

use super::music::ffi::{self, Music};
use crate::browsing::{self, Action, Entry, Section, Setting, Spot};
use crate::playing::{self, Control, Face};
use crate::stage::Target;

fn page(section: i32) -> Option<Section> {
    let section = ffi::Section { repr: section };
    match section {
        ffi::Section::Home => Some(Section::Home),
        ffi::Section::Albums => Some(Section::Albums),
        ffi::Section::Artists => Some(Section::Artists),
        ffi::Section::Playlists => Some(Section::Playlists),
        ffi::Section::Search => Some(Section::Search),
        _ => None,
    }
}

fn setting(setting: i32) -> Option<Setting> {
    match (ffi::Setting { repr: setting }) {
        ffi::Setting::Server => Some(Setting::Server),
        ffi::Setting::Device => Some(Setting::Device),
        ffi::Setting::Drives => Some(Setting::Drives),
        ffi::Setting::Updates => Some(Setting::Updates),
        _ => None,
    }
}

fn control(focus: i32) -> Option<playing::Target> {
    let focus = ffi::Focus { repr: focus };
    Some(match focus {
        ffi::Focus::Shuffle => playing::Target::Control(Control::Shuffle),
        ffi::Focus::ToPrevious => playing::Target::Control(Control::Previous),
        ffi::Focus::Play => playing::Target::Control(Control::Play),
        ffi::Focus::ToNext => playing::Target::Control(Control::Next),
        ffi::Focus::Repeat => playing::Target::Control(Control::Repeat),
        ffi::Focus::ToWords => playing::Target::Way(Face::Words),
        ffi::Focus::ToQueue => playing::Target::Way(Face::Queue),
        _ => return None,
    })
}

/// `at` is the page, the control or the place of what is touched, or its row, and
/// `column` its place there.
fn target(touched: ffi::Touched, at: i32, column: i32) -> Option<Target> {
    use browsing::Target as Browsed;
    use playing::Target as Played;

    let place = usize::try_from(at);
    let column = usize::try_from(column);
    Some(match touched {
        ffi::Touched::Settings => Target::Browsing(Browsed::Entry(Entry::Settings)),
        ffi::Touched::Page => Target::Browsing(Browsed::Entry(Entry::Page(page(at)?))),
        ffi::Touched::Card => Target::Browsing(Browsed::Card {
            row: place.ok()?,
            column: column.ok()?,
        }),
        ffi::Touched::Cell => Target::Browsing(Browsed::Cell(place.ok()?)),
        ffi::Touched::Listen => Target::Browsing(Browsed::Spot(Spot::Action(Action::Listen))),
        ffi::Touched::Mix => Target::Browsing(Browsed::Spot(Spot::Action(Action::Shuffle))),
        ffi::Touched::Download => Target::Browsing(Browsed::Spot(Spot::Action(Action::Download))),
        ffi::Touched::More => Target::Browsing(Browsed::Spot(Spot::Action(Action::More))),
        ffi::Touched::Song => Target::Browsing(Browsed::Spot(Spot::Song(place.ok()?))),
        ffi::Touched::Letter => Target::Browsing(Browsed::Key(place.ok()?)),
        ffi::Touched::Hit => Target::Browsing(Browsed::Found {
            row: place.ok()?,
            column: column.ok()?,
        }),
        ffi::Touched::Choice => Target::Browsing(Browsed::Choice(place.ok()?)),
        ffi::Touched::Button => Target::Browsing(Browsed::Button),
        ffi::Touched::Setting => Target::Browsing(Browsed::Setting(setting(at)?)),
        ffi::Touched::Control => Target::Playing(control(at)?),
        ffi::Touched::Line => Target::Playing(Played::Line(place.ok()?)),
        ffi::Touched::Upcoming => Target::Playing(Played::Upcoming(place.ok()?)),
        ffi::Touched::Removal => Target::Playing(Played::Removal(place.ok()?)),
        ffi::Touched::Answer => Target::Answer(place.ok()?),
        _ => return None,
    })
}

impl Music {
    pub fn touch(self: Pin<&mut Self>, touched: ffi::Touched, at: i32, column: i32) {
        self.touch_with(target(touched, at, column), Button::Confirm);
    }

    pub fn hold(self: Pin<&mut Self>, touched: ffi::Touched, at: i32, column: i32) {
        self.touch_with(target(touched, at, column), Button::Menu);
    }

    fn touch_with(mut self: Pin<&mut Self>, target: Option<Target>, button: Button) {
        if let Some(target) = target {
            self.as_mut().rust_mut().stage.touch(target, button);
            self.show_after(true);
        }
    }

    pub fn go_back(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.press(Button::Back);
        self.show_after(true);
    }

    /// The gesture of the system: from the home, it leaves the music in the background.
    pub fn go_back_or_hide(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().stage.go_back() {
            self.show_after(true);
        } else {
            self.hidden();
        }
    }

    pub fn go_to_player(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.go_to_player();
        self.show_after(true);
    }

    pub fn toggle(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.toggle();
        self.show_after(true);
    }

    pub fn quit(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.ask_to_quit();
        self.show_after(true);
    }

    pub fn slide(mut self: Pin<&mut Self>, part: f64, has_left: bool) {
        self.as_mut().rust_mut().stage.slide(part, has_left);
        self.show_after(true);
    }

    pub fn cancel_slide(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.cancel_slide();
        self.show_after(true);
    }

    pub fn touch_keyboard(self: Pin<&mut Self>, finger: i32, phase: i32, x: f64, y: f64) {
        self.type_in(Input::Touch {
            finger,
            phase: TouchPhase { repr: phase }.into(),
            x,
            y,
        });
    }

    pub fn place_caret(self: Pin<&mut Self>, position: i32) {
        if let Some(linking) = self.rust().stage.linking() {
            let index = char_index(&linking.entry().text(), position);
            self.type_in(Input::PlaceCaret(index));
        }
    }

    pub fn retype(mut self: Pin<&mut Self>, text: &QString) {
        let Some(linking) = self.rust().stage.linking() else {
            return;
        };
        for input in retype(linking.entry(), &text.to_string()) {
            self.as_mut().rust_mut().stage.type_in(input);
        }
        self.show_after(true);
    }

    pub fn look_for(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut()
            .rust_mut()
            .stage
            .browsing
            .look_for(&text.to_string());
        self.show_after(true);
    }

    pub fn accept_typing(self: Pin<&mut Self>) {
        self.type_in(Input::Done);
    }

    pub fn cancel_typing(self: Pin<&mut Self>) {
        self.type_in(Input::Cancel);
    }

    fn type_in(mut self: Pin<&mut Self>, input: Input) {
        self.as_mut().rust_mut().stage.type_in(input);
        self.show_after(true);
    }
}
