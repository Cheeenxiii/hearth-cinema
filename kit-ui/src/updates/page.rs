//! What the page of the updates shows, and what its buttons do.

use std::time::{Duration, SystemTime};

use hearth_controller::buttons::Button;
use hearth_kit::releases::{Release, Version};
use serde::{Deserialize, Serialize};

/// How long after a look the next one comes, and after one that found nobody.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const AGAIN: Duration = Duration::from_secs(15 * 60);

/// What lasts from one run to the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// Whether the application looks by itself.
    pub looks: bool,
    /// The last version that the user was told of.
    told: Option<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            looks: true,
            told: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Stage {
    #[default]
    UpToDate,
    Looking,
    NotFound,
    Available,
    Barred,
    /// How much is there, from 0 to 1.
    Downloading(f32),
    NotDownloaded,
    Ready,
    Installing,
    NotInstalled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Focus {
    /// What has the application look by itself.
    Switch,
    /// The button that closes the page.
    #[default]
    Leaving,
    /// The one that goes on, when there is one.
    Acting,
}

/// What is to be done out of the page.
#[derive(Debug, PartialEq, Eq)]
pub enum Order {
    /// Writes [`Page::choice`].
    Keep,
    Look,
    /// Has the system ask whether the application may install.
    Allow,
    Download(Release),
    /// Gives the download up.
    Stop,
    Install,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct News {
    pub of_this: Vec<String>,
    pub of_newer: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rest {
    pub above: bool,
    pub below: bool,
}

#[derive(Debug, Default)]
pub struct Page {
    pub choice: Choice,
    /// The version that runs.
    version: Option<Version>,
    is_open: bool,
    stage: Stage,
    focus: Focus,
    newer: Option<Release>,
    /// What is new in the version that runs, and since then.
    news: News,
    /// Whether the rest of the news is above or below what is shown of them.
    rest: Rest,
    /// How many times the user went on in the news, less those they went back.
    steps: i32,
    /// The version whose file is there.
    downloaded: Option<Version>,
    /// When the last look ended, and how long it holds.
    last_look: Option<(SystemTime, Duration)>,
}

impl Page {
    pub fn new(choice: Choice, version: Option<Version>, news: Vec<String>) -> Self {
        Self {
            choice,
            version,
            news: News {
                of_this: news,
                of_newer: Vec::new(),
            },
            ..Self::default()
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn newer(&self) -> Option<&Release> {
        self.newer.as_ref()
    }

    /// What is new in the version that the page tells of.
    pub fn news(&self) -> &[String] {
        match self.stage {
            Stage::UpToDate | Stage::NotFound => &self.news.of_this,
            Stage::Available | Stage::Downloading(_) | Stage::Ready => &self.news.of_newer,
            _ => &[],
        }
    }

    pub fn steps(&self) -> i32 {
        self.steps
    }

    /// Where the view is in the news.
    pub fn place(&mut self, rest: Rest) {
        self.rest = rest;
    }

    pub fn focus(&self) -> Focus {
        if self.focus == Focus::Acting && !self.acts() {
            Focus::Leaving
        } else {
            self.focus
        }
    }

    /// Whether a button goes on from here.
    fn acts(&self) -> bool {
        match self.stage {
            Stage::UpToDate | Stage::Looking | Stage::Installing => false,
            Stage::Available => super::system::INSTALLS,
            _ => true,
        }
    }

    /// Whether the user is to be told of the newer version.
    pub fn has_news(&self) -> bool {
        self.choice.looks
            && !self.is_open
            && self.stage == Stage::Available
            && self.newer_name() != self.choice.told
    }

    fn newer_name(&self) -> Option<String> {
        Some(self.newer.as_ref()?.version.to_string())
    }

    /// The user knows of the newer version.
    pub fn tell(&mut self) -> Option<Order> {
        let newer = self.newer_name()?;
        if self.choice.told.as_ref() == Some(&newer) {
            return None;
        }
        self.choice.told = Some(newer);
        Some(Order::Keep)
    }

    pub fn look_if_due(&mut self, now: SystemTime) -> Option<Order> {
        (self.choice.looks && self.is_due(now)).then(|| self.look())
    }

    /// Whether the last look is too old, or from a clock that was set back since.
    fn is_due(&self, now: SystemTime) -> bool {
        let is_old = self.last_look.is_none_or(|(end, holds)| {
            now.duration_since(end)
                .map_or(true, |elapsed| elapsed >= holds)
        });
        let is_free = matches!(
            self.stage,
            Stage::UpToDate | Stage::NotFound | Stage::Available | Stage::Ready
        );
        is_old && is_free
    }

    /// Where the page is while nothing is under way.
    fn rest(&mut self) {
        self.stage = match &self.newer {
            None => Stage::UpToDate,
            Some(newer) if Some(newer.version) == self.downloaded => Stage::Ready,
            Some(_) => Stage::Available,
        };
    }

    fn look(&mut self) -> Order {
        self.stage = Stage::Looking;
        Order::Look
    }

    /// The newest release, if the look had an answer.
    pub fn learn(
        &mut self,
        found: Option<Option<(Release, Vec<String>)>>,
        now: SystemTime,
    ) -> Option<Order> {
        self.last_look = Some((now, if found.is_some() { EVERY } else { AGAIN }));
        if let Some(newest) = found {
            let newer = newest.filter(|(it, _)| Some(it.version) > self.version);
            let (newer, news) = newer.unzip();
            let news = news.unwrap_or_default();
            // The release may answer without its news, which are known already.
            if newer != self.newer || !news.is_empty() {
                self.news.of_newer = news;
            }
            self.newer = newer;
            self.rest();
        } else if self.newer.is_some() {
            self.rest();
        } else {
            self.stage = Stage::NotFound;
        }
        if self.is_open { self.tell() } else { None }
    }

    pub fn open(&mut self, now: SystemTime) -> Option<Order> {
        self.is_open = true;
        self.focus = Focus::Leaving;
        match self.stage {
            Stage::UpToDate | Stage::NotFound => Some(self.look()),
            _ if self.is_due(now) => Some(self.look()),
            _ => self.tell(),
        }
    }

    /// What stopped, or waits for the user, starts anew the next time. Only a
    /// download goes on.
    fn close(&mut self) {
        self.is_open = false;
        if matches!(
            self.stage,
            Stage::Barred | Stage::NotDownloaded | Stage::Installing | Stage::NotInstalled
        ) {
            self.rest();
        }
    }

    pub fn press(&mut self, button: Button) -> Option<Order> {
        match (button, self.focus()) {
            (Button::Down, focus) if focus != Focus::Switch && self.rest.below => self.steps += 1,
            (Button::Up, focus) if focus != Focus::Switch && self.rest.above => self.steps -= 1,
            (Button::Down, _) => self.focus = Focus::Switch,
            (Button::Up, Focus::Switch) | (Button::Left, Focus::Acting) => {
                self.focus = Focus::Leaving;
            }
            (Button::Right, Focus::Leaving) => self.focus = Focus::Acting,
            (Button::Confirm, focus) => return self.choose(focus),
            (Button::Back, _) => self.close(),
            _ => {}
        }
        None
    }

    pub fn choose(&mut self, part: Focus) -> Option<Order> {
        self.focus = part;
        match self.focus() {
            Focus::Switch => {
                self.choice.looks = !self.choice.looks;
                Some(Order::Keep)
            }
            Focus::Leaving => {
                self.close();
                None
            }
            Focus::Acting => self.go_on(),
        }
    }

    fn go_on(&mut self) -> Option<Order> {
        match self.stage {
            Stage::NotFound => Some(self.look()),
            Stage::Barred => Some(Order::Allow),
            Stage::Available | Stage::NotDownloaded | Stage::NotInstalled => self.download(),
            Stage::Downloading(_) => {
                self.stage = Stage::Available;
                Some(Order::Stop)
            }
            Stage::Ready => Some(self.install()),
            Stage::UpToDate | Stage::Looking | Stage::Installing => None,
        }
    }

    fn download(&mut self) -> Option<Order> {
        let newer = self.newer.clone()?;
        self.downloaded = None;
        self.stage = Stage::Downloading(0.0);
        Some(Order::Download(newer))
    }

    fn install(&mut self) -> Order {
        self.stage = Stage::Installing;
        Order::Install
    }

    /// The system does not let the application install.
    pub fn bar(&mut self) {
        self.stage = Stage::Barred;
    }

    /// The user may be letting the application install.
    pub fn is_barred(&self) -> bool {
        self.stage == Stage::Barred
    }

    /// The system lets it.
    pub fn allowed(&mut self) -> Option<Order> {
        if self.is_barred() {
            self.download()
        } else {
            None
        }
    }

    /// Whether the system may ask the user to confirm.
    pub fn awaits_question(&self) -> bool {
        self.stage == Stage::Installing
    }

    pub fn progress(&mut self, share: f32) -> Option<Order> {
        if let Stage::Downloading(there) = &mut self.stage {
            *there = share;
        }
        None
    }

    /// The download has ended, whole or not. The system only asks the user while
    /// they wait for it.
    pub fn downloaded(&mut self, is_whole: bool) -> Option<Order> {
        if is_whole {
            self.downloaded = self.newer.as_ref().map(|newer| newer.version);
            if self.is_open {
                return Some(self.install());
            }
            self.rest();
        } else {
            // The release may not be there any more.
            self.last_look = None;
            self.stage = Stage::NotDownloaded;
            if !self.is_open {
                self.rest();
            }
        }
        None
    }

    /// The system has not installed the update, as the user chose or not.
    pub fn not_installed(&mut self, is_chosen: bool) -> Option<Order> {
        if self.awaits_question() {
            if is_chosen {
                self.rest();
            } else {
                self.stage = Stage::NotInstalled;
                self.downloaded = None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use hearth_kit::releases::Release;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn page() -> Result<Page, Box<dyn std::error::Error>> {
        Ok(Page::new(
            Choice::default(),
            Some("0.1.2".parse()?),
            vec!["This.".to_owned()],
        ))
    }

    type Found = Option<(Release, Vec<String>)>;

    fn release(version: &str) -> Result<Found, Box<dyn std::error::Error>> {
        let release = Release::new(version.parse()?, String::new(), 1);
        Ok(Some((release, vec!["That.".to_owned()])))
    }

    /// The page of a newer version, open.
    fn offered() -> Result<Page, Box<dyn std::error::Error>> {
        let mut page = page()?;
        page.open(SystemTime::now());
        page.learn(Some(release("0.1.3")?), SystemTime::now());
        Ok(page)
    }

    #[test]
    fn it_looks_at_the_start_then_every_day() -> TestResult {
        let mut page = page()?;
        let start = SystemTime::now();
        assert_eq!(page.look_if_due(start), Some(Order::Look));
        assert_eq!(page.look_if_due(start), None, "it is looking");
        page.learn(None, start);
        assert_eq!(page.look_if_due(start + AGAIN / 2), None);
        assert_eq!(page.look_if_due(start + AGAIN), Some(Order::Look));
        page.learn(Some(release("0.1.2")?), start);
        assert_eq!(page.stage(), Stage::UpToDate);
        assert!(!page.has_news());
        assert_eq!(page.look_if_due(start + AGAIN), None);
        assert_eq!(page.look_if_due(start + EVERY), Some(Order::Look));
        Ok(())
    }

    #[test]
    fn the_switch_only_stops_what_nobody_asked_for() -> TestResult {
        let mut page = page()?;
        page.open(SystemTime::now());
        page.learn(Some(None), SystemTime::now());
        assert_eq!(page.press(Button::Down), None);
        assert_eq!(page.press(Button::Confirm), Some(Order::Keep));
        assert_eq!(page.look_if_due(SystemTime::now() + 2 * EVERY), None);
        page.press(Button::Back);
        assert!(!page.is_open());
        assert_eq!(page.open(SystemTime::now()), Some(Order::Look));
        Ok(())
    }

    #[test]
    fn a_version_is_told_once() -> TestResult {
        let mut page = page()?;
        page.learn(Some(release("0.1.3")?), SystemTime::now());
        assert!(page.has_news());
        assert_eq!(page.tell(), Some(Order::Keep));
        assert!(!page.has_news());
        let mut again = Page::new(page.choice.clone(), page.version, Vec::new());
        again.learn(Some(release("0.1.3")?), SystemTime::now());
        assert!(!again.has_news());
        again.learn(Some(release("0.1.4")?), SystemTime::now());
        assert!(again.has_news());
        again.open(SystemTime::now());
        assert!(!again.has_news());
        Ok(())
    }

    #[test]
    fn an_older_release_is_no_update() -> TestResult {
        let mut page = page()?;
        page.learn(Some(release("0.1.1")?), SystemTime::now());
        assert_eq!((page.stage(), page.newer()), (Stage::UpToDate, None));
        Ok(())
    }

    #[test]
    fn the_system_asks_only_while_the_page_is_open() -> TestResult {
        for is_open in [true, false] {
            let mut page = offered()?;
            page.download();
            page.progress(0.5);
            assert_eq!(page.stage(), Stage::Downloading(0.5));
            if !is_open {
                page.press(Button::Back);
            }
            let order = page.downloaded(true);
            assert_eq!(order, is_open.then_some(Order::Install));
            assert_eq!(page.stage() == Stage::Ready, !is_open);
        }
        Ok(())
    }

    #[test]
    fn what_stops_can_start_again() -> TestResult {
        let mut page = offered()?;
        page.download();
        assert_eq!(page.choose(Focus::Acting), Some(Order::Stop));
        assert_eq!(page.stage(), Stage::Available);
        page.download();
        page.downloaded(false);
        assert_eq!(page.stage(), Stage::NotDownloaded);
        assert!(page.last_look.is_none());
        assert!(matches!(
            page.choose(Focus::Acting),
            Some(Order::Download(_))
        ));
        page.downloaded(true);
        page.not_installed(true);
        assert_eq!(page.stage(), Stage::Ready);
        assert_eq!(page.choose(Focus::Acting), Some(Order::Install));
        page.not_installed(false);
        assert_eq!(page.stage(), Stage::NotInstalled);
        // The file may be the reason.
        assert!(matches!(
            page.choose(Focus::Acting),
            Some(Order::Download(_))
        ));
        Ok(())
    }

    #[test]
    fn a_page_that_closes_forgets_what_failed() -> TestResult {
        let failures: [fn(&mut Page); 3] = [
            Page::bar,
            |page| page.stage = Stage::NotDownloaded,
            |page| page.stage = Stage::NotInstalled,
        ];
        for fail in failures {
            let mut page = offered()?;
            fail(&mut page);
            page.press(Button::Back);
            assert_eq!(page.stage(), Stage::Available);
            let later = SystemTime::now() + 2 * EVERY;
            assert_eq!(page.look_if_due(later), Some(Order::Look));
        }
        Ok(())
    }

    #[test]
    fn a_file_waits_until_a_newer_version_comes() -> TestResult {
        let mut page = offered()?;
        page.download();
        page.downloaded(true);
        assert!(page.awaits_question());
        page.press(Button::Back);
        assert!(!page.awaits_question());
        assert_eq!(page.stage(), Stage::Ready);
        page.learn(Some(release("0.1.3")?), SystemTime::now());
        assert_eq!(page.stage(), Stage::Ready);
        page.learn(Some(release("0.1.4")?), SystemTime::now());
        assert_eq!(page.stage(), Stage::Available);
        Ok(())
    }

    #[test]
    fn a_clock_that_goes_back_does_not_put_the_look_off() -> TestResult {
        let mut page = page()?;
        let now = SystemTime::now();
        page.learn(Some(None), now + 100 * EVERY);
        assert_eq!(page.look_if_due(now), Some(Order::Look));
        Ok(())
    }

    #[test]
    fn the_download_starts_once_the_system_lets_it() -> TestResult {
        let mut page = offered()?;
        page.download();
        page.bar();
        assert_eq!(page.choose(Focus::Acting), Some(Order::Allow));
        assert!(matches!(page.allowed(), Some(Order::Download(_))));
        assert_eq!(page.allowed(), None);
        Ok(())
    }

    #[test]
    fn the_focus_leaves_a_button_that_goes() -> TestResult {
        let mut page = page()?;
        page.open(SystemTime::now());
        page.learn(None, SystemTime::now());
        page.press(Button::Right);
        assert_eq!(page.focus(), Focus::Acting);
        assert_eq!(page.press(Button::Confirm), Some(Order::Look));
        assert_eq!(page.focus(), Focus::Leaving);
        page.press(Button::Confirm);
        assert!(!page.is_open());
        Ok(())
    }

    #[test]
    fn the_page_tells_what_is_new_in_the_version_it_is_about() -> TestResult {
        let mut page = page()?;
        assert_eq!(page.news(), ["This."]);
        page.open(SystemTime::now());
        assert!(page.news().is_empty(), "while it looks");
        page.learn(None, SystemTime::now());
        assert_eq!(page.news(), ["This."], "without a network");
        page.learn(Some(release("0.1.3")?), SystemTime::now());
        assert_eq!(page.news(), ["That."]);
        let newer = page.newer().cloned().ok_or("no newer version")?;
        page.learn(Some(Some((newer, Vec::new()))), SystemTime::now());
        assert_eq!(page.news(), ["That."], "although they did not come again");
        page.learn(Some(release("0.1.2")?), SystemTime::now());
        assert_eq!(page.news(), ["This."]);
        Ok(())
    }

    #[test]
    fn long_news_are_read_to_their_end_before_the_focus_goes_down() -> TestResult {
        let mut page = offered()?;
        page.place(Rest {
            above: false,
            below: true,
        });
        page.press(Button::Down);
        assert_eq!((page.steps(), page.focus()), (1, Focus::Leaving));
        page.place(Rest {
            above: true,
            below: false,
        });
        page.press(Button::Down);
        assert_eq!((page.steps(), page.focus()), (1, Focus::Switch));
        page.press(Button::Up);
        assert_eq!((page.steps(), page.focus()), (1, Focus::Leaving));
        page.press(Button::Up);
        assert_eq!((page.steps(), page.focus()), (0, Focus::Leaving));
        Ok(())
    }
}
