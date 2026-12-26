//! Builds the Qt side: the cxx and cxx-qt bridges, the C++ window and the
//! `Hearth.Music` QML module.
//!
//! Qt is found through qmake: `QMAKE`, or `qmake6` or `qmake` on `PATH`; libmpv
//! through pkg-config.

use std::error::Error;
use std::{env, fs};

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() -> Result<(), Box<dyn Error>> {
    hearth_qt_build::forget_types_of_last_build("Hearth.Music")?;
    hearth_qt_build::compile_translations()?;
    println!("cargo:rerun-if-changed=qml");
    let mut module = QmlModule::new("Hearth.Music")
        .depend("QtQuick")
        .depend("QtQuick.Effects")
        .depend("Hearth.Design")
        .depend("Hearth.Kit");
    for entry in fs::read_dir("qml/Hearth/Music")? {
        let path = entry?.path();
        let is_singleton = fs::read_to_string(&path)?.starts_with("pragma Singleton");
        module = module.qml_file(QmlFile::from(path).singleton(is_singleton));
    }
    // It also tells the linker where libmpv is, which `libmpv2-sys` does not.
    pkg_config::probe_library("mpv")?;
    let builder = CxxQtBuilder::new_qml_module(module);
    let builder = if env::var("CARGO_CFG_TARGET_OS")? == "android" {
        builder
            .files(["src/bridge/device.rs", "src/bridge/session.rs"])
            .cpp_file("cpp/device_android.cpp")
            .cpp_file("cpp/session_android.cpp")
    } else {
        builder
    };
    builder
        // Only the directory of the headers: cxx-qt-build watches it for changes, and
        // writes `.qmlls.ini` at the root, so the second build would start over.
        .crate_include_root(Some("cpp".to_owned()))
        .qt_module("Quick")
        .files(["src/bridge/music.rs", "src/bridge/window.rs"])
        .cpp_file("cpp/window.h")
        .cpp_file("cpp/window.cpp")
        .build();
    Ok(())
}
