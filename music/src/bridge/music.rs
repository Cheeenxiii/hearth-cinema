//! The `Music` QObject, whose state is a [`Stage`].

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use cxx::UniquePtr;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use hearth_controller::buttons::{Button, Device};
use hearth_controller::labels::Labels;
use hearth_controller::{Change, Heard};
use hearth_design::bridge::ffi::{ButtonLabels, Direction as DesignDirection};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{HardwareKey, Input, TextEntryView};
use hearth_kit_ui::described::{Describe, Described, number};
use hearth_kit_ui::touch;

use crate::covers::Covers;
use crate::held::Act;
use crate::linking::Linking;
use crate::lyrics::Lyrics;
use crate::player::Report;
use crate::playing::{Control, Face, Focus};
use crate::queue::Repeat;
use crate::sources::Place;
use crate::stage::{News, Notice, Question, Stage};
use crate::track::Track;

/// How many times in a second the view shows where the song is.
const MOVES: f64 = 10.0;

#[cxx_qt::bridge(namespace = "hearth::music")]
pub mod ffi {
    // SAFETY: types from cxx-qt-lib, declared with the headers that define
    // them.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    // SAFETY: a QObject of `Hearth.Design`, declared with its header.
    #[namespace = "hearth"]
    unsafe extern "C++" {
        include!("hearth-design/src/text_entry_bridge.cxxqt.h");
        type TextEntryView = hearth_design::text_entry::TextEntryView;
    }

    // SAFETY: the factory is defined in cpp/window.cpp with this signature; it
    // only constructs the object.
    unsafe extern "C++" {
        include!("hearth-music/window.h");
        #[rust_name = "new_music"]
        fn newMusic(setup: MusicSetup) -> UniquePtr<Music>;
    }

    /// The state a new `Music` takes over.
    struct MusicSetup {
        state: Box<MusicRust>,
    }

    // The enums of the view, reached in QML as `Playing.<value>`; the names of
    // the values are unique across them.
    #[qml_element]
    qnamespace!("hearth::Playing");

    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Face {
        Cover,
        Words,
        Queue,
    }

    /// What has the focus beside the cover.
    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Focus {
        Bar,
        Shuffle,
        ToPrevious,
        Play,
        ToNext,
        Repeat,
        ToWords,
        ToQueue,
    }

    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Repeating {
        RepeatOff,
        RepeatAll,
        RepeatOne,
    }

    /// Those that a key can stand for.
    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Button {
        Up,
        Down,
        Left,
        Right,
        Confirm,
        Back,
        Action,
        Menu,
    }

    /// What the listener is asked.
    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Question {
        Nothing,
        Quitting,
        SigningOut,
        RemovingDownloads,
        ReadingDevice,
        OpeningDrives,
    }

    /// What they have just done.
    #[qenum]
    #[namespace = "hearth::Playing"]
    enum Notice {
        Queued,
        Listed,
        Unlisted,
        DownloadStarted,
        DownloadCancelled,
    }

    #[qml_element]
    qnamespace!("hearth::Browse");

    /// The pages of the menu, from left to right.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Section {
        Home,
        Albums,
        Artists,
        Playlists,
        Search,
    }

    /// What the albums of a row of the home have in common.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum About {
        Played,
        Downloaded,
        Added,
    }

    /// What stands over the page of the menu.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Leaf {
        Nothing,
        Settings,
        Artist,
        Album,
        Playlist,
    }

    /// What has the focus on the page of an album or of a playlist.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Spot {
        Listen,
        Shuffle,
        Download,
        More,
        Song,
    }

    /// How far a download is.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Progress {
        Absent,
        Waiting,
        Copying,
        Done,
        NoRoom,
        Refused,
        Gone,
    }

    /// What the settings have, from the top to the bottom.
    #[qenum]
    #[namespace = "hearth::Browse"]
    enum Setting {
        Server,
        Device,
        Drives,
        Updates,
    }

    #[qml_element]
    qnamespace!("hearth::Found");

    /// What a row of what is found has.
    #[qenum]
    #[namespace = "hearth::Found"]
    enum Kind {
        Played,
        Downloaded,
        Added,
        Artists,
        Albums,
        Songs,
    }

    #[qml_element]
    qnamespace!("hearth::Touching");

    /// What a finger touches: see `src/bridge/touch.rs`.
    #[qenum]
    #[namespace = "hearth::Touching"]
    enum Touched {
        Settings,
        Page,
        Card,
        Cell,
        Listen,
        Mix,
        Download,
        More,
        Song,
        Letter,
        Hit,
        Choice,
        Button,
        Setting,
        Control,
        Line,
        Upcoming,
        Removal,
        Answer,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, button_labels, cxx_name = "buttonLabels", READ = button_labels, NOTIFY = hand_changed)]
        #[qproperty(bool, confirms_right, cxx_name = "confirmsRight", READ = confirms_right, NOTIFY = hand_changed)]
        /// The songs are read.
        #[qproperty(bool, ready, READ = ready, NOTIFY = changed)]
        /// What plays is seen, and not what there is to play.
        #[qproperty(bool, on_player, cxx_name = "onPlayer", READ = on_player, NOTIFY = changed)]
        /// Where the listener is among what there is to play: see
        /// `src/bridge/browse.rs`.
        #[qproperty(QMap_QString_QVariant, browse, READ = browse, NOTIFY = changed)]
        /// What they look for: see `src/bridge/search.rs`.
        #[qproperty(QMap_QString_QVariant, search, READ = looked_for, NOTIFY = changed)]
        /// What can be done with what has the focus: see `src/bridge/options.rs`.
        #[qproperty(QMap_QString_QVariant, options, READ = options, NOTIFY = changed)]
        /// Changes when `rowAt()` and those after it no longer answer the same.
        #[qproperty(i32, edition, READ = edition, NOTIFY = edition_changed)]
        #[qproperty(Face, face, READ = face, NOTIFY = changed)]
        #[qproperty(Focus, focus, READ = focus, NOTIFY = changed)]
        /// The one that plays: its `title`, `artist` and `album`, where it is in the
        /// queue (`place`, from 1, and `count`), and its `cover`, an address
        /// without the width. Empty without any.
        #[qproperty(QMap_QString_QVariant, song, READ = song, NOTIFY = changed)]
        #[qproperty(bool, playing, READ = playing, NOTIFY = changed)]
        #[qproperty(bool, shuffled, READ = shuffled, NOTIFY = changed)]
        #[qproperty(Repeating, repeating, READ = repeating, NOTIFY = changed)]
        /// Another song comes when the listener asks for the next.
        #[qproperty(bool, can_skip, cxx_name = "canSkip", READ = can_skip, NOTIFY = changed)]
        /// The title of the song that comes next; empty for none.
        #[qproperty(QString, next, READ = next, NOTIFY = changed)]
        /// In seconds; zero when it is not known.
        #[qproperty(f64, length, READ = length, NOTIFY = changed)]
        /// In seconds.
        #[qproperty(f64, position, READ = position, NOTIFY = moved)]
        #[qproperty(QStringList, words, READ = words, NOTIFY = words_changed)]
        /// They are still looked for.
        #[qproperty(bool, awaiting_words, cxx_name = "awaitingWords", READ = awaiting_words, NOTIFY = words_changed)]
        /// The cover has the button that goes to them.
        #[qproperty(bool, leads_to_words, cxx_name = "leadsToWords", READ = leads_to_words, NOTIFY = changed)]
        /// It is known when each line is sung.
        #[qproperty(bool, timed, READ = timed, NOTIFY = words_changed)]
        /// The line of the words to show, or -1 before the first.
        #[qproperty(i32, line, READ = line, NOTIFY = moved)]
        /// The one that is sung, or -1.
        #[qproperty(i32, sung, READ = sung, NOTIFY = moved)]
        /// The listener looks at a line, and can go to it.
        #[qproperty(bool, on_line, cxx_name = "onLine", READ = on_line, NOTIFY = moved)]
        /// How many songs come after this one.
        #[qproperty(i32, upcoming, READ = upcoming, NOTIFY = changed)]
        /// The one of them that has the focus.
        #[qproperty(i32, queue_focus, cxx_name = "queueFocus", READ = queue_focus, NOTIFY = changed)]
        /// The focus is on the button that takes it out.
        #[qproperty(bool, on_removal, cxx_name = "onRemoval", READ = on_removal, NOTIFY = changed)]
        #[qproperty(Question, question, READ = question, NOTIFY = changed)]
        /// The button of that question that has the focus.
        #[qproperty(i32, question_focus, cxx_name = "questionFocus", READ = question_focus, NOTIFY = changed)]
        /// How many downloads they are asked about.
        #[qproperty(i32, removed, READ = removed, NOTIFY = changed)]
        /// Whether what the server has is still to come.
        #[qproperty(bool, awaiting_server, cxx_name = "awaitingServer", READ = awaiting_server, NOTIFY = changed)]
        /// The server that is linked, and what is typed to link one: see
        /// `src/bridge/linking.rs`.
        #[qproperty(QMap_QString_QVariant, server, READ = server, NOTIFY = changed)]
        #[qproperty(QMap_QString_QVariant, asking, READ = asking, NOTIFY = changed)]
        #[qproperty(*mut TextEntryView, text_entry, cxx_name = "textEntry", READ = text_entry, CONSTANT)]
        /// What the listener presses goes to the on-screen keyboard.
        #[qproperty(bool, typing, READ = typing, NOTIFY = changed)]
        /// What is held repeats: the view calls `tick()` at each frame.
        #[qproperty(bool, ticking, READ = ticking, NOTIFY = ticking_changed)]
        type Music = super::MusicRust;

        #[cxx_name = "buttonLabels"]
        fn button_labels(self: &Music) -> i32;
        #[cxx_name = "confirmsRight"]
        fn confirms_right(self: &Music) -> bool;
        fn ready(self: &Music) -> bool;
        #[cxx_name = "onPlayer"]
        fn on_player(self: &Music) -> bool;
        fn browse(self: &Music) -> QMap_QString_QVariant;
        #[cxx_name = "lookedFor"]
        fn looked_for(self: &Music) -> QMap_QString_QVariant;
        fn options(self: &Music) -> QMap_QString_QVariant;
        fn edition(self: &Music) -> i32;
        fn face(self: &Music) -> Face;
        fn focus(self: &Music) -> Focus;
        fn song(self: &Music) -> QMap_QString_QVariant;
        fn playing(self: &Music) -> bool;
        fn shuffled(self: &Music) -> bool;
        fn repeating(self: &Music) -> Repeating;
        #[cxx_name = "canSkip"]
        fn can_skip(self: &Music) -> bool;
        fn next(self: &Music) -> QString;
        fn length(self: &Music) -> f64;
        fn position(self: &Music) -> f64;
        fn words(self: &Music) -> QStringList;
        #[cxx_name = "awaitingWords"]
        fn awaiting_words(self: &Music) -> bool;
        #[cxx_name = "leadsToWords"]
        fn leads_to_words(self: &Music) -> bool;
        fn timed(self: &Music) -> bool;
        fn line(self: &Music) -> i32;
        fn sung(self: &Music) -> i32;
        #[cxx_name = "onLine"]
        fn on_line(self: &Music) -> bool;
        fn upcoming(self: &Music) -> i32;
        #[cxx_name = "queueFocus"]
        fn queue_focus(self: &Music) -> i32;
        #[cxx_name = "onRemoval"]
        fn on_removal(self: &Music) -> bool;
        fn question(self: &Music) -> Question;
        #[cxx_name = "questionFocus"]
        fn question_focus(self: &Music) -> i32;
        fn removed(self: &Music) -> i32;
        #[cxx_name = "awaitingServer"]
        fn awaiting_server(self: &Music) -> bool;
        fn server(self: &Music) -> QMap_QString_QVariant;
        fn asking(self: &Music) -> QMap_QString_QVariant;
        #[cxx_name = "textEntry"]
        fn text_entry(self: &Music) -> *mut TextEntryView;
        fn typing(self: &Music) -> bool;
        fn ticking(self: &Music) -> bool;

        /// A song that comes after this one: its `title`, `artist` and `length`.
        #[qinvokable]
        #[cxx_name = "upcomingAt"]
        fn upcoming_at(self: &Music, index: i32) -> QMap_QString_QVariant;

        /// A row of the home: its `about`, and its `count`.
        #[qinvokable]
        #[cxx_name = "rowAt"]
        fn row_at(self: &Music, row: i32) -> QMap_QString_QVariant;
        /// Where the focus is in a row, or comes back to.
        #[qinvokable]
        #[cxx_name = "columnOf"]
        fn column_of(self: &Music, row: i32) -> i32;
        /// An album of a row.
        #[qinvokable]
        #[cxx_name = "cardAt"]
        fn card_at(self: &Music, row: i32, column: i32) -> QMap_QString_QVariant;
        /// The album with this place in the library.
        #[qinvokable]
        #[cxx_name = "albumAt"]
        fn album_at(self: &Music, place: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "artistAt"]
        fn artist_at(self: &Music, place: i32) -> QMap_QString_QVariant;
        /// An album of an artist.
        #[qinvokable]
        #[cxx_name = "albumOf"]
        fn album_of(self: &Music, artist: i32, index: i32) -> QMap_QString_QVariant;
        /// A song of an album.
        #[qinvokable]
        #[cxx_name = "songOf"]
        fn song_of(self: &Music, album: i32, index: i32) -> QMap_QString_QVariant;
        /// A row of what is found: see `src/bridge/search.rs`.
        #[qinvokable]
        #[cxx_name = "foundAt"]
        fn found_at(self: &Music, row: i32) -> QMap_QString_QVariant;
        /// The place in the library of an artist or of an album that is found.
        #[qinvokable]
        #[cxx_name = "placeFound"]
        fn place_found(self: &Music, row: i32, column: i32) -> i32;
        /// The playlist with this place, and one of its songs.
        #[qinvokable]
        #[cxx_name = "playlistAt"]
        fn playlist_at(self: &Music, place: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        #[cxx_name = "listedAt"]
        fn listed_at(self: &Music, playlist: i32, index: i32) -> QMap_QString_QVariant;
        /// How many cards a line of a grid has.
        #[qinvokable]
        #[cxx_name = "setColumns"]
        fn set_columns(self: Pin<&mut Music>, columns: i32);
        /// The window is higher than it is wide: the directions follow.
        #[qinvokable]
        #[cxx_name = "setUpright"]
        fn set_upright(self: Pin<&mut Music>, is_upright: bool);
        /// The keyboard of the system typed the whole of what is looked for.
        #[qinvokable]
        #[cxx_name = "lookFor"]
        fn look_for(self: Pin<&mut Music>, text: &QString);

        /// The key of a keyboard that stands for a button.
        #[qinvokable]
        fn press(self: Pin<&mut Music>, button: Button);
        #[qinvokable]
        fn release(self: Pin<&mut Music>, button: Button);
        /// A key of a keyboard (a `Qt.Key`, and what it writes) while the listener
        /// types.
        #[qinvokable]
        #[cxx_name = "typeKey"]
        fn type_key(self: Pin<&mut Music>, key: i32, text: &QString, pressed: bool);
        /// A finger chooses this. `at` is a `Browse.Section`, a `Playing.Focus`, a place
        /// or a row, and `column` the place there.
        #[qinvokable]
        fn touch(self: Pin<&mut Music>, touched: Touched, at: i32, column: i32);
        /// It stays there, for the options.
        #[qinvokable]
        fn hold(self: Pin<&mut Music>, touched: Touched, at: i32, column: i32);
        #[qinvokable]
        #[cxx_name = "goBack"]
        fn go_back(self: Pin<&mut Music>);
        #[qinvokable]
        #[cxx_name = "goToPlayer"]
        fn go_to_player(self: Pin<&mut Music>);
        /// Stops the song that plays, or goes on with it, wherever the focus is.
        #[qinvokable]
        fn toggle(self: Pin<&mut Music>);
        /// It asks to quit, among the settings.
        #[qinvokable]
        fn quit(self: Pin<&mut Music>);
        /// It is on this part of the bar, from 0 to 1, or has just left it.
        #[qinvokable]
        fn slide(self: Pin<&mut Music>, part: f64, has_left: bool);
        /// The system took it away.
        #[qinvokable]
        #[cxx_name = "cancelSlide"]
        fn cancel_slide(self: Pin<&mut Music>);
        /// A finger on the on-screen keyboard, as the view of `Hearth.Design` tells it.
        #[qinvokable]
        #[cxx_name = "touchKeyboard"]
        fn touch_keyboard(self: Pin<&mut Music>, finger: i32, phase: i32, x: f64, y: f64);
        /// A finger on the text, at this position.
        #[qinvokable]
        #[cxx_name = "placeCaret"]
        fn place_caret(self: Pin<&mut Music>, position: i32);
        /// The keyboard of the system gives the whole text.
        #[qinvokable]
        fn retype(self: Pin<&mut Music>, text: &QString);
        #[qinvokable]
        #[cxx_name = "acceptTyping"]
        fn accept_typing(self: Pin<&mut Music>);
        #[qinvokable]
        #[cxx_name = "cancelTyping"]
        fn cancel_typing(self: Pin<&mut Music>);
        /// The window lost the focus: no key tells any more that it is up.
        #[qinvokable]
        #[cxx_name = "letKeysGo"]
        fn let_keys_go(self: Pin<&mut Music>);
        #[qinvokable]
        fn tick(self: Pin<&mut Music>);

        #[qsignal]
        fn changed(self: Pin<&mut Music>);
        #[qsignal]
        #[cxx_name = "editionChanged"]
        fn edition_changed(self: Pin<&mut Music>);
        #[qsignal]
        fn moved(self: Pin<&mut Music>);
        #[qsignal]
        #[cxx_name = "wordsChanged"]
        fn words_changed(self: Pin<&mut Music>);
        #[qsignal]
        #[cxx_name = "handChanged"]
        fn hand_changed(self: Pin<&mut Music>);
        #[qsignal]
        #[cxx_name = "tickingChanged"]
        fn ticking_changed(self: Pin<&mut Music>);
        /// The listener pressed the button that accepts.
        #[qsignal]
        fn confirmed(self: Pin<&mut Music>);
        /// What the listener has just done, and does not see.
        #[qsignal]
        fn noticed(self: Pin<&mut Music>, notice: Notice);
        /// There is nothing in this `Controller.Direction`.
        #[qsignal]
        fn nudged(self: Pin<&mut Music>, direction: i32);
        /// Another application takes the screen, and the music goes on.
        #[qsignal]
        fn hidden(self: Pin<&mut Music>);
        /// The listener leaves the application.
        #[qsignal]
        fn left(self: Pin<&mut Music>);
    }

    impl cxx_qt::Threading for Music {}
    impl cxx_qt::Constructor<(MusicSetup,), NewArguments = (MusicSetup,)> for Music {}
}

use ffi::{Music, MusicSetup};

/// What `moved` tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Moment {
    /// The view draws nothing finer.
    moves: i64,
    line: Option<usize>,
    sung: Option<usize>,
    is_on_line: bool,
}

/// A type of this module, which cxx-qt asks for.
pub struct MusicRust {
    pub(super) stage: Stage,
    text_entry: UniquePtr<TextEntryView>,
    ticking: bool,
    /// The last one that the view was told of.
    edition: i32,
    /// What the view last knew of the place in the song.
    shown: Option<Moment>,
    /// What the view last knew of the words: the song, whether they are looked for,
    /// and whether there are any.
    worded: (Option<u64>, bool, bool),
}

/// The address of its cover, without the width.
pub(super) fn cover_of(track: &Track) -> String {
    format!("image://music/{}/", track.number())
}

pub(super) fn index_or_none(index: Option<usize>) -> i32 {
    index.and_then(|it| i32::try_from(it).ok()).unwrap_or(-1)
}

impl Music {
    pub fn button_labels(&self) -> i32 {
        match self.stage.hand().labels {
            Labels::Position => ButtonLabels::Position,
            Labels::Xbox => ButtonLabels::Xbox,
            Labels::PlayStation => ButtonLabels::PlayStation,
            Labels::Nintendo => ButtonLabels::Nintendo,
            Labels::Remote => ButtonLabels::Remote,
        }
        .repr
    }

    pub fn confirms_right(&self) -> bool {
        self.stage.hand().confirms_right
    }

    pub fn ready(&self) -> bool {
        self.stage.is_ready()
    }

    pub fn on_player(&self) -> bool {
        self.stage.is_on_player()
    }

    pub fn edition(&self) -> i32 {
        self.stage.edition()
    }

    pub fn face(&self) -> ffi::Face {
        match self.stage.playing.face() {
            Face::Cover => ffi::Face::Cover,
            Face::Words => ffi::Face::Words,
            Face::Queue => ffi::Face::Queue,
        }
    }

    pub fn focus(&self) -> ffi::Focus {
        match self.stage.playing.focus() {
            Focus::Bar => ffi::Focus::Bar,
            Focus::Control(Control::Shuffle) => ffi::Focus::Shuffle,
            Focus::Control(Control::Previous) => ffi::Focus::ToPrevious,
            Focus::Control(Control::Play) => ffi::Focus::Play,
            Focus::Control(Control::Next) => ffi::Focus::ToNext,
            Focus::Control(Control::Repeat) => ffi::Focus::Repeat,
            Focus::Way(Face::Words) => ffi::Focus::ToWords,
            Focus::Way(Face::Queue | Face::Cover) => ffi::Focus::ToQueue,
        }
    }

    pub fn song(&self) -> Described {
        let mut described = Described::default();
        let playing = &self.stage.playing;
        if let Some(track) = playing.song() {
            let song = track.song();
            described.put_text("title", &song.title);
            described.put_text_if("artist", song.artist.as_deref());
            described.put_text_if("album", song.album.as_deref());
            let queue = playing.queue();
            described.put("place", &number(queue.place() + 1));
            described.put("count", &number(queue.len()));
            described.put_text("cover", &cover_of(track));
        }
        described
    }

    pub fn playing(&self) -> bool {
        self.stage.playing.is_playing()
    }

    pub fn shuffled(&self) -> bool {
        self.stage.playing.queue().is_shuffled()
    }

    pub fn repeating(&self) -> ffi::Repeating {
        match self.stage.playing.queue().repeat {
            Repeat::Off => ffi::Repeating::RepeatOff,
            Repeat::All => ffi::Repeating::RepeatAll,
            Repeat::One => ffi::Repeating::RepeatOne,
        }
    }

    pub fn can_skip(&self) -> bool {
        self.stage.playing.can_skip()
    }

    pub fn next(&self) -> QString {
        let next = self.stage.playing.queue().after();
        next.map_or("", |track| &track.song().title).into()
    }

    pub fn length(&self) -> f64 {
        self.stage.playing.length()
    }

    pub fn position(&self) -> f64 {
        self.stage.playing.position()
    }

    pub fn words(&self) -> QStringList {
        let mut words = QStringList::default();
        if let Some(lyrics) = self.stage.playing.words() {
            for line in lyrics.lines() {
                words.append(QString::from(&line.text));
            }
        }
        words
    }

    pub fn awaiting_words(&self) -> bool {
        self.stage.playing.awaits_words()
    }

    pub fn leads_to_words(&self) -> bool {
        self.stage.playing.ways().contains(&Face::Words)
    }

    pub fn timed(&self) -> bool {
        let words = self.stage.playing.words();
        words.is_some_and(Lyrics::is_timed)
    }

    pub fn line(&self) -> i32 {
        index_or_none(self.stage.playing.line())
    }

    pub fn sung(&self) -> i32 {
        index_or_none(self.stage.playing.sung())
    }

    pub fn on_line(&self) -> bool {
        self.stage.playing.is_on_line()
    }

    pub fn upcoming(&self) -> i32 {
        number(self.stage.playing.queue().upcoming().len())
    }

    pub fn queue_focus(&self) -> i32 {
        number(self.stage.playing.queue_focus().0)
    }

    pub fn on_removal(&self) -> bool {
        self.stage.playing.queue_focus().1
    }

    pub fn question(&self) -> ffi::Question {
        match self.stage.question() {
            None => ffi::Question::Nothing,
            Some((Question::Quit, _)) => ffi::Question::Quitting,
            Some((Question::SignOut, _)) => ffi::Question::SigningOut,
            Some((Question::Removal, _)) => ffi::Question::RemovingDownloads,
            Some((Question::Device, _)) => ffi::Question::ReadingDevice,
            Some((Question::Drives, _)) => ffi::Question::OpeningDrives,
        }
    }

    pub fn question_focus(&self) -> i32 {
        i32::from(self.stage.question().is_some_and(|(_, is_on_it)| is_on_it))
    }

    pub fn removed(&self) -> i32 {
        number(self.stage.removed())
    }

    pub fn awaiting_server(&self) -> bool {
        self.stage.awaits_server()
    }

    pub fn text_entry(&self) -> *mut TextEntryView {
        self.text_entry.as_mut_ptr()
    }

    pub fn typing(&self) -> bool {
        self.stage.linking().is_some()
    }

    pub fn ticking(&self) -> bool {
        self.ticking
    }

    pub fn upcoming_at(&self, index: i32) -> Described {
        let queue = self.stage.playing.queue();
        let index = usize::try_from(index).ok();
        let track = index.and_then(|index| queue.upcoming_at(index));
        track
            .map(Track::song)
            .map_or_else(Described::default, |song| {
                Described::default()
                    .text("title", &song.title)
                    .text_if("artist", song.artist.as_deref())
                    .with("length", &song.length.as_secs_f64())
            })
    }

    /// Starts the threads that work for the listener, as [`Stage::start`].
    pub fn start(
        mut self: Pin<&mut Self>,
        place: Place,
        kept_in: PathBuf,
        downloaded_in: PathBuf,
        language: &str,
    ) -> anyhow::Result<Arc<Covers>> {
        let music = self.qt_thread();
        self.as_mut().rust_mut().stage.start(
            place,
            kept_in,
            downloaded_in,
            language,
            Arc::new(move |news| {
                // The window may have closed.
                let _ = music.queue(move |music| music.learn(news));
            }),
        )
    }

    fn learn(mut self: Pin<&mut Self>, news: News) {
        let only_moves = matches!(news, News::Player(Report::Reached(..)));
        self.as_mut().rust_mut().stage.learn(news);
        if only_moves {
            self.show_place();
        } else {
            self.show();
        }
    }

    pub fn press(self: Pin<&mut Self>, button: ffi::Button) {
        if let Some(button) = button.meaning() {
            self.hear(Heard::Button(Device::Keyboard, Change::Pressed(button)));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ffi::Button) {
        if let Some(button) = button.meaning() {
            self.hear(Heard::Button(Device::Keyboard, Change::Released(button)));
        }
    }

    pub fn hear(mut self: Pin<&mut Self>, heard: Heard) {
        if matches!(heard, Heard::Button(_, Change::Pressed(_))) {
            touch::set_touched(false);
        }
        let was_typing = self.typing();
        let acts = self.as_mut().rust_mut().stage.hear(heard);
        if matches!(heard, Heard::Hand(_)) {
            self.as_mut().hand_changed();
        }
        if !was_typing && acts.contains(&Act::Press(Button::Confirm)) {
            self.as_mut().confirmed();
        }
        self.show_after(!acts.is_empty());
    }

    pub fn type_key(mut self: Pin<&mut Self>, key: i32, text: &QString, pressed: bool) {
        let key = HardwareKey { repr: key };
        for input in Input::of_key(key, &text.to_string(), pressed) {
            self.as_mut().rust_mut().stage.type_in(input);
        }
        self.show_after(true);
    }

    pub fn let_keys_go(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stage.let_keys_go();
        self.show_after(true);
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let has_acted = self.as_mut().rust_mut().stage.tick();
        self.show_after(has_acted);
    }

    pub(super) fn show_after(mut self: Pin<&mut Self>, has_acted: bool) {
        let ticking = self.stage.is_ticking();
        if self.ticking != ticking {
            self.as_mut().rust_mut().ticking = ticking;
            self.as_mut().ticking_changed();
        }
        if has_acted {
            self.show();
        }
    }

    fn show(mut self: Pin<&mut Self>) {
        let playing = &self.stage.playing;
        let has_words = playing.words().is_some();
        let number = playing.song().map(Track::number);
        let worded = (number, playing.awaits_words(), has_words);
        if self.worded != worded {
            self.as_mut().rust_mut().worded = worded;
            self.as_mut().words_changed();
        }
        let edition = self.stage.edition();
        if self.edition != edition {
            self.as_mut().rust_mut().edition = edition;
            self.as_mut().edition_changed();
        }
        let mut state = self.as_mut().rust_mut();
        let MusicRust {
            stage, text_entry, ..
        } = &mut *state;
        if let Some(view) = text_entry.as_mut() {
            view.publish(stage.linking().map(Linking::entry));
        }
        let nudges = stage.take_nudges();
        let notice = stage.take_notice();
        self.as_mut().changed();
        self.as_mut().show_place();
        for direction in nudges {
            self.as_mut().nudged(design_direction(direction));
        }
        if let Some(notice) = notice {
            self.as_mut().noticed(match notice {
                Notice::Queued => ffi::Notice::Queued,
                Notice::Listed => ffi::Notice::Listed,
                Notice::Unlisted => ffi::Notice::Unlisted,
                Notice::DownloadStarted => ffi::Notice::DownloadStarted,
                Notice::DownloadCancelled => ffi::Notice::DownloadCancelled,
            });
        }
        if self.stage.has_left() {
            self.left();
        }
    }

    fn show_place(mut self: Pin<&mut Self>) {
        let playing = &self.stage.playing;
        let shown = Some(Moment {
            moves: (playing.position() * MOVES) as i64,
            line: playing.line(),
            sung: playing.sung(),
            is_on_line: playing.is_on_line(),
        });
        if self.shown != shown {
            self.as_mut().rust_mut().shown = shown;
            self.moved();
        }
    }
}

fn design_direction(direction: Option<Direction>) -> i32 {
    match direction {
        None => DesignDirection::InPlace,
        Some(Direction::Up) => DesignDirection::Up,
        Some(Direction::Down) => DesignDirection::Down,
        Some(Direction::Left) => DesignDirection::Left,
        Some(Direction::Right) => DesignDirection::Right,
    }
    .repr
}

impl ffi::Button {
    fn meaning(self) -> Option<Button> {
        match self {
            Self::Up => Some(Button::Up),
            Self::Down => Some(Button::Down),
            Self::Left => Some(Button::Left),
            Self::Right => Some(Button::Right),
            Self::Confirm => Some(Button::Confirm),
            Self::Back => Some(Button::Back),
            Self::Action => Some(Button::Action),
            Self::Menu => Some(Button::Menu),
            _ => None,
        }
    }
}

impl cxx_qt::Constructor<(MusicSetup,)> for Music {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = (MusicSetup,);

    fn route_arguments(
        arguments: (MusicSetup,),
    ) -> (
        Self::NewArguments,
        Self::BaseArguments,
        Self::InitializeArguments,
    ) {
        (arguments, (), ())
    }

    fn new((setup,): (MusicSetup,)) -> MusicRust {
        *setup.state
    }

    fn initialize(self: Pin<&mut Self>, (): ()) {}
}

/// The music with this state, on the thread of the Qt event loop.
pub fn new(stage: Stage) -> UniquePtr<Music> {
    ffi::new_music(MusicSetup {
        state: Box::new(MusicRust {
            stage,
            text_entry: TextEntryView::create(),
            ticking: false,
            edition: 0,
            shown: None,
            worded: (None, false, false),
        }),
    })
}
