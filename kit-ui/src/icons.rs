//! The `KitIcons` QML singleton: the Phosphor icons that `Hearth.Design` does not
//! have.

// The code that cxx-qt generates.
#![allow(unsafe_code)]

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    // SAFETY: a type from cxx-qt-lib, declared with the header that defines
    // it.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type KitIcons = super::KitIconsRust;

        /// The path data of an icon that `Icons` does not have; empty for a name
        /// without one.
        #[qinvokable]
        fn path(self: &KitIcons, name: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;

/// An icon in both styles names its other one, as those of `Hearth.Design` do.
const ICONS: [(&str, &str); 38] = [
    (
        "arrow-counter-clockwise",
        include_str!("../assets/phosphor/arrow-counter-clockwise-bold.svg"),
    ),
    (
        "arrow-left",
        include_str!("../assets/phosphor/arrow-left-bold.svg"),
    ),
    (
        "arrow-right",
        include_str!("../assets/phosphor/arrow-right-bold.svg"),
    ),
    (
        "book-open",
        include_str!("../assets/phosphor/book-open-bold.svg"),
    ),
    (
        "bookmark-simple",
        include_str!("../assets/phosphor/bookmark-simple-bold.svg"),
    ),
    (
        "bookmark-simple-fill",
        include_str!("../assets/phosphor/bookmark-simple-fill.svg"),
    ),
    ("books", include_str!("../assets/phosphor/books-bold.svg")),
    (
        "broadcast",
        include_str!("../assets/phosphor/broadcast-bold.svg"),
    ),
    (
        "cards-three",
        include_str!("../assets/phosphor/cards-three-bold.svg"),
    ),
    (
        "dots-three",
        include_str!("../assets/phosphor/dots-three-bold.svg"),
    ),
    ("file", include_str!("../assets/phosphor/file-bold.svg")),
    (
        "film-strip",
        include_str!("../assets/phosphor/film-strip-bold.svg"),
    ),
    (
        "film-strip-fill",
        include_str!("../assets/phosphor/film-strip-fill.svg"),
    ),
    ("house", include_str!("../assets/phosphor/house-bold.svg")),
    (
        "house-fill",
        include_str!("../assets/phosphor/house-fill.svg"),
    ),
    (
        "list-bullets",
        include_str!("../assets/phosphor/list-bullets-bold.svg"),
    ),
    (
        "magnifying-glass",
        include_str!("../assets/phosphor/magnifying-glass-bold.svg"),
    ),
    (
        "microphone-stage",
        include_str!("../assets/phosphor/microphone-stage-bold.svg"),
    ),
    (
        "monitor-play",
        include_str!("../assets/phosphor/monitor-play-bold.svg"),
    ),
    (
        "monitor-play-fill",
        include_str!("../assets/phosphor/monitor-play-fill.svg"),
    ),
    (
        "music-notes",
        include_str!("../assets/phosphor/music-notes-fill.svg"),
    ),
    ("pause", include_str!("../assets/phosphor/pause-fill.svg")),
    ("queue", include_str!("../assets/phosphor/queue-bold.svg")),
    ("repeat", include_str!("../assets/phosphor/repeat-bold.svg")),
    (
        "repeat-once",
        include_str!("../assets/phosphor/repeat-once-bold.svg"),
    ),
    ("scroll", include_str!("../assets/phosphor/scroll-bold.svg")),
    (
        "shuffle",
        include_str!("../assets/phosphor/shuffle-bold.svg"),
    ),
    (
        "skip-back",
        include_str!("../assets/phosphor/skip-back-bold.svg"),
    ),
    (
        "skip-back-fill",
        include_str!("../assets/phosphor/skip-back-fill.svg"),
    ),
    (
        "picture-in-picture",
        include_str!("../assets/phosphor/picture-in-picture-bold.svg"),
    ),
    (
        "skip-forward",
        include_str!("../assets/phosphor/skip-forward-fill.svg"),
    ),
    (
        "skip-forward-bold",
        include_str!("../assets/phosphor/skip-forward-bold.svg"),
    ),
    (
        "subtitles",
        include_str!("../assets/phosphor/subtitles-fill.svg"),
    ),
    ("swap", include_str!("../assets/phosphor/swap-bold.svg")),
    (
        "television",
        include_str!("../assets/phosphor/television-simple-bold.svg"),
    ),
    (
        "television-fill",
        include_str!("../assets/phosphor/television-simple-fill.svg"),
    ),
    (
        "text-aa",
        include_str!("../assets/phosphor/text-aa-bold.svg"),
    ),
    (
        "waveform",
        include_str!("../assets/phosphor/waveform-bold.svg"),
    ),
];

#[derive(Default)]
pub struct KitIconsRust;

impl ffi::KitIcons {
    pub fn path(&self, name: &QString) -> QString {
        path(&name.to_string()).into()
    }
}

fn path(name: &str) -> &'static str {
    let icon = ICONS.iter().find(|(it, _)| *it == name);
    icon.and_then(|(_, svg)| svg.split_once(" d=\"")?.1.split_once('"'))
        .map_or("", |(path, _)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_has_a_path() {
        for (name, _) in ICONS {
            assert!(path(name).starts_with('M'), "{name}");
        }
        assert_eq!(path("unknown"), "");
    }
}
