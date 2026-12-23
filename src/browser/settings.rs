//! What the view reads of the settings, and where they are kept.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use tracing::warn;

use super::{BrowserRust, Described, number, put, put_text};
use crate::bridge::browser::ffi::{Browser, Setting as ViewSetting, Size as ViewSize};
use crate::pictures::Kind;
use crate::preferences::{Kept, Size};
use crate::settings::{Setting, Value};

impl BrowserRust {
    /// What this console keeps for the viewer.
    fn kept(&self) -> Kept {
        let viewer = &self.account.session.viewer;
        let kept = self.preferences.as_ref().and_then(|it| it.of(viewer));
        kept.unwrap_or_default()
    }

    fn keep_preferences(&mut self, kept: Kept) {
        if let Some(preferences) = &mut self.preferences
            && let Err(error) = preferences.keep(&self.account.session.viewer, kept)
        {
            warn!(%error, "the preferences are not kept");
        }
    }

    /// Follows what the server knows of the taste of the viewer.
    pub(super) fn renew_preferences(&mut self) {
        let on_server = &self.browse.library().viewer.taste;
        self.browse.settings.preferences = self.kept().preferences(on_server);
    }

    fn describe_value(&self, value: &Value) -> Described {
        let mut described = Described::default();
        match value {
            Value::Original => put(&mut described, "original", &true),
            Value::NoSubtitles => {}
            Value::Language(language) => {
                let name = self.browse.settings.names().name(language);
                put_text(&mut described, "language", Some(&name));
            }
            Value::Size(size) => {
                put(&mut described, "size", &view_size(*size).repr);
                put(&mut described, "scale", &size.scale());
            }
        }
        described
    }
}

impl Browser {
    pub fn viewer(&self) -> Described {
        let state = self.rust();
        let viewer = &state.browse.library().viewer;
        let picture = viewer.picture.as_ref();
        let picture = picture.map(|version| state.address(Kind::Viewer, &viewer.id, version));
        let mut described = Described::default();
        put_text(&mut described, "name", Some(&viewer.name));
        put_text(&mut described, "picture", picture.as_ref());
        described
    }

    pub fn console_language(&self) -> cxx_qt_lib::QString {
        let settings = &self.rust().browse.settings;
        let name = settings.console().map(|it| settings.names().name(it));
        name.unwrap_or_default().into()
    }

    pub fn setting(&self) -> i32 {
        number(self.rust().browse.settings.row())
    }

    pub fn setting_count(&self) -> i32 {
        number(Setting::ALL.len())
    }

    pub fn setting_at(&self, row: i32) -> Described {
        let state = self.rust();
        let setting = usize::try_from(row)
            .ok()
            .and_then(|row| Setting::ALL.get(row));
        setting.map_or_else(Described::default, |setting| {
            let value = state.browse.settings.value(*setting);
            let mut described = state.describe_value(&value);
            put(&mut described, "setting", &view_setting(*setting).repr);
            described
        })
    }

    pub fn listing(&self) -> bool {
        self.rust().browse.settings.values().is_some()
    }

    pub fn value(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(-1, |list| number(list.row))
    }

    pub fn value_count(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(0, |list| number(list.values.len()))
    }

    pub fn close_values(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(0, |list| number(list.close))
    }

    pub fn value_at(&self, row: i32) -> Described {
        let state = self.rust();
        let settings = &state.browse.settings;
        let value = settings.values().and_then(|list| {
            let value = list.values.get(usize::try_from(row).ok()?)?;
            Some((value, *value == settings.value(list.setting)))
        });
        value.map_or_else(Described::default, |(value, is_current)| {
            let mut described = state.describe_value(value);
            put(&mut described, "current", &is_current);
            described
        })
    }

    /// Keeps the preferences that the viewer has just changed.
    pub(super) fn keep_preferences(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let mut kept = state.kept();
        let preferences = state.browse.settings.preferences.clone();
        kept.choose(preferences, &state.browse.library().viewer.taste);
        state.keep_preferences(kept);
        self.as_mut().renew();
        self.tell_taste();
    }

    /// Tells the server the taste of the viewer, if it does not know it.
    pub(super) fn tell_taste(self: Pin<&mut Self>) {
        let state = self.rust();
        let Some(taste) = state.kept().untold().cloned() else {
            return;
        };
        let account = state.account.clone();
        let console = state.browse.settings.console().cloned();
        let viewer = self.qt_thread();
        state.teller.run(move || {
            let told = account
                .server()
                .prefer(&account.session, &taste, console.as_ref());
            match told {
                Ok(on_server) => {
                    // Nothing to show once the window has closed.
                    let _ = viewer.queue(move |mut browser| {
                        let mut state = browser.as_mut().rust_mut();
                        let mut kept = state.kept();
                        kept.told(&taste, on_server);
                        state.keep_preferences(kept);
                        // What was read before is out of date.
                        browser.ask();
                    });
                }
                Err(error) => warn!(%error, "the server does not know what the viewer likes"),
            }
        });
    }
}

fn view_setting(setting: Setting) -> ViewSetting {
    match setting {
        Setting::Voices => ViewSetting::Voices,
        Setting::Subtitles => ViewSetting::Subtitles,
        Setting::SubtitlesSize => ViewSetting::SubtitlesSize,
    }
}

fn view_size(size: Size) -> ViewSize {
    match size {
        Size::Small => ViewSize::Small,
        Size::Medium => ViewSize::Medium,
        Size::Large => ViewSize::Large,
    }
}
