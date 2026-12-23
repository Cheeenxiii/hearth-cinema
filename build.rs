//! Builds the Qt side: the cxx and cxx-qt bridges, the C++ window with the
//! surface that libmpv draws on, and the `Hearth.Cinema` QML module.
//!
//! Qt is found through qmake: `QMAKE`, or `qmake6` or `qmake` on `PATH`.

use std::env;
use std::error::Error;
use std::io::ErrorKind;
use std::path::PathBuf;

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() -> Result<(), Box<dyn Error>> {
    forget_types_of_last_build()?;
    let module = QmlModule::new("Hearth.Cinema")
        .depend("QtQuick")
        .depend("QtQuick.Shapes")
        .depend("Hearth.Design")
        .qml_files([
            "qml/Hearth/Cinema/PlayerView.qml",
            "qml/Hearth/Cinema/Controls.qml",
            "qml/Hearth/Cinema/ActionButton.qml",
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
        .files(["src/bridge/player.rs", "src/bridge/window.rs"])
        .cpp_file("cpp/player_window.h")
        .cpp_file("cpp/player_window.cpp")
        .cpp_file("cpp/redraw.h")
        .cpp_file("cpp/video_surface.h")
        .cpp_file("cpp/video_surface.cpp")
        .build();
    println!("cargo:rerun-if-changed=qml");
    println!("cargo:rerun-if-env-changed=QMAKE");
    Ok(())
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
