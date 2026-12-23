//! Builds the Qt side: the cxx and cxx-qt bridges, the C++ window with the
//! surface that libmpv draws on, and the `Hearth.Cinema` QML module.
//!
//! Qt is found through qmake: `QMAKE`, or `qmake6` or `qmake` on `PATH`.

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use cxx_qt_build::{CxxQtBuilder, QmlModule};
use hearth_linguist::Translation;

fn main() -> Result<(), Box<dyn Error>> {
    forget_types_of_last_build()?;
    compile_translations()?;
    list_controllers()?;
    let module = QmlModule::new("Hearth.Cinema")
        .depend("QtQuick")
        .depend("QtQuick.Effects")
        .depend("QtQuick.Shapes")
        .depend("Hearth.Design")
        .qml_files([
            "qml/Hearth/Cinema/Main.qml",
            "qml/Hearth/Cinema/BrowserView.qml",
            "qml/Hearth/Cinema/LinkView.qml",
            "qml/Hearth/Cinema/HomeView.qml",
            "qml/Hearth/Cinema/TitleView.qml",
            "qml/Hearth/Cinema/EpisodesView.qml",
            "qml/Hearth/Cinema/EpisodeRow.qml",
            "qml/Hearth/Cinema/Backdrop.qml",
            "qml/Hearth/Cinema/Menu.qml",
            "qml/Hearth/Cinema/Avatar.qml",
            "qml/Hearth/Cinema/SettingsView.qml",
            "qml/Hearth/Cinema/SettingValues.qml",
            "qml/Hearth/Cinema/SettingRow.qml",
            "qml/Hearth/Cinema/SettingWords.qml",
            "qml/Hearth/Cinema/SearchView.qml",
            "qml/Hearth/Cinema/GuideView.qml",
            "qml/Hearth/Cinema/GuideLine.qml",
            "qml/Hearth/Cinema/ProgrammeInfo.qml",
            "qml/Hearth/Cinema/Waiting.qml",
            "qml/Hearth/Cinema/ChannelRow.qml",
            "qml/Hearth/Cinema/ChannelCard.qml",
            "qml/Hearth/Cinema/Rows.qml",
            "qml/Hearth/Cinema/RowHeading.qml",
            "qml/Hearth/Cinema/CardRow.qml",
            "qml/Hearth/Cinema/Card.qml",
            "qml/Hearth/Cinema/PosterCard.qml",
            "qml/Hearth/Cinema/PosterGrid.qml",
            "qml/Hearth/Cinema/StartedCard.qml",
            "qml/Hearth/Cinema/ProgressLine.qml",
            "qml/Hearth/Cinema/ActionPill.qml",
            "qml/Hearth/Cinema/Fading.qml",
            "qml/Hearth/Cinema/OfferView.qml",
            "qml/Hearth/Cinema/Passage.qml",
            "qml/Hearth/Cinema/Scene.qml",
            "qml/Hearth/Cinema/TitleInfo.qml",
            "qml/Hearth/Cinema/TitleName.qml",
            "qml/Hearth/Cinema/PlayerView.qml",
            "qml/Hearth/Cinema/Controls.qml",
            "qml/Hearth/Cinema/ActionButton.qml",
            "qml/Hearth/Cinema/TrackList.qml",
            "qml/Hearth/Cinema/TrackRow.qml",
            "qml/Hearth/Cinema/Hints.qml",
            "qml/Hearth/Cinema/SeekBar.qml",
            "qml/Hearth/Cinema/Thumbnail.qml",
            "qml/Hearth/Cinema/ThumbnailStrip.qml",
        ]);
    CxxQtBuilder::new_qml_module(module)
        // Only the directory of the headers: cxx-qt-build watches it for changes, and
        // writes `.qmlls.ini` at the root, so the second build would start over.
        .crate_include_root(Some("cpp".to_owned()))
        .qt_module("Quick")
        .qt_module("OpenGL")
        .files([
            "src/bridge/browser.rs",
            "src/bridge/icons.rs",
            "src/bridge/linker.rs",
            "src/bridge/player.rs",
            "src/bridge/window.rs",
        ])
        .cpp_file("cpp/window.h")
        .cpp_file("cpp/window.cpp")
        .cpp_file("cpp/redraw.h")
        .cpp_file("cpp/video_surface.h")
        .cpp_file("cpp/video_surface.cpp")
        .build();
    println!("cargo:rerun-if-changed=qml");
    Ok(())
}

/// Compiles the translations, and lists the languages of the interface for
/// `src/language.rs`, each with its translation and the names it has for all
/// the languages, from <https://github.com/unicode-org/cldr-json>.
fn compile_translations() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let list: String = hearth_linguist::compile(Path::new(""), &out)?
        .iter()
        .map(|Translation { locale, file }| {
            let names = root.join(format!("assets/cldr/{locale}.json"));
            format!(
                "Interface {{ language: {locale:?}, translation: include_bytes!({file:?}), \
                 names: include_bytes!({names:?}) }},\n"
            )
        })
        .collect();
    std::fs::write(
        out.join("interfaces.rs"),
        format!("static INTERFACES: &[Interface] = &[\n{list}];\n"),
    )?;
    Ok(())
}

/// Lists for `src/labels.rs` the labels printed on the controllers that
/// `controller_list.h` of <https://github.com/libsdl-org/SDL> knows, as of
/// 3.2.28, by vendor and product.
fn list_controllers() -> Result<(), Box<dyn Error>> {
    const LIST: &str = "assets/sdl/controller_list.h";
    println!("cargo:rerun-if-changed={LIST}");
    let mut known = BTreeMap::new();
    for line in std::fs::read_to_string(LIST)?.lines() {
        if let Some(entry) = line.trim().strip_prefix("{ MAKE_CONTROLLER_ID") {
            let (id, kind) = controller(entry).ok_or_else(|| format!("cannot read {line}"))?;
            if let Some(labels) = labels(kind) {
                // The first one of a controller listed twice is the most precise.
                known.entry(id).or_insert(labels);
            }
        }
    }
    let list: String = known
        .iter()
        .map(|((vendor, product), labels)| {
            format!("(({vendor:#06x}, {product:#06x}), Labels::{labels}),\n")
        })
        .collect();
    std::fs::write(
        PathBuf::from(env::var("OUT_DIR")?).join("controllers.rs"),
        format!("static CONTROLLERS: &[((u16, u16), Labels)] = &[\n{list}];\n"),
    )?;
    Ok(())
}

/// Reads the vendor, the product and the type of
/// `( 0x045e, 0x028e ), k_eControllerType_XBox360Controller, …`.
fn controller(entry: &str) -> Option<((u16, u16), &str)> {
    let (id, entry) = entry.trim().strip_prefix('(')?.split_once(')')?;
    let (vendor, product) = id.split_once(',')?;
    let number = |text: &str| {
        let digits = text
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        u16::from_str_radix(digits, 16).ok()
    };
    let kind = entry.trim_start_matches([',', ' ']);
    let kind = kind.strip_prefix("k_eControllerType_")?.split(',').next()?;
    Some(((number(vendor)?, number(product)?), kind))
}

/// `None` for a type that tells none.
fn labels(kind: &str) -> Option<&'static str> {
    if kind.contains("Switch") {
        Some("Nintendo")
    } else if ["PS3", "PS4", "PS5"].iter().any(|it| kind.contains(it)) {
        Some("PlayStation")
    } else if kind.starts_with("XBox") || kind.starts_with("Steam") {
        Some("Xbox")
    } else {
        None
    }
}

/// Removes the description of the module's types that the last build left.
///
/// cxx-qt-build 0.10 runs `qmlcachegen` before it writes this file, so a later
/// build would compile the QML with the types of the build before.
fn forget_types_of_last_build() -> Result<(), Box<dyn Error>> {
    let modules = PathBuf::from(env::var("OUT_DIR")?).join("qt-build-utils/qml_modules");
    match std::fs::remove_file(modules.join("Hearth/Cinema/plugin.qmltypes")) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
