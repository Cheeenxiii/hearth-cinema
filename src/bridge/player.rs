//! The `Player` QObject, implemented in `crate::player`.

use std::pin::Pin;

use cxx::UniquePtr;

use crate::player::PlayerRust;

#[cxx_qt::bridge(namespace = "hearth::cinema")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_f64 = cxx_qt_lib::QList<f64>;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this
    // signature; it only constructs the object.
    unsafe extern "C++" {
        include!("hearth-cinema/factories.h");
        #[rust_name = "new_player"]
        fn newPlayer(setup: PlayerSetup) -> UniquePtr<Player>;
    }

    /// The state a new `Player` takes over.
    struct PlayerSetup {
        state: Box<PlayerRust>,
    }

    // The view's enums, reached in QML as `Cinema.<value>`; value names are
    // unique across them.
    #[qml_element]
    qnamespace!("hearth::Cinema");

    /// What has the focus over the film.
    #[qenum]
    #[namespace = "hearth::Cinema"]
    enum Control {
        NoControl,
        Bar,
        Restart,
    }

    #[qenum]
    #[namespace = "hearth::Cinema"]
    enum Button {
        Up,
        Down,
        Left,
        Right,
        Confirm,
        Back,
    }

    // Positions are seconds, and -1 for none. A length of 0 is not known.
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, title, READ = title, NOTIFY = changed)]
        /// There is a picture of the film.
        #[qproperty(bool, visible, READ = visible, NOTIFY = changed)]
        #[qproperty(bool, failed, READ = failed, NOTIFY = changed)]
        #[qproperty(f64, length, READ = length, NOTIFY = changed)]
        #[qproperty(f64, position, READ = position, NOTIFY = position_changed)]
        #[qproperty(f64, target, READ = target, NOTIFY = changed)]
        #[qproperty(f64, mark, READ = mark, NOTIFY = changed)]
        #[qproperty(bool, seekable, READ = seekable, NOTIFY = changed)]
        #[qproperty(bool, paused, READ = paused, NOTIFY = changed)]
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = changed)]
        #[qproperty(Control, focus, READ = focus, NOTIFY = changed)]
        #[qproperty(QList_f64, scenes, READ = scenes, NOTIFY = changed)]
        #[qproperty(i32, thumbnail_count, cxx_name = "thumbnailCount", READ = thumbnail_count, NOTIFY = changed)]
        type Player = super::PlayerRust;

        fn title(self: &Player) -> QString;
        fn visible(self: &Player) -> bool;
        fn failed(self: &Player) -> bool;
        fn length(self: &Player) -> f64;
        fn position(self: &Player) -> f64;
        fn target(self: &Player) -> f64;
        fn mark(self: &Player) -> f64;
        fn seekable(self: &Player) -> bool;
        fn paused(self: &Player) -> bool;
        fn ticking(self: &Player) -> bool;
        fn focus(self: &Player) -> Control;
        fn scenes(self: &Player) -> QList_f64;
        #[cxx_name = "thumbnailCount"]
        fn thumbnail_count(self: &Player) -> i32;

        #[qinvokable]
        #[cxx_name = "thumbnailAt"]
        fn thumbnail_at(self: &Player, position: f64) -> i32;
        #[qinvokable]
        #[cxx_name = "hasThumbnail"]
        fn has_thumbnail(self: &Player, index: i32) -> bool;
        /// The scene at a position, from 1; 0 in a film without scenes.
        #[qinvokable]
        #[cxx_name = "sceneAt"]
        fn scene_at(self: &Player, position: f64) -> i32;
        /// A position or a length as a clock shows it.
        #[qinvokable]
        fn clock(self: &Player, seconds: f64) -> QString;
        /// The path data of one of the crate's icons.
        #[qinvokable]
        fn icon(self: &Player, name: &QString) -> QString;

        /// Whether films can be drawn in the window.
        #[qinvokable]
        #[cxx_name = "setDrawable"]
        fn set_drawable(self: Pin<&mut Player>, drawable: bool);
        #[qinvokable]
        fn press(self: Pin<&mut Player>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Player>, button: Button);
        /// Due on every frame while `ticking`.
        #[qinvokable]
        fn tick(self: Pin<&mut Player>);

        #[qsignal]
        fn changed(self: Pin<&mut Player>);
        #[qsignal]
        #[cxx_name = "positionChanged"]
        fn position_changed(self: Pin<&mut Player>);
        #[qsignal]
        #[cxx_name = "thumbnailMade"]
        fn thumbnail_made(self: Pin<&mut Player>, index: i32);
        /// The viewer leaves the film.
        #[qsignal]
        fn left(self: Pin<&mut Player>);
    }

    impl cxx_qt::Threading for Player {}
    impl cxx_qt::Constructor<(PlayerSetup,), NewArguments = (PlayerSetup,)> for Player {}
}

use ffi::PlayerSetup;

impl cxx_qt::Constructor<(PlayerSetup,)> for ffi::Player {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (PlayerSetup,);

    fn route_arguments(
        arguments: (PlayerSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (PlayerSetup,)) -> PlayerRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {
        self.follow_films();
    }
}

/// A player with this state, on the thread of the Qt event loop.
pub fn new(state: PlayerRust) -> UniquePtr<ffi::Player> {
    ffi::new_player(PlayerSetup {
        state: Box::new(state),
    })
}
