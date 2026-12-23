//! The `Browser` QObject, implemented in `crate::browser`.

use std::pin::Pin;

use cxx::UniquePtr;

use crate::browser::BrowserRust;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    // SAFETY: the enum of the other bridge, and a factory defined in
    // cpp/window.cpp with this signature, which only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/src/bridge/player.cxxqt.h");
        #[namespace = "hearth::Cinema"]
        type Button = crate::bridge::player::ffi::Button;
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_browser"]
        fn newBrowser(setup: BrowserSetup) -> UniquePtr<Browser>;
    }

    /// The state a new `Browser` takes over.
    struct BrowserSetup {
        state: Box<BrowserRust>,
    }

    #[qml_element]
    qnamespace!("hearth::Browse");

    /// The entries of the menu, from left to right.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Page {
        Home,
        Films,
        Series,
    }

    /// What the titles of a row have in common.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum About {
        Started,
        New,
        Like,
        Genre,
        ShortFilms,
        NeverWatched,
        WatchedLongAgo,
        AllFilms,
        AllSeries,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(Page, page, READ = page, NOTIFY = changed)]
        /// The entry of the menu that has the focus, -1 when a title has it.
        #[qproperty(i32, menu, READ = menu, NOTIFY = changed)]
        /// The row that has the focus, or gets it back from the menu.
        #[qproperty(i32, row, READ = row, NOTIFY = changed)]
        /// The title that has it in this row.
        #[qproperty(i32, column, READ = column, NOTIFY = changed)]
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = changed)]
        /// A film is over the titles.
        #[qproperty(bool, playing, READ = playing, NOTIFY = changed)]
        /// The library was never read, and cannot be.
        #[qproperty(bool, failed, READ = failed, NOTIFY = changed)]
        /// What is shown is what was read the last time.
        #[qproperty(bool, offline, READ = offline, NOTIFY = changed)]
        /// Changes with all that the functions below tell; 0 as long as there
        /// is no library.
        #[qproperty(i32, edition, READ = edition, NOTIFY = edition_changed)]
        type Browser = super::BrowserRust;

        fn page(self: &Browser) -> Page;
        fn menu(self: &Browser) -> i32;
        fn row(self: &Browser) -> i32;
        fn column(self: &Browser) -> i32;
        fn ticking(self: &Browser) -> bool;
        fn playing(self: &Browser) -> bool;
        fn failed(self: &Browser) -> bool;
        fn offline(self: &Browser) -> bool;
        fn edition(self: &Browser) -> i32;

        #[qinvokable]
        #[cxx_name = "rowCount"]
        fn row_count(self: &Browser) -> i32;
        /// `about`, how many titles it has as `count`, and the `subject` of a
        /// `Like` row, the title it starts from, or of a `Genre` one.
        #[qinvokable]
        #[cxx_name = "rowAt"]
        fn row_at(self: &Browser, row: i32) -> QMap_QString_QVariant;
        /// Where the focus comes back to in a row.
        #[qinvokable]
        #[cxx_name = "columnOf"]
        fn column_of(self: &Browser, row: i32) -> i32;
        /// `name`, `genre`, `year`, `minutes` and `synopsis`, and the
        /// addresses of the pictures `poster`, `backdrop` and `logo`, which a
        /// width in pixels must follow. What is not known is left out.
        #[qinvokable]
        #[cxx_name = "titleAt"]
        fn title_at(self: &Browser, row: i32, column: i32) -> QMap_QString_QVariant;
        /// Of a title of the `Started` row, its picture `still`, the `season`
        /// and `episode` numbers, the part watched as `progress`, from 0 to 1,
        /// and `minutesLeft`.
        #[qinvokable]
        #[cxx_name = "startedAt"]
        fn started_at(self: &Browser, column: i32) -> QMap_QString_QVariant;

        #[qinvokable]
        fn press(self: Pin<&mut Browser>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Browser>, button: Button);
        /// Due on every frame while `ticking`.
        #[qinvokable]
        fn tick(self: Pin<&mut Browser>);
        /// Reads the library again from the server, due now and then.
        #[qinvokable]
        fn refresh(self: Pin<&mut Browser>);
        /// The viewer has left the film.
        #[qinvokable]
        #[cxx_name = "comeBack"]
        fn come_back(self: Pin<&mut Browser>);

        #[qsignal]
        fn changed(self: Pin<&mut Browser>);
        #[qsignal]
        #[cxx_name = "editionChanged"]
        fn edition_changed(self: Pin<&mut Browser>);
        /// The viewer leaves the application.
        #[qsignal]
        fn left(self: Pin<&mut Browser>);
    }

    impl cxx_qt::Threading for Browser {}
    impl cxx_qt::Constructor<(BrowserSetup,), NewArguments = (BrowserSetup,)> for Browser {}
}

use ffi::BrowserSetup;

impl cxx_qt::Constructor<(BrowserSetup,)> for ffi::Browser {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (BrowserSetup,);

    fn route_arguments(
        arguments: (BrowserSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (BrowserSetup,)) -> BrowserRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {}
}

/// A browser with this state, on the thread of the Qt event loop.
pub fn new(state: BrowserRust) -> UniquePtr<ffi::Browser> {
    ffi::new_browser(BrowserSetup {
        state: Box::new(state),
    })
}
