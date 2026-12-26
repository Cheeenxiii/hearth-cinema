//! The updates of the application: the `Updates` QML singleton, its page
//! (`UpdatesDialog`) and the notice on the home (`UpdateNotice`).
//!
//! The application looks for a newer version while its home shows, once it has
//! started and then every day, unless the switch is off. Nothing is downloaded
//! before the user accepts. Android then asks them to confirm, and only takes a
//! file that has the name of the application and the key of the version that is
//! there. On a computer, nothing vouches for a file in that way: the page only
//! tells of the version, and where it is. Hearth updates its applications itself.

// The code that cxx-qt generates.
#![allow(unsafe_code)]

mod page;

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;
use std::{fs, io};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use hearth_controller::buttons::Button;
use hearth_controller::{Change, Heard};
use hearth_kit::releases::{self, Halt, Release, Version};
use hearth_kit::worker::Worker;
use hearth_kit::{files, hearth, news};
use tracing::{info, warn};

use page::{Focus, Order, Page, Rest, Stage};

/// What tells the versions up to the one that runs, by language, English first.
const CHANGELOGS: [(&str, &str); 2] = [
    ("en", include_str!("../../changelog/en.md")),
    ("fr", include_str!("../../changelog/fr.md")),
];

#[cxx_qt::bridge(namespace = "hearth::kit")]
pub mod ffi {
    #[qml_element]
    qnamespace!("hearth::Updating");

    /// What there is to say of the updates.
    #[qenum]
    #[namespace = "hearth::Updating"]
    enum Stage {
        UpToDate,
        Looking,
        /// Nothing answered.
        NotFound,
        Available,
        /// The system does not let the application install its updates yet.
        Barred,
        Downloading,
        NotDownloaded,
        Ready,
        /// The system asks the user, or replaces the application.
        Installing,
        NotInstalled,
    }

    /// What has the focus in the page.
    #[qenum]
    #[namespace = "hearth::Updating"]
    enum Part {
        Switch,
        Leaving,
        Acting,
    }

    // SAFETY: a type from cxx-qt-lib, declared with the header that defines
    // it.
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// Whether the page is open.
        #[qproperty(bool, open, READ, NOTIFY = changed)]
        #[qproperty(Stage, stage, READ, NOTIFY = changed)]
        #[qproperty(Part, focus, READ, NOTIFY = changed)]
        /// Whether the application looks by itself.
        #[qproperty(bool, looks, READ, NOTIFY = changed)]
        /// The user has not been told of the newer version.
        #[qproperty(bool, news, READ, NOTIFY = changed)]
        /// The one that runs.
        #[qproperty(QString, version, READ, NOTIFY = changed)]
        /// The one that is released, or empty.
        #[qproperty(QString, newer, READ, NOTIFY = changed)]
        /// Of its file, in millions of bytes.
        #[qproperty(i32, size, READ, NOTIFY = changed)]
        /// How much of it is downloaded, from 0 to 1.
        #[qproperty(f32, progress, READ, NOTIFY = changed)]
        /// Where a person finds it; empty when the application installs it.
        #[qproperty(QString, page, READ, NOTIFY = changed)]
        /// What is new in the version that runs, or since then in a newer one.
        #[qproperty(QStringList, whats_new, cxx_name = "whatsNew", READ, NOTIFY = changed)]
        /// Goes up as a controller reads on in the news, and down as it goes back.
        #[qproperty(i32, steps, READ, NOTIFY = changed)]
        type Updates = super::UpdatesRust;

        #[qsignal]
        fn changed(self: Pin<&mut Updates>);

        /// The home shows.
        #[qinvokable]
        #[cxx_name = "atHome"]
        fn at_home(self: &Updates);

        /// The user was told of the newer version.
        #[qinvokable]
        fn tell(self: &Updates);

        /// Opens the page.
        #[qinvokable]
        fn show(self: &Updates);

        /// Does what this part of the page does.
        #[qinvokable]
        fn choose(self: &Updates, part: Part);

        /// Whether the rest of the news is above or below what shows of them.
        #[qinvokable]
        fn place(self: &Updates, above: bool, below: bool);

        /// Takes a key of a keyboard: whether the page is open.
        #[qinvokable]
        fn press(self: &Updates, key: i32) -> bool;
    }

    impl cxx_qt::Threading for Updates {}
    impl cxx_qt::Initialize for Updates {}
}

/// Which application this is, and where it keeps things.
pub struct Application {
    /// What its files start with.
    pub name: &'static str,
    /// What a person calls it.
    pub title: &'static str,
    /// The language of its interface.
    pub language: &'static str,
    pub version: &'static str,
    /// What the user chose.
    pub state: PathBuf,
    /// Where the downloads go.
    pub cache: PathBuf,
}

struct Updates {
    page: Page,
    application: Application,
    worker: Worker,
    /// The download under way is wanted no more.
    stopped: Arc<AtomicBool>,
}

/// `None` where the application does not update itself.
static UPDATES: Mutex<Option<Updates>> = Mutex::new(None);
/// The singleton of the view, once it has asked for it.
static VIEW: Mutex<Option<CxxQtThread<ffi::Updates>>> = Mutex::new(None);

pub struct UpdatesRust {
    open: bool,
    stage: ffi::Stage,
    focus: ffi::Part,
    looks: bool,
    news: bool,
    version: QString,
    newer: QString,
    size: i32,
    progress: f32,
    page: QString,
    whats_new: QStringList,
    steps: i32,
}

impl Default for UpdatesRust {
    fn default() -> Self {
        let updates = updates();
        let Some(Updates {
            page, application, ..
        }) = &*updates
        else {
            return Self::of(&Page::default(), "");
        };
        Self::of(page, application.version)
    }
}

impl UpdatesRust {
    fn of(page: &Page, version: &str) -> Self {
        let newer = page.newer();
        let megabytes = newer.map_or(0, |release| release.size.div_ceil(1_000_000));
        Self {
            open: page.is_open(),
            stage: match page.stage() {
                Stage::UpToDate => ffi::Stage::UpToDate,
                Stage::Looking => ffi::Stage::Looking,
                Stage::NotFound => ffi::Stage::NotFound,
                Stage::Available => ffi::Stage::Available,
                Stage::Barred => ffi::Stage::Barred,
                Stage::Downloading(_) => ffi::Stage::Downloading,
                Stage::NotDownloaded => ffi::Stage::NotDownloaded,
                Stage::Ready => ffi::Stage::Ready,
                Stage::Installing => ffi::Stage::Installing,
                Stage::NotInstalled => ffi::Stage::NotInstalled,
            },
            focus: match page.focus() {
                Focus::Switch => ffi::Part::Switch,
                Focus::Leaving => ffi::Part::Leaving,
                Focus::Acting => ffi::Part::Acting,
            },
            looks: page.choice.looks,
            news: page.has_news(),
            version: version.into(),
            newer: newer
                .map(|release| release.version.to_string())
                .unwrap_or_default()
                .into(),
            size: i32::try_from(megabytes).unwrap_or(i32::MAX),
            progress: match page.stage() {
                Stage::Downloading(share) => share,
                _ => 0.0,
            },
            page: if system::INSTALLS { "" } else { releases::PAGE }.into(),
            whats_new: page.news().iter().map(QString::from).collect(),
            steps: page.steps(),
        }
    }
}

impl cxx_qt::Initialize for ffi::Updates {
    fn initialize(self: Pin<&mut Self>) {
        *VIEW.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.qt_thread());
    }
}

impl ffi::Updates {
    fn at_home(&self) {
        act(|page| page.look_if_due(SystemTime::now()));
    }

    fn tell(&self) {
        act(Page::tell);
    }

    fn show(&self) {
        show();
    }

    fn choose(&self, part: ffi::Part) {
        let part = match part {
            ffi::Part::Switch => Focus::Switch,
            ffi::Part::Acting => Focus::Acting,
            _ => Focus::Leaving,
        };
        act(|page| page.choose(part));
    }

    fn place(&self, above: bool, below: bool) {
        if let Some(it) = &mut *updates() {
            it.page.place(Rest { above, below });
        }
    }

    fn press(&self, key: i32) -> bool {
        // Those of Qt.
        let button = match key {
            0x0100_0013 => Some(Button::Up),
            0x0100_0015 => Some(Button::Down),
            0x0100_0012 => Some(Button::Left),
            0x0100_0014 => Some(Button::Right),
            0x0100_0004 => Some(Button::Confirm),
            0x0100_0000 => Some(Button::Back),
            _ => None,
        };
        is_open() && {
            if let Some(button) = button {
                press(button);
            }
            true
        }
    }
}

/// Has the application look for its updates, unless Hearth runs it. Called once,
/// before the view is loaded.
pub fn start(application: Application) -> io::Result<()> {
    if hearth::is_there() {
        return Ok(());
    }
    // What the last run did not install.
    if let Err(error) = fs::remove_dir_all(&application.cache)
        && error.kind() != io::ErrorKind::NotFound
    {
        warn!(%error, "an old update stays on the disk");
    }
    let choice = files::read(&application.state).unwrap_or_else(|error| {
        warn!(%error, "what was chosen for the updates is lost");
        None
    });
    let version = application.version.parse().ok();
    let known = CHANGELOGS
        .iter()
        .find(|(language, _)| *language == application.language);
    let (_, changelog) = known.unwrap_or(&CHANGELOGS[0]);
    let news = news::read(changelog, application.title, |it| Some(it) == version);
    *updates() = Some(Updates {
        page: Page::new(choice.unwrap_or_default(), version, news),
        application,
        worker: Worker::new("updates")?,
        stopped: Arc::default(),
    });
    Ok(())
}

/// Whether the settings lead to the page.
pub fn are_offered() -> bool {
    updates().is_some()
}

/// Opens the page.
pub fn show() {
    act(|page| page.open(SystemTime::now()));
}

pub fn is_open() -> bool {
    updates().as_ref().is_some_and(|it| it.page.is_open())
}

/// Takes what is heard while the page is open; the rest goes to `hear`. A button
/// that was down as the page opened comes up for the application.
pub fn before(
    hear: Box<dyn Fn(Heard) -> bool + Send + Sync>,
) -> Box<dyn Fn(Heard) -> bool + Send + Sync> {
    Box::new(move |heard| match heard {
        Heard::Button(_, Change::Pressed(button)) if is_open() => {
            crate::touch::set_touched(false);
            press(button);
            true
        }
        heard => hear(heard),
    })
}

/// The same, for the gesture of the system that goes back.
pub fn before_going_back(
    go_back: Box<dyn Fn() -> bool + Send + Sync>,
) -> Box<dyn Fn() -> bool + Send + Sync> {
    Box::new(move || {
        if is_open() {
            press(Button::Back);
            true
        } else {
            go_back()
        }
    })
}

/// The application is shown again: the user may have let it install.
pub fn resumed() {
    let is_barred = updates().as_ref().is_some_and(|it| it.page.is_barred());
    if is_barred && system::may_install() {
        act(Page::allowed);
    }
}

/// Whether the user still waits for the system to ask them to confirm.
pub fn awaits_question() -> bool {
    updates()
        .as_ref()
        .is_some_and(|it| it.page.awaits_question())
}

/// The system has not installed the update, as the user chose or not.
pub fn not_installed(is_chosen: bool) {
    act(|page| page.not_installed(is_chosen));
}

fn press(button: Button) {
    act(|page| page.press(button));
}

fn updates() -> MutexGuard<'static, Option<Updates>> {
    UPDATES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Changes the page, does what follows, and shows it.
fn act(change: impl FnOnce(&mut Page) -> Option<Order>) {
    let mut updates = updates();
    let Some(it) = &mut *updates else {
        return;
    };
    if let Some(order) = change(&mut it.page) {
        it.obey(order);
    }
    drop(updates);
    let view = VIEW.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(view) = &*view {
        // Nothing shows it once the view is closed.
        let _ = view.queue(|mut view| {
            *view.as_mut().rust_mut() = UpdatesRust::default();
            view.changed();
        });
    }
}

/// A release, and what is new in it since our version.
fn with_news(
    release: Release,
    title: &str,
    language: &str,
    ours: Option<Version>,
) -> (Release, Vec<String>) {
    if Some(release.version) <= ours {
        return (release, Vec::new());
    }
    let changelog = release.changelog(language).unwrap_or_else(|error| {
        info!(%error, "what is new is not known");
        String::new()
    });
    let news = news::read(&changelog, title, |it| {
        Some(it) > ours && it <= release.version
    });
    (release, news)
}

impl Updates {
    fn obey(&mut self, order: Order) {
        match order {
            Order::Keep => {
                if let Err(error) = files::keep(&self.application.state, &self.page.choice) {
                    warn!(%error, "what was chosen for the updates is not kept");
                }
            }
            Order::Look => {
                let Application {
                    name,
                    title,
                    language,
                    version,
                    ..
                } = self.application;
                let ours = version.parse().ok();
                self.worker.run(move || {
                    let found = releases::newest(name)
                        .inspect_err(|error| info!(%error, "no release was found"))
                        .map(|newest| newest.map(|it| with_news(it, title, language, ours)));
                    act(|page| page.learn(found.ok(), SystemTime::now()));
                });
            }
            Order::Allow => system::allow(),
            // Android may end the application as it lets it install.
            Order::Download(_) if !system::may_install() => self.page.bar(),
            Order::Download(release) => self.download(release),
            Order::Stop => self.stopped.store(true, Ordering::Relaxed),
            Order::Install => {
                let file = self.file();
                self.worker.run(move || system::install(&file));
            }
        }
    }

    fn file(&self) -> PathBuf {
        self.application.cache.join("update")
    }

    fn download(&mut self, release: Release) {
        self.stopped.store(true, Ordering::Relaxed);
        self.stopped = Arc::default();
        let stopped = Arc::clone(&self.stopped);
        let file = self.file();
        let cache = self.application.cache.clone();
        self.worker.run(move || {
            let mut shown = 0.0;
            let is_wanted = || !stopped.load(Ordering::Relaxed);
            let go_on = |share: f32| {
                if share - shown >= 0.01 {
                    shown = share;
                    act(|page| is_wanted().then(|| page.progress(share))?);
                }
                is_wanted()
            };
            let copied = fs::create_dir_all(&cache)
                .map_err(Halt::from)
                .and_then(|()| releases::download(&release, &file, go_on));
            if let Err(error) = &copied {
                info!(%error, "the update is not downloaded");
            }
            // Another download may be under way instead of this one.
            act(|page| is_wanted().then(|| page.downloaded(copied.is_ok()))?);
        });
    }
}

/// What the system does of it.
#[cfg(not(target_os = "android"))]
mod system {
    use std::path::Path;

    pub const INSTALLS: bool = false;

    pub fn may_install() -> bool {
        false
    }

    pub fn allow() {}

    pub fn install(_: &Path) {}
}

#[cfg(target_os = "android")]
mod system {
    use std::ffi::c_void;
    use std::path::Path;

    use crate::android::ffi;

    pub const INSTALLS: bool = true;

    pub fn may_install() -> bool {
        ffi::may_install()
    }

    pub fn allow() {
        ffi::allow_installing();
    }

    pub fn install(file: &Path) {
        ffi::install(&file.to_string_lossy());
    }

    /// `Updates.resumed`: the user may have let the application install.
    // SAFETY: the name that the Java virtual machine gives to that method alone.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_hearth_1console_kit_Updates_resumed(
        _: *mut c_void,
        _: *mut c_void,
    ) {
        super::resumed();
    }

    /// `Updates.awaitsQuestion`: whether the user still waits for the system to ask.
    // SAFETY: as above.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_hearth_1console_kit_Updates_awaitsQuestion(
        _: *mut c_void,
        _: *mut c_void,
    ) -> u8 {
        u8::from(super::awaits_question())
    }

    /// `Updates.stopped`: the update is not installed, as the user chose or not.
    // SAFETY: as above.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_hearth_1console_kit_Updates_stopped(
        _: *mut c_void,
        _: *mut c_void,
        is_chosen: u8,
    ) {
        super::not_installed(is_chosen != 0);
    }
}
