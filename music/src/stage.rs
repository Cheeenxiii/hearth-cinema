//! What the window holds: what the listener has and what plays, the server that they
//! link, the threads that work for them, and who holds which button.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use hearth_controller::buttons::Button;
use hearth_controller::{Hand, Heard};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{Arrangement, Input};
use hearth_kit::mounts::Access;
use hearth_kit::worker::Worker;
use hearth_kit::{files, http};
use hearth_kit_ui::keyboard::{self, Letters};
use hearth_kit_ui::touch;
use jiff::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::{error, info, warn};

use crate::browsing::{self, Browsing, Leaf, Spot};
use crate::covers::Covers;
use crate::device::Device;
use crate::downloads::{Downloads, Progress};
use crate::hearing::{self, Hearing};
use crate::held::{Act, Held};
use crate::linking::{Linking, Number, Trouble, Wish};
use crate::lyrics::Lyrics;
use crate::options::Deed;
use crate::playback::Order;
use crate::player::{Player, Report};
use crate::playing::{self, Errand, Playing, Sign, direction_of};
use crate::queue::Queue;
use crate::records;
use crate::server;
use crate::server::account::{self, Account, Found};
use crate::session::{Command, Session};
use crate::sources::{Place, Sources, Told};
use crate::teller::Teller;
use crate::track::Track;

/// The files that are kept: a song of each album that was played, who the listener
/// is on their server, and where they put the letters of the keyboard.
const PLAYED: &str = "played.json";
const ACCOUNT: &str = "server.json";
const LETTERS: &str = "letters.json";
/// The songs of the drives in the list of the listener.
const LIST: &str = "list.json";
/// Whether the listener was asked for the music of the device.
const ASKED: &str = "asked.json";
/// What the server is still to be told.
const OWED: &str = "owed.json";

/// How long a server that does not answer is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// What the threads tell.
pub enum News {
    Player(Report),
    Words(Track, Option<Lyrics>),
    Sources(Told),
    /// Some went on, or ended.
    Downloads,
    Found(Number, http::Result<Found>),
    SignedIn(Number, server::Result<Account>),
}

/// What the listener is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Quit,
    SignOut,
    /// Whether to remove some downloads.
    Removal,
    /// Whether the system may be asked to let the application know the music of the
    /// device.
    Device,
    /// Whether the system may be asked to open the drives to the application.
    Drives,
}

/// What a finger can touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Browsing(browsing::Target),
    Playing(playing::Target),
    /// To the question.
    Answer(usize),
}

/// What the listener has just done, and does not see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Queued,
    Listed,
    Unlisted,
    DownloadStarted,
    DownloadCancelled,
}

/// Takes the news, from any thread.
pub type Tell = Arc<dyn Fn(News) + Send + Sync>;

struct Threads {
    player: Player,
    sources: Sources,
    downloads: Downloads,
    reader: Worker,
    /// Writes the files that are kept.
    keeper: Worker,
    teller: Teller,
    covers: Arc<Covers>,
    /// The number of the song that plays: the words of the others are not looked
    /// for any more.
    current: Arc<AtomicU64>,
    /// The directory of what is kept.
    kept_in: PathBuf,
    tell: Tell,
}

#[derive(Default)]
pub struct Stage {
    pub browsing: Browsing,
    pub playing: Playing,
    /// What plays is seen, and not what there is to play.
    is_on_player: bool,
    /// All that there is plays as soon as it is read, that of the server too.
    plays_all: bool,
    /// Grows each time that the records or the rows of the home change.
    edition: i32,
    /// The last edition of the downloads that is shown.
    copied: u64,
    held: Held,
    threads: Option<Threads>,
    /// What there is on the drives is read.
    is_ready: bool,
    /// The server is still to give its music.
    awaits_server: bool,
    account: Option<Account>,
    /// The songs of the drives that the listener put in their list, the last one first.
    list: Vec<String>,
    /// Why the server does not give its music.
    trouble: Option<Trouble>,
    linking: Option<Linking>,
    hearing: Hearing,
    letters: Option<Letters>,
    /// The listener is asked, and is on the button that does it.
    question: Option<(Question, bool)>,
    /// The songs whose downloads they are asked about.
    to_remove: HashSet<String>,
    has_left: bool,
    /// The system only lets the application read the drives as this tells.
    access: Option<Access>,
    device: Option<Device>,
    /// Whether the application may know its songs. `None` until its system tells.
    may_read_device: Option<bool>,
    /// The listener was asked for them once, and finds them among the settings.
    has_asked_for_device: bool,
    /// Opens the page of the updates of the application.
    show_updates: Option<fn()>,
    /// A drive was plugged in that the application may not read. The listener is
    /// asked once they see the home.
    has_closed_drive: bool,
    session: Session,
    nudges: Vec<Option<Direction>>,
    notice: Option<Notice>,
}

impl Stage {
    /// Starts the threads, which end with this. What lasts is kept in a directory, and
    /// the songs of the server in another.
    /// `language` tells where the letters of the keyboard are at first.
    pub fn start(
        &mut self,
        place: Place,
        kept_in: PathBuf,
        downloaded_in: PathBuf,
        language: &str,
        tell: Tell,
    ) -> anyhow::Result<Arc<Covers>> {
        self.browsing = Browsing::new(kept(&kept_in.join(PLAYED)).unwrap_or_default());
        if let Place::Drives(device) = &place {
            self.device = *device;
        }
        self.has_asked_for_device = kept(&kept_in.join(ASKED)).unwrap_or_default();
        self.browsing.offer_device(self.device.is_some());
        self.browsing.offer_drives(self.may_read_drives().is_some());
        self.browsing.offer_updates(self.offers_updates());
        self.account = kept(&kept_in.join(ACCOUNT));
        self.awaits_server = self.account.is_some();
        self.letters = Some(Letters::open(kept_in.join(LETTERS), language));
        self.list = kept(&kept_in.join(LIST)).unwrap_or_default();
        let covers = Arc::new(Covers::open()?);
        let teller = Teller::open(kept_in.join(OWED))?;
        let listed = teller.listed();
        let reports = Arc::clone(&tell);
        let downloads = Downloads::new(downloaded_in, move || reports(News::Downloads))?;
        downloads.be(self.account.as_ref());
        self.browsing.follow(downloads.copies().clone());
        let reports = Arc::clone(&tell);
        let player = Player::new(&[], move |report| reports(News::Player(report)))?;
        let told = Arc::clone(&tell);
        let told = Arc::new(move |news| told(News::Sources(news)));
        self.threads = Some(Threads {
            player,
            sources: Sources::open(
                place,
                self.account.clone(),
                listed,
                self.list.clone(),
                downloads.copies().clone(),
                RETRY_AFTER,
                told,
            )?,
            downloads,
            reader: Worker::new("songs")?,
            keeper: Worker::new("files")?,
            teller,
            covers: Arc::clone(&covers),
            current: Arc::default(),
            kept_in,
            tell,
        });
        Ok(covers)
    }

    /// The system only lets the application read the drives as this tells: to call
    /// before [`Self::start`].
    pub fn limit_drives(&mut self, access: Access) {
        self.access = Some(access);
    }

    /// The settings lead to the updates of the application, which `show` opens.
    pub fn offer_updates(&mut self, show: fn()) {
        self.show_updates = Some(show);
    }

    pub fn offers_updates(&self) -> bool {
        self.show_updates.is_some()
    }

    /// Whether the application may read the drives. `None` where all may, or where
    /// nobody can be asked.
    pub fn may_read_drives(&self) -> Option<bool> {
        let access = self.access.filter(|access| access.ask.is_some());
        access.map(|access| access.is_given)
    }

    /// Whether the application may know the songs of the device itself. `None` where
    /// its system does not know them.
    pub fn may_read_device(&self) -> Option<bool> {
        self.device
            .map(|_| self.may_read_device.unwrap_or_default())
    }

    /// Tells the system what plays, from now on.
    pub fn follow_with(&mut self, session: Session) {
        self.session = session;
    }

    /// Does what the system asks of what plays.
    pub fn command(&mut self, command: Command) {
        self.playing.obey(command);
        self.obey();
    }

    pub fn hand(&self) -> Hand {
        self.held.hand()
    }

    /// Whether what plays is seen, and not what there is to play.
    pub fn is_on_player(&self) -> bool {
        self.is_on_player
    }

    /// Changes each time that the records or the rows of the home do.
    pub fn edition(&self) -> i32 {
        self.edition
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready
    }

    /// Whether what the server has is still to come.
    pub fn awaits_server(&self) -> bool {
        self.awaits_server
    }

    pub fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    /// Why the server does not give its music.
    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub fn linking(&self) -> Option<&Linking> {
        self.linking.as_ref()
    }

    /// What the listener is asked, and whether they are about to accept.
    pub fn question(&self) -> Option<(Question, bool)> {
        self.question
    }

    /// How many downloads the listener is asked about.
    pub fn removed(&self) -> usize {
        self.to_remove.len()
    }

    pub fn has_left(&self) -> bool {
        self.has_left
    }

    pub fn learn(&mut self, news: News) {
        match news {
            News::Player(report @ Report::Started(_)) => {
                info!("a song starts");
                self.playing.take(report);
                self.remember();
                // The queue may have lost this song meanwhile, and play no more.
                let song = self.playing.song().filter(|_| !self.playing.has_ended());
                let heard = song.and_then(|song| self.hearing.start(song, Timestamp::now()));
                self.tell(heard);
                self.settle();
            }
            News::Player(report) => {
                self.playing.take(report);
                let heard = match report {
                    Report::Reached(ticket, place) if self.playing.is_at(ticket) => {
                        self.hearing.reach(place)
                    }
                    _ if self.playing.has_ended() => self.hearing.stop(),
                    _ => None,
                };
                self.tell(heard);
            }
            News::Words(track, words) => self.playing.learn(&track, words),
            News::Sources(Told::Records {
                records,
                awaits_server,
            }) => {
                self.is_ready = true;
                self.awaits_server = awaits_server;
                if let Some(threads) = &self.threads {
                    // What plays may be gone, and is still seen.
                    let queue = self.playing.queue().songs();
                    threads.covers.know(records.tracks().chain(queue));
                }
                let is_whole = !awaits_server && !records.albums().is_empty();
                if is_whole && self.plays_all {
                    self.play(Queue::new(records.all(), 0));
                }
                self.browsing.renew(*records);
                self.hand_list();
                self.edition += 1;
            }
            News::Sources(Told::Drives { are_plugged }) => {
                self.has_closed_drive = are_plugged && self.may_read_drives() == Some(false);
                if !are_plugged && matches!(self.question, Some((Question::Drives, _))) {
                    self.question = None;
                }
            }
            News::Sources(Told::Device { may_be_read }) => {
                self.may_read_device = Some(may_be_read);
                if may_be_read && matches!(self.question, Some((Question::Device, _))) {
                    self.question = None;
                }
            }
            News::Sources(Told::Server(trouble)) => {
                self.trouble = trouble;
                if trouble.is_none() {
                    self.settle();
                    if let Some(threads) = &self.threads {
                        threads.downloads.resume();
                    }
                }
            }
            News::Downloads => self.follow_downloads(),
            News::Found(number, found) => {
                if let Some(linking) = &mut self.linking {
                    linking.learn_found(number, found);
                }
            }
            News::SignedIn(number, account) => self.learn_account(number, account),
        }
        self.obey();
    }

    fn learn_account(&mut self, number: Number, account: server::Result<Account>) {
        match (&mut self.linking, account) {
            (Some(linking), account) if linking.awaits(number) => {
                if let Some(account) = linking.learn_account(number, account) {
                    self.link(Some(account));
                    self.linking = None;
                    self.browsing.go_home();
                }
            }
            // They gave up before the server let them in.
            (_, Ok(account)) => {
                if let Some(threads) = &self.threads {
                    threads.teller.leave(account);
                }
            }
            (_, Err(_)) => {}
        }
    }

    pub fn hear(&mut self, heard: Heard) -> Vec<Act> {
        let acts = self.held.hear(heard);
        self.follow(&acts);
        acts
    }

    pub fn let_keys_go(&mut self) {
        let acts = self.held.let_keys_go();
        self.type_in(Input::ReleaseAll);
        self.follow(&acts);
    }

    /// A finger chooses this, or asks for its options.
    pub fn touch(&mut self, target: Target, button: Button) {
        let is_there = match target {
            _ if self.linking.is_some() => false,
            Target::Answer(place) => match &mut self.question {
                Some((_, is_on_it)) => {
                    *is_on_it = place > 0;
                    true
                }
                None => false,
            },
            _ if self.question.is_some() => false,
            Target::Browsing(target) => !self.is_on_player && self.browsing.point(target),
            Target::Playing(target) => self.is_on_player && self.playing.point(target),
        };
        if is_there {
            self.press(button);
        }
    }

    /// Does what a button does.
    pub fn press(&mut self, button: Button) {
        self.follow(&[Act::Press(button)]);
    }

    /// The gesture of the system goes back. False from the home, where there is
    /// nothing to go back to.
    pub fn go_back(&mut self) -> bool {
        let goes_back = !self.is_home_seen();
        if goes_back {
            self.press(Button::Back);
        }
        goes_back
    }

    /// Shows what plays, if it is not seen already.
    pub fn go_to_player(&mut self) {
        if !self.is_on_player {
            self.press(Button::Action);
        }
    }

    /// A finger asks to quit, among the settings.
    pub fn ask_to_quit(&mut self) {
        if self.question.is_none() && self.browsing.leaf() == Some(browsing::Leaf::Settings) {
            self.question = Some((Question::Quit, false));
        }
    }

    /// Stops the song that plays, or goes on with it.
    pub fn toggle(&mut self) {
        self.playing.toggle();
        self.obey();
    }

    /// A finger is on this part of the bar of the song that plays, from 0 to 1, or has
    /// just left it.
    pub fn slide(&mut self, part: f64, has_left: bool) {
        self.playing.slide(part);
        if has_left {
            self.playing.arrive();
        }
        self.obey();
    }

    /// The system took the finger away: the song stays where it is.
    pub fn cancel_slide(&mut self) {
        self.playing.cancel_slide();
    }

    /// Gives the on-screen keyboard what happens, if it is there.
    pub fn type_in(&mut self, input: Input) {
        let now = self.held.now_ms();
        let Some(linking) = &mut self.linking else {
            return;
        };
        match linking.type_in(now, input) {
            None => {}
            Some(Wish::Nudge(direction)) => self.nudges.push(direction),
            Some(Wish::Leave) => self.linking = None,
            Some(Wish::Arrange(arrangement)) => {
                if let Some(letters) = &mut self.letters {
                    letters.arrange(arrangement);
                }
            }
            Some(Wish::Find { number, address }) => {
                if let Some(threads) = &self.threads {
                    threads.link(move || News::Found(number, account::find(&address)));
                }
            }
            Some(Wish::SignIn {
                number,
                found,
                name,
                password,
            }) => {
                if let Some(threads) = &self.threads {
                    threads.link(move || {
                        News::SignedIn(number, account::sign_in(&found, &name, &password))
                    });
                }
            }
        }
    }

    /// Whether [`Self::tick`] has something to do later.
    pub fn is_ticking(&self) -> bool {
        self.held.is_ticking() || self.typing_deadline_ms().is_some()
    }

    /// Repeats the button that is held. False when nothing happened.
    pub fn tick(&mut self) -> bool {
        let acts = self.held.tick();
        self.follow(&acts);
        let deadline = self.typing_deadline_ms();
        let is_due = deadline.is_some_and(|deadline| deadline <= self.held.now_ms());
        if is_due {
            self.type_in(Input::Tick);
        }
        is_due || !acts.is_empty()
    }

    fn typing_deadline_ms(&self) -> Option<u64> {
        self.linking.as_ref()?.deadline_ms()
    }

    /// Where the listener found nothing; `None` for a button that does nothing.
    pub fn take_nudges(&mut self) -> Vec<Option<Direction>> {
        std::mem::take(&mut self.nudges)
    }

    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notice.take()
    }

    /// Puts songs at the start of the list, one after the other, or takes them out.
    /// The server keeps the list, but for the songs that it does not have.
    fn put_in_list(&mut self, tracks: &[Track], is_in: bool) {
        let list = self.list.clone();
        let mut told = Vec::new();
        for track in tracks {
            let account = self.account.as_ref();
            let mut songs =
                account.map_or_else(Vec::new, |_| self.browsing.records().on_server(track));
            let is_kept_here = is_in && songs.is_empty();
            records::put_in(&mut self.list, &track.song().id, is_kept_here);
            if is_in {
                songs.truncate(1);
            }
            told.extend(songs);
        }
        let Some(threads) = &self.threads else {
            return;
        };
        if let Some(account) = &self.account {
            for song in &told {
                let account = account.clone();
                threads
                    .teller
                    .put_in_list(move || account.open(), song, is_in);
            }
            threads.sources.put_in_list(told, is_in);
        }
        if self.list != list {
            threads.keep(LIST, Some(self.list.clone()));
            threads.sources.show_list(self.list.clone());
        }
    }

    /// Gives the server the songs of the list that it turns out to have.
    fn hand_list(&mut self) {
        let records = self.browsing.records();
        let songs = self.list.iter().rev().filter_map(|song| records.find(song));
        let theirs = songs.filter(|track| !records.on_server(track).is_empty());
        let theirs: Vec<_> = theirs.cloned().collect();
        if !theirs.is_empty() {
            self.put_in_list(&theirs, true);
        }
    }

    fn follow(&mut self, acts: &[Act]) {
        for act in acts {
            match (*act, self.question) {
                (Act::Release(button), _) => {
                    self.playing.release(button);
                    self.type_in(Input::Released(keyboard::key(button)));
                }
                (Act::Press(button), _) if self.linking.is_some() => {
                    self.type_in(Input::Pressed(keyboard::key(button)));
                }
                (Act::Press(button), Some((question, is_on_it))) => {
                    self.answer(button, question, is_on_it);
                }
                // The keyboard repeats by itself what is held.
                (Act::Repeat(_), _) if self.linking.is_some() => {}
                (Act::Repeat(_), Some(_)) => {}
                (Act::Press(Button::Action), None)
                    if !self.is_on_player && self.browsing.options().is_none() =>
                {
                    if self.playing.song().is_some() {
                        self.is_on_player = true;
                    } else {
                        self.nudges.push(None);
                    }
                }
                (Act::Press(button), None) if self.is_on_player => self.playing.press(button),
                (Act::Repeat(repeat), None) if self.is_on_player => self.playing.repeat(repeat),
                (Act::Press(button), None) => {
                    if button == Button::Confirm && self.browsing.repeats() {
                        self.held.repeat();
                    }
                    self.browsing.press(button);
                }
                (Act::Repeat(repeat), None) => self.browsing.press(repeat.button),
            }
            for sign in self.playing.take_signs() {
                match sign {
                    Sign::Nudge(direction) => self.nudges.push(direction),
                    Sign::Leave => self.is_on_player = false,
                }
            }
            for sign in self.browsing.take_signs() {
                match sign {
                    browsing::Sign::Nudge(direction) => self.nudges.push(direction),
                    browsing::Sign::Leave => self.question = Some((Question::Quit, false)),
                    browsing::Sign::Server if self.is_to_sign_in() => self.ask_for_server(),
                    browsing::Sign::Server => {
                        self.question = Some((Question::SignOut, false));
                    }
                    browsing::Sign::Device => self.ask_for_device(),
                    browsing::Sign::Drives => self.ask_for_drives(),
                    browsing::Sign::Updates => {
                        if let Some(show) = self.show_updates {
                            show();
                        }
                    }
                    browsing::Sign::Fill => self.fill(),
                }
            }
            if let Some(queue) = self.browsing.take_chosen() {
                self.play(queue);
            }
            if let Some((rank, songs)) = self.browsing.take_added() {
                self.playing.add(rank, songs);
                self.notice = Some(Notice::Queued);
            }
            if let Some((song, is_in)) = self.browsing.take_listed() {
                self.put_in_list(&[song], is_in);
                self.notice = Some(if is_in {
                    Notice::Listed
                } else {
                    Notice::Unlisted
                });
            }
            if let Some((deed, tracks)) = self.browsing.take_asked() {
                self.download(deed, &tracks);
            }
        }
        self.obey();
    }

    /// Copies the songs that the server has among these, or undoes that.
    fn download(&mut self, deed: Deed, tracks: &[Track]) {
        let Some(threads) = &self.threads else {
            return;
        };
        let copies = threads.downloads.copies();
        let theirs = tracks.iter().filter(|track| track.server().is_some());
        let theirs = theirs.map(Track::song);
        let notice = match deed {
            Deed::Start => {
                threads.downloads.add(theirs.cloned().collect());
                Notice::DownloadStarted
            }
            Deed::Cancel => {
                let pending =
                    theirs.filter(|song| copies.progress([&*song.id]) != Some(Progress::Done));
                let pending = pending.map(|song| song.id.clone()).collect();
                threads.downloads.remove(pending);
                Notice::DownloadCancelled
            }
            Deed::Remove => {
                let asked = theirs.filter(|song| copies.progress([&*song.id]).is_some());
                self.to_remove = asked.map(|song| song.id.clone()).collect();
                self.question = Some((Question::Removal, false));
                return;
            }
        };
        // The button of the page tells it.
        let is_seen = matches!(
            self.browsing.leaf(),
            Some(Leaf::Songs {
                spot: Spot::Action(_),
                ..
            })
        );
        if !is_seen {
            self.notice = Some(notice);
        }
        self.follow_downloads();
    }

    /// Shows how far the downloads are.
    fn follow_downloads(&mut self) {
        let Some(threads) = &self.threads else {
            return;
        };
        let copies = threads.downloads.copies();
        let edition = copies.edition();
        if self.copied != edition {
            self.copied = edition;
            let account = self.account.as_ref();
            let songs = account.map_or_else(Vec::new, |account| copies.ids(account));
            threads.sources.follow_copies();
            let next = self.playing.queue().after();
            let next = next.map(|track| track.song().id.clone());
            let has_next = |songs: &[String]| next.as_ref().is_some_and(|it| songs.contains(it));
            let has_moved = has_next(self.browsing.downloaded()) != has_next(&songs);
            self.browsing.show_downloaded(songs);
            if has_moved {
                self.playing.find_next_again();
            }
            self.edition += 1;
        }
        self.browsing.renew_options();
    }

    /// Plays all that there is, album after album, as soon as it is read.
    pub fn play_all(&mut self) {
        self.plays_all = true;
    }

    fn play(&mut self, queue: Queue<Track>) {
        self.plays_all = false;
        self.playing.play(queue);
        self.is_on_player = true;
    }

    /// Tells the server what it could not be told before.
    fn settle(&self) {
        if let (Some(account), Some(threads)) = (&self.account, &self.threads) {
            let account = account.clone();
            threads.teller.settle(move || account.open());
        }
    }

    /// Tells the server that has the song.
    fn tell(&self, heard: Option<(Track, hearing::Heard)>) {
        if let (Some((track, heard)), Some(threads)) = (heard, &self.threads) {
            threads.teller.tell(&track, heard);
        }
    }

    fn remember(&mut self) {
        let Some(song) = self.playing.song() else {
            return;
        };
        self.browsing.remember(song);
        self.edition += 1;
        if let Some(threads) = &self.threads {
            threads.keep(PLAYED, Some(self.browsing.played().to_vec()));
        }
    }

    fn answer(&mut self, button: Button, question: Question, is_on_it: bool) {
        match button {
            Button::Left if is_on_it => self.question = Some((question, false)),
            Button::Right if !is_on_it => self.question = Some((question, true)),
            Button::Confirm | Button::Back => {
                self.question = None;
                match question {
                    _ if button == Button::Back || !is_on_it => {}
                    Question::Quit => self.has_left = true,
                    Question::SignOut => self.link(None),
                    Question::Removal => {
                        let songs = self.to_remove.clone();
                        if let Some(threads) = &self.threads {
                            threads.downloads.remove(songs);
                        }
                        self.follow_downloads();
                    }
                    Question::Device => self.ask_for_device(),
                    Question::Drives => self.ask_for_drives(),
                }
            }
            _ => self.nudges.push(direction_of(button)),
        }
    }

    /// Does what may bring some music, as there is none.
    fn fill(&mut self) {
        if !self.is_ready || self.awaits_server {
            self.nudges.push(None);
        } else if self.is_to_sign_in() {
            self.ask_for_server();
        } else if let Some(threads) = &self.threads {
            self.awaits_server = true;
            threads.follow(self.account.clone());
        }
    }

    fn ask_for_device(&self) {
        if let Some(device) = self.device {
            (device.ask)();
        }
    }

    /// Whether they are to be asked for it now: only where the listener has their music
    /// at hand, which a television is not.
    fn is_to_ask_for_device(&self) -> bool {
        self.may_read_device == Some(false)
            && !self.has_asked_for_device
            && touch::is_used()
            && self.is_home_seen()
    }

    /// The application starts again once it is allowed to read them.
    fn ask_for_drives(&self) {
        if let Some(ask) = self.access.and_then(|access| access.ask) {
            ask();
        }
    }

    /// Whether nothing is over the home.
    fn is_home_seen(&self) -> bool {
        !self.is_on_player
            && self.question.is_none()
            && self.linking.is_none()
            && self.browsing.is_home_seen()
    }

    fn is_to_sign_in(&self) -> bool {
        self.account.is_none() || self.trouble == Some(Trouble::Refused)
    }

    fn ask_for_server(&mut self) {
        let letters = self.letters.as_ref();
        let arrangement = letters.map_or(Arrangement::Qwerty, Letters::arrangement);
        let account = self.account.as_ref();
        let address = account.map(Account::address).unwrap_or_default();
        let name = account.map(|account| account.name.clone());
        self.linking = Some(Linking::new(arrangement, address, name.unwrap_or_default()));
    }

    /// Whether some of what plays comes from the server.
    pub fn needs_server(&self) -> bool {
        let queue = self.playing.queue().songs();
        queue.iter().any(|track| track.server().is_some())
    }

    /// Takes the music of this server in place of that of the one before.
    fn link(&mut self, account: Option<Account>) {
        if self.needs_server() {
            self.playing.play(Queue::default());
            self.is_on_player = false;
            let heard = self.hearing.stop();
            self.tell(heard);
        }
        self.trouble = None;
        self.awaits_server = account.is_some();
        let before = std::mem::replace(&mut self.account, account);
        if let Some(threads) = &self.threads {
            let is_same = before
                .as_ref()
                .zip(self.account.as_ref())
                .is_some_and(|(before, now)| before.is_same(now));
            if !is_same {
                threads.teller.forget();
            }
            threads.downloads.be(self.account.as_ref());
            threads.follow(self.account.clone());
            // Two servers can call two covers the same.
            threads.covers.forget();
            threads.keep(ACCOUNT, self.account.clone());
            if let Some(before) = before {
                threads.teller.leave(before);
            }
        }
    }

    /// Gives the threads what there is to do.
    fn obey(&mut self) {
        if self.has_closed_drive && self.is_home_seen() {
            self.has_closed_drive = false;
            self.question = Some((Question::Drives, false));
        } else if self.is_to_ask_for_device() {
            self.has_asked_for_device = true;
            self.question = Some((Question::Device, false));
            if let Some(threads) = &self.threads {
                threads.keep(ASKED, Some(true));
            }
        }
        self.session.follow(&self.playing, Instant::now());
        let errands = self.playing.take_errands();
        let Some(threads) = &self.threads else {
            return;
        };
        for errand in errands {
            match errand {
                Errand::Play(order) => threads.play(order),
                Errand::FindWords(track) => threads.find_words(track),
            }
        }
    }
}

/// However the window closes.
impl Drop for Stage {
    fn drop(&mut self) {
        let heard = self.hearing.stop();
        self.tell(heard);
    }
}

impl Threads {
    fn play(&self, order: Order<Track>) {
        let done = match order {
            Order::Open(track, ticket) => self.player.obey(Order::Open(&track.address(), ticket)),
            Order::FollowWith(next) => {
                let track = next.as_ref().map(|(track, _)| track.clone());
                self.covers.prepare(track);
                let next = next.map(|(track, ticket)| (track.address(), ticket));
                let next = next.as_ref().map(|(address, ticket)| (&**address, *ticket));
                self.player.obey(Order::FollowWith(next))
            }
            Order::Play => self.player.obey(Order::Play),
            Order::Pause => self.player.obey(Order::Pause),
            Order::Seek(position) => self.player.obey(Order::Seek(position)),
            Order::Stop => self.player.obey(Order::Stop),
        };
        if let Err(error) = done {
            error!(%error, "the player does not obey");
        }
    }

    fn follow(&self, account: Option<Account>) {
        if let Err(error) = self.sources.link(account, self.teller.listed()) {
            error!(%error, "the server is not read");
        }
    }

    /// Has the server answer, and tells what it says. What was asked before may
    /// still wait for another server.
    fn link(&self, ask: impl FnOnce() -> News + Send + 'static) {
        let tell = Arc::clone(&self.tell);
        let asking = thread::Builder::new().name("linking".to_owned());
        if let Err(error) = asking.spawn(move || tell(ask())) {
            error!(%error, "nothing is asked of the server");
        }
    }

    /// Writes one of the files that are kept, or removes it.
    fn keep(&self, name: &str, value: Option<impl Serialize + Send + 'static>) {
        let file = self.kept_in.join(name);
        self.keeper.run(move || {
            let kept = match value {
                Some(value) => files::keep(&file, &value),
                None => fs::remove_file(&file).or_else(|error| match error.kind() {
                    io::ErrorKind::NotFound => Ok(()),
                    _ => Err(error),
                }),
            };
            if let Err(error) = kept {
                warn!(%error, file = %file.display(), "a file is not kept");
            }
        });
    }

    fn find_words(&self, track: Track) {
        let number = track.number();
        let tell = Arc::clone(&self.tell);
        let current = Arc::clone(&self.current);
        current.store(number, Ordering::Relaxed);
        self.reader.run(move || {
            if current.load(Ordering::Relaxed) != number {
                return;
            }
            let words = track.lyrics().unwrap_or_else(|error| {
                warn!(%error, "the words of a song are not read");
                None
            });
            tell(News::Words(track, words));
        });
    }
}

/// What a file holds, if it can be read.
fn kept<T: DeserializeOwned>(file: &Path) -> Option<T> {
    files::read(file).unwrap_or_else(|error| {
        warn!(%error, file = %file.display(), "what was kept is not read");
        None
    })
}

#[cfg(test)]
mod tests {
    use hearth_controller::Change;
    use hearth_controller::buttons::Device;
    use serde_json::json;

    use super::*;
    use crate::browsing::{Leaf, Setting};
    use crate::downloads::Copies;
    use crate::library::{Clue, Song};
    use crate::records::{Records, Shelf};
    use crate::server::subsonic;
    use crate::track::Source;
    use crate::track::test::track;

    fn press(stage: &mut Stage, button: Button) {
        for change in [Change::Pressed(button), Change::Released(button)] {
            stage.hear(Heard::Button(Device::Keyboard, change));
        }
    }

    fn records(records: Records) -> News {
        News::Sources(Told::Records {
            records: Box::new(records),
            awaits_server: false,
        })
    }

    /// On the page of an album of two songs, the first of which plays.
    fn playing() -> Stage {
        let songs = ["a", "b"].map(|id| {
            track(Song {
                id: id.to_owned(),
                title: id.to_owned(),
                album: Some("Tides".to_owned()),
                ..Song::default()
            })
        });
        let clue = Clue::Song("a".to_owned());
        let mut stage = Stage::default();
        stage.learn(records(Records::new(songs.into(), &[clue])));
        press(&mut stage, Button::Confirm);
        assert!(!stage.is_on_player());
        press(&mut stage, Button::Confirm);
        stage.learn(News::Player(Report::Started(1)));
        stage
    }

    #[test]
    fn the_listener_goes_from_what_plays_to_the_album_and_back() {
        let mut stage = playing();
        assert!(stage.is_on_player());
        assert_eq!(stage.browsing.played(), ["a"]);
        press(&mut stage, Button::Back);
        assert!(!stage.is_on_player());
        assert!(stage.browsing.leaf().is_some());
        press(&mut stage, Button::Action);
        assert!(stage.is_on_player());
        assert_eq!(stage.take_nudges(), []);
        let mut stage = Stage::default();
        press(&mut stage, Button::Action);
        assert_eq!(stage.take_nudges(), [None]);
    }

    #[test]
    fn all_plays_once_there_is_something_to_play() {
        let mut stage = Stage::default();
        stage.play_all();
        stage.learn(records(Records::default()));
        assert!(!stage.is_on_player());
        let song = track(Song::default());
        // Those that were copied from the server, which is still to give the others.
        let mut early = records(Records::new(vec![song.clone()], &[]));
        if let News::Sources(Told::Records { awaits_server, .. }) = &mut early {
            *awaits_server = true;
        }
        stage.learn(early);
        assert!(!stage.is_on_player());
        stage.learn(records(Records::new(vec![song], &[])));
        assert!(stage.is_on_player());
    }

    #[test]
    fn the_listener_is_asked_before_they_leave() {
        let mut stage = playing();
        for _ in 0..4 {
            press(&mut stage, Button::Back);
        }
        assert_eq!(stage.question(), Some((Question::Quit, false)));
        press(&mut stage, Button::Confirm);
        assert_eq!((stage.question(), stage.has_left()), (None, false));
        press(&mut stage, Button::Back);
        press(&mut stage, Button::Right);
        press(&mut stage, Button::Back);
        assert_eq!((stage.question(), stage.has_left()), (None, false));
        for button in [Button::Back, Button::Right, Button::Confirm] {
            press(&mut stage, button);
        }
        assert!(stage.has_left());
    }

    #[test]
    fn a_server_is_linked_from_the_settings_or_when_there_is_no_music() {
        let mut stage = Stage::default();
        stage.learn(records(Records::default()));
        press(&mut stage, Button::Confirm);
        assert!(stage.linking().is_some());
        press(&mut stage, Button::Back);
        assert!(stage.linking().is_none());
        for button in [Button::Up, Button::Confirm, Button::Confirm] {
            press(&mut stage, button);
        }
        assert!(stage.linking().is_some());
        press(&mut stage, Button::Back);
        assert_eq!(stage.browsing.leaf(), Some(Leaf::Settings));
    }

    fn account() -> serde_json::Result<Account> {
        let server = subsonic::Account::new("http://nas", "Ada", "secret");
        serde_json::from_value(json!({
            "server": "Navidrome", "name": "Ada", "access": { "subsonic": server }
        }))
    }

    #[test]
    fn what_a_server_plays_stops_when_the_listener_signs_out() -> anyhow::Result<()> {
        let account = account()?;
        let song = Track::new(
            Song::default(),
            Source::Server(account.open(), Copies::default()),
        );
        let mut stage = Stage::default();
        stage.account = Some(account);
        stage.learn(records(Records::default()));
        stage.play(Queue::new(vec![song], 0));
        stage.learn(News::Player(Report::Started(1)));
        for button in [Button::Back, Button::Up, Button::Confirm, Button::Confirm] {
            press(&mut stage, button);
        }
        assert_eq!(stage.question(), Some((Question::SignOut, false)));
        press(&mut stage, Button::Right);
        press(&mut stage, Button::Confirm);
        assert!(stage.account().is_none());
        assert!(stage.playing.song().is_none());
        // The server was told already.
        assert_eq!(stage.hearing.stop(), None);
        Ok(())
    }

    #[test]
    fn signing_in_again_starts_from_what_is_known() -> anyhow::Result<()> {
        let mut stage = Stage::default();
        stage.account = Some(account()?);
        stage.learn(records(Records::default()));
        stage.learn(News::Sources(Told::Server(Some(Trouble::Refused))));
        press(&mut stage, Button::Confirm);
        let address = stage.linking().map(|linking| linking.entry().given_back());
        assert_eq!(address.as_deref(), Some("http://nas"));
        Ok(())
    }

    #[test]
    fn erasing_goes_on_while_the_button_is_held() {
        let mut stage = Stage::default();
        let song = track(Song {
            album: Some("Moon".to_owned()),
            ..Song::default()
        });
        stage.learn(records(Records::new(vec![song], &[])));
        for button in [Button::Up, Button::Left, Button::Confirm] {
            press(&mut stage, button);
        }
        let held = Heard::Button(Device::Keyboard, Change::Pressed(Button::Confirm));
        // On a letter, then on the key that erases.
        stage.hear(held);
        assert!(!stage.is_ticking());
        press(&mut stage, Button::Confirm);
        press(&mut stage, Button::Up);
        press(&mut stage, Button::Right);
        stage.hear(held);
        assert!(stage.is_ticking());
    }

    #[test]
    fn a_finger_only_touches_what_is_seen() {
        let mut stage = playing();
        let control = Target::Playing(playing::Target::Control(playing::Control::Play));
        stage.touch(control, Button::Confirm);
        assert!(!stage.playing.is_playing());
        // The bar of the song is still there for a moment.
        stage.go_to_player();
        assert_eq!(stage.playing.face(), playing::Face::Cover);
        press(&mut stage, Button::Back);
        stage.touch(control, Button::Confirm);
        assert!(!stage.playing.is_playing());
        stage.ask_to_quit();
        assert!(stage.question().is_none());
        stage.go_to_player();
        assert!(stage.is_on_player());
    }

    fn drives(are_plugged: bool) -> News {
        News::Sources(Told::Drives { are_plugged })
    }

    fn closed_drives() -> Stage {
        let mut stage = Stage::default();
        stage.limit_drives(Access {
            is_given: false,
            ask: Some(|| {}),
        });
        stage
    }

    #[test]
    fn the_drives_are_asked_for_once_the_home_is_seen() {
        let mut stage = Stage::default();
        stage.learn(drives(true));
        assert_eq!((stage.question(), stage.may_read_drives()), (None, None));

        let mut stage = closed_drives();
        assert_eq!(stage.may_read_drives(), Some(false));
        stage.learn(drives(false));
        assert_eq!(stage.question(), None);
        stage.learn(drives(true));
        assert_eq!(stage.question(), Some((Question::Drives, false)));
        stage.learn(drives(false));
        assert_eq!(stage.question(), None);

        // Not over the settings.
        let mut stage = closed_drives();
        press(&mut stage, Button::Up);
        press(&mut stage, Button::Confirm);
        stage.learn(drives(true));
        assert_eq!(stage.question(), None);
        press(&mut stage, Button::Back);
        assert_eq!(stage.question(), Some((Question::Drives, false)));
        // Only once.
        press(&mut stage, Button::Back);
        assert_eq!(stage.question(), None);
        stage.learn(News::Sources(Told::Server(None)));
        assert_eq!(stage.question(), None);

        let mut stage = Stage::default();
        stage.limit_drives(Access {
            is_given: true,
            ask: Some(|| {}),
        });
        stage.learn(drives(true));
        assert_eq!(stage.question(), None);
    }

    #[test]
    fn the_music_of_the_device_is_asked_for_once() {
        let device = |may_be_read| News::Sources(Told::Device { may_be_read });
        let mut stage = Stage::default();
        stage.learn(device(false));
        // On a television.
        assert_eq!(stage.question(), None);
        touch::set_touched(true);
        stage.learn(device(false));
        assert_eq!(stage.question(), Some((Question::Device, false)));
        stage.learn(device(true));
        assert_eq!(stage.question(), None);
        stage.learn(device(false));
        assert_eq!(stage.question(), None);
    }

    #[test]
    fn the_gesture_of_the_system_goes_back_to_the_home_and_no_further() {
        let mut stage = playing();
        assert!(stage.go_back());
        assert!(!stage.is_on_player());
        assert!(stage.go_back());
        assert_eq!(stage.browsing.leaf(), None);
        assert!(!stage.go_back());
        assert_eq!(stage.question(), None);
        assert!(stage.playing.is_playing());
        stage.command(Command::Pause);
        assert!(!stage.playing.is_playing());
    }

    #[test]
    fn the_list_has_the_songs_that_no_server_has() -> anyhow::Result<()> {
        let song = |id: &str| Song {
            id: id.to_owned(),
            title: id.to_owned(),
            album: Some("Tides".to_owned()),
            album_artist: Some("Ada".to_owned()),
            track: Some(if id == "a" { 1 } else { 2 }),
            ..Song::default()
        };
        let account = account()?;
        let of_server = |title: &str| {
            let song = Song {
                id: format!("server {title}"),
                ..song(title)
            };
            Track::new(song, Source::Server(account.open(), Copies::default()))
        };
        let drive = Shelf {
            tracks: ["a", "b"].map(|id| track(song(id))).into(),
            ..Shelf::default()
        };
        let server = Shelf {
            tracks: vec![of_server("a")],
            ..Shelf::default()
        };
        let mut stage = Stage::default();
        stage.account = Some(account);
        // The server is still to give its music.
        stage.learn(records(Records::join(&drive, &Shelf::default(), &[])));
        for track in [&drive.tracks[0], &drive.tracks[1], &drive.tracks[0]] {
            stage.put_in_list(std::slice::from_ref(track), true);
        }
        assert_eq!(stage.list, ["b", "a"]);
        stage.learn(records(Records::join(&drive, &server, &stage.list)));
        assert_eq!(stage.list, ["b"]);
        stage.put_in_list(&drive.tracks, true);
        assert_eq!(stage.list, ["b"]);
        stage.put_in_list(&drive.tracks, false);
        assert!(stage.list.is_empty());
        Ok(())
    }

    #[test]
    fn a_question_is_answered_by_touch_before_all_else() {
        let mut stage = Stage::default();
        let settings = Target::Browsing(browsing::Target::Entry(browsing::Entry::Settings));
        stage.touch(settings, Button::Confirm);
        assert_eq!(stage.browsing.leaf(), Some(Leaf::Settings));
        stage.ask_to_quit();
        let server = Target::Browsing(browsing::Target::Setting(Setting::Server));
        stage.touch(server, Button::Confirm);
        assert!(matches!(stage.question(), Some((Question::Quit, _))));
        stage.touch(Target::Answer(0), Button::Confirm);
        assert!(stage.question().is_none());
        stage.touch(Target::Answer(0), Button::Confirm);
        assert_eq!(stage.browsing.leaf(), Some(Leaf::Settings));
    }
}
