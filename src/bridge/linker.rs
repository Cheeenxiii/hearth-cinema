//! The `Linker` QObject, implemented in `crate::linker`.

use cxx::UniquePtr;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this signature; it
    // only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_linker"]
        fn newLinker() -> UniquePtr<Linker>;
    }

    #[qml_element]
    qnamespace!("hearth::Linking");

    #[qenum]
    #[namespace = "hearth::Linking"]
    enum Step {
        Servers,
        Accounts,
        Code,
    }

    /// Why the last thing asked of the server did not work.
    #[qenum]
    #[namespace = "hearth::Linking"]
    enum Trouble {
        NoTrouble,
        Unreachable,
        Untrusted,
        Starting,
        Forbidden,
        NoCodes,
        Failed,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(Step, step, READ = step, NOTIFY = changed)]
        /// Of the servers or the accounts; an empty one stands for any other
        /// account.
        #[qproperty(QStringList, names, READ = names, NOTIFY = changed)]
        /// The one that has the focus.
        #[qproperty(i32, row, READ = row, NOTIFY = changed)]
        /// The servers of the network had the time to answer.
        #[qproperty(bool, looked, READ = looked, NOTIFY = changed)]
        /// The server is to answer the last choice.
        #[qproperty(bool, waiting, READ = waiting, NOTIFY = changed)]
        /// Empty until the server gives one.
        #[qproperty(QString, code, READ = code, NOTIFY = changed)]
        #[qproperty(Trouble, trouble, READ = trouble, NOTIFY = changed)]
        /// The viewer can go back to the account they have.
        #[qproperty(bool, returns, READ = returns, NOTIFY = changed)]
        type Linker = super::LinkerRust;

        fn step(self: &Linker) -> Step;
        fn names(self: &Linker) -> QStringList;
        fn row(self: &Linker) -> i32;
        fn looked(self: &Linker) -> bool;
        fn waiting(self: &Linker) -> bool;
        fn code(self: &Linker) -> QString;
        fn trouble(self: &Linker) -> Trouble;
        fn returns(self: &Linker) -> bool;

        #[qsignal]
        fn changed(self: Pin<&mut Linker>);
        /// The viewer presses what has the focus, which is about to act.
        #[qsignal]
        fn confirmed(self: Pin<&mut Linker>);
    }

    impl cxx_qt::Threading for Linker {}
}

use crate::linker::LinkerRust;

/// A linker, on the thread of the Qt event loop.
pub fn new() -> UniquePtr<ffi::Linker> {
    ffi::new_linker()
}
