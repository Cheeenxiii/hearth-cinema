//! The `CinemaIcons` QML singleton, which serves `crate::icons`.

#[cxx_qt::bridge(namespace = "hearth::cinema")]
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
        type CinemaIcons = super::CinemaIconsRust;

        /// The path data of an icon that `Icons` does not have.
        #[qinvokable]
        fn path(self: &CinemaIcons, name: &QString) -> QString;
    }
}

use cxx_qt_lib::QString;

use crate::icons;

#[derive(Default)]
pub struct CinemaIconsRust;

impl ffi::CinemaIcons {
    pub fn path(&self, name: &QString) -> QString {
        icons::path(&name.to_string()).into()
    }
}
