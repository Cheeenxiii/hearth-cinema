//! The `Linker` QObject, implemented in `crate::linker`.

use std::pin::Pin;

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
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    // SAFETY: the QObject of the keyboard and an enum that it uses, declared
    // with the header that defines them.
    #[namespace = "hearth"]
    unsafe extern "C++" {
        include!("hearth-design/src/text_entry_bridge.cxxqt.h");
        type TextEntryView = hearth_design::text_entry::TextEntryView;
        #[namespace = "Qt"]
        type Key = hearth_design::text_entry::HardwareKey;
    }

    // SAFETY: an enum declared with the header that defines it.
    #[namespace = "hearth::Controller"]
    unsafe extern "C++" {
        include!("hearth-design/src/bridge.cxxqt.h");
        type Direction = hearth_design::bridge::Direction;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this signature; it
    // only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_linker"]
        fn newLinker(setup: LinkerSetup) -> UniquePtr<Linker>;
    }

    /// The state a new `Linker` takes over.
    struct LinkerSetup {
        state: Box<LinkerRust>,
    }

    #[qml_element]
    qnamespace!("hearth::Linking");

    #[qenum]
    #[namespace = "hearth::Linking"]
    enum Step {
        Servers,
        Address,
        Accounts,
        Code,
        Name,
        Password,
    }

    /// What the viewer can do beside typing the code elsewhere.
    #[qenum]
    #[namespace = "hearth::Linking"]
    enum Instead {
        TypePassword,
        TryAgain,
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
        WrongPassword,
        NoServer,
        SameAccount,
        Failed,
    }

    // SAFETY: the declarations below are generated into C++ by cxx-qt and
    // implemented in Rust. The view of the keyboard lasts as long as the
    // linker.
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(Step, step, READ = step, NOTIFY = changed)]
        /// Of the servers or the accounts; an empty one stands for any other.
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
        /// As `Instead`, under the code.
        #[qproperty(QList_i32, instead, READ = instead, NOTIFY = changed)]
        /// The account whose code or password is asked for; empty for one that
        /// the server does not show.
        #[qproperty(QString, whose, READ = whose, NOTIFY = changed)]
        /// The keyboard, open while the viewer types.
        #[qproperty(*mut TextEntryView, entry, READ = entry, CONSTANT)]
        /// `tick()` is due at each frame.
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = changed)]
        /// The viewer can go back to the account they have.
        #[qproperty(bool, returns, READ = returns, NOTIFY = changed)]
        /// Someone else is asked to sign in, to watch with the viewer.
        #[qproperty(bool, invitation, READ = is_invitation, NOTIFY = changed)]
        type Linker = super::LinkerRust;

        fn step(self: &Linker) -> Step;
        fn names(self: &Linker) -> QStringList;
        fn row(self: &Linker) -> i32;
        fn looked(self: &Linker) -> bool;
        fn waiting(self: &Linker) -> bool;
        fn code(self: &Linker) -> QString;
        fn trouble(self: &Linker) -> Trouble;
        fn instead(self: &Linker) -> QList_i32;
        fn whose(self: &Linker) -> QString;
        fn entry(self: &Linker) -> *mut TextEntryView;
        fn ticking(self: &Linker) -> bool;
        fn returns(self: &Linker) -> bool;
        #[cxx_name = "isInvitation"]
        fn is_invitation(self: &Linker) -> bool;

        #[qinvokable]
        fn tick(self: Pin<&mut Linker>);
        /// A key of a hardware keyboard while the viewer types: `text` is what
        /// it types.
        #[qinvokable]
        fn key(self: Pin<&mut Linker>, key: Key, text: &QString, pressed: bool);

        /// A finger touched this row.
        #[qinvokable]
        fn touch(self: Pin<&mut Linker>, row: i32);
        #[qinvokable]
        #[cxx_name = "touchBack"]
        fn touch_back(self: Pin<&mut Linker>);
        /// A finger on the keyboard, in a phase of `TouchPhase`.
        #[qinvokable]
        #[cxx_name = "touchKeyboard"]
        fn touch_keyboard(self: Pin<&mut Linker>, finger: i32, phase: i32, x: f64, y: f64);
        #[qinvokable]
        #[cxx_name = "placeCaret"]
        fn place_caret(self: Pin<&mut Linker>, position: i32);
        /// The keyboard of the system gives the whole text.
        #[qinvokable]
        fn retype(self: Pin<&mut Linker>, text: &QString);
        #[qinvokable]
        #[cxx_name = "acceptTyping"]
        fn accept_typing(self: Pin<&mut Linker>);
        #[qinvokable]
        #[cxx_name = "cancelTyping"]
        fn cancel_typing(self: Pin<&mut Linker>);

        #[qsignal]
        fn changed(self: Pin<&mut Linker>);
        /// The viewer presses what has the focus, which is about to act.
        #[qsignal]
        fn confirmed(self: Pin<&mut Linker>);
        /// The press does nothing: the focus of the keyboard cannot go this
        /// way, or the text takes nothing more.
        #[qsignal]
        fn nudged(self: Pin<&mut Linker>, direction: Direction);
    }

    impl cxx_qt::Threading for Linker {}
    impl cxx_qt::Constructor<(LinkerSetup,), NewArguments = (LinkerSetup,)> for Linker {}
}

use ffi::LinkerSetup;

use crate::linker::LinkerRust;

impl cxx_qt::Constructor<(LinkerSetup,)> for ffi::Linker {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (LinkerSetup,);

    fn route_arguments(
        arguments: (LinkerSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (LinkerSetup,)) -> LinkerRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {}
}

/// A linker with this state, on the thread of the Qt event loop.
pub fn new(state: LinkerRust) -> UniquePtr<ffi::Linker> {
    ffi::new_linker(LinkerSetup {
        state: Box::new(state),
    })
}
