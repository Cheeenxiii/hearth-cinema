//! What the page of the updates shows, and what its buttons do.

use std::time::{Duration, Instant};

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

#[derive(Debug, Default)]
pub struct Page {
    pub choice: Choice,
    /// The version that runs.
    version: Option<Version>,
    is_open: bool,
    stage: Stage,
    focus: Focus,
    newer: Option<Release>,
    next_look: Option<Instant>,
}

impl Page {
    pub fn new(choice: Choice, version: Option<Version>) -> Self {
        Self {
            choice,
            version,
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

    pub fn look_if_due(&mut self, now: Instant) -> Option<Order> {
        let is_due = self.next_look.is_none_or(|next| next <= now);
        let is_free = matches!(
            self.stage,
            Stage::UpToDate | Stage::NotFound | Stage::Available
        );
        (self.choice.looks && is_due && is_free).then(|| self.look())
    }

    fn look(&mut self) -> Order {
        self.stage = Stage::Looking;
        Order::Look
    }

    /// The newest release, if the look had an answer.
    pub fn learn(&mut self, found: Option<Option<Release>>, now: Instant) -> Option<Order> {
        self.next_look = Some(now + if found.is_some() { EVERY } else { AGAIN });
        if let Some(newest) = found {
            self.newer = newest.filter(|it| Some(it.version) > self.version);
            self.stage = Stage::UpToDate;
        } else {
            self.stage = Stage::NotFound;
        }
        if self.newer.is_some() {
            self.stage = Stage::Available;
        }
        if self.is_open { self.tell() } else { None }
    }

    pub fn open(&mut self) -> Option<Order> {
        self.is_open = true;
        self.focus = Focus::Leaving;
        match self.stage {
            Stage::UpToDate | Stage::NotFound => Some(self.look()),
            _ => self.tell(),
        }
    }

    pub fn press(&mut self, button: Button) -> Option<Order> {
        match (button, self.focus()) {
            (Button::Down, _) => self.focus = Focus::Switch,
            (Button::Up, Focus::Switch) | (Button::Left, Focus::Acting) => {
                self.focus = Focus::Leaving;
            }
            (Button::Right, Focus::Leaving) => self.focus = Focus::Acting,
            (Button::Confirm, focus) => return self.choose(focus),
            (Button::Back, _) => self.is_open = false,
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
                self.is_open = false;
                None
            }
            Focus::Acting => self.go_on(),
        }
    }

    fn go_on(&mut self) -> Option<Order> {
        match self.stage {
            Stage::NotFound => Some(self.look()),
            Stage::Barred => Some(Order::Allow),
            Stage::Available | Stage::NotDownloaded => self.download(),
            Stage::Downloading(_) => {
                self.stage = Stage::Available;
                Some(Order::Stop)
            }
            Stage::Ready | Stage::NotInstalled => Some(self.install()),
            Stage::UpToDate | Stage::Looking | Stage::Installing => None,
        }
    }

    fn download(&mut self) -> Option<Order> {
        let newer = self.newer.clone()?;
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

    /// The system lets it.
    pub fn allowed(&mut self) -> Option<Order> {
        if self.stage == Stage::Barred && self.is_open {
            self.download()
        } else {
            None
        }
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
        if !matches!(self.stage, Stage::Downloading(_)) {
            return None;
        }
        if is_whole && self.is_open {
            return Some(self.install());
        }
        self.stage = if is_whole {
            Stage::Ready
        } else {
            Stage::NotDownloaded
        };
        None
    }

    /// The system has not installed the update, as the user chose or not.
    pub fn not_installed(&mut self, is_chosen: bool) -> Option<Order> {
        self.stage = if is_chosen {
            Stage::Ready
        } else {
            Stage::NotInstalled
        };
        None
    }
}

#[cfg(test)]
mod tests {
    use hearth_kit::releases::Release;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn page() -> Result<Page, Box<dyn std::error::Error>> {
        Ok(Page::new(Choice::default(), Some("0.1.2".parse()?)))
    }

    fn release(version: &str) -> Result<Option<Release>, Box<dyn std::error::Error>> {
        Ok(Some(Release::new(version.parse()?, String::new(), 1)))
    }

    /// The page of a newer version, open.
    fn offered() -> Result<Page, Box<dyn std::error::Error>> {
        let mut page = page()?;
        page.open();
        page.learn(Some(release("0.1.3")?), Instant::now());
        Ok(page)
    }

    #[test]
    fn it_looks_at_the_start_then_every_day() -> TestResult {
        let mut page = page()?;
        let start = Instant::now();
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
        page.open();
        page.learn(Some(None), Instant::now());
        assert_eq!(page.press(Button::Down), None);
        assert_eq!(page.press(Button::Confirm), Some(Order::Keep));
        assert_eq!(page.look_if_due(Instant::now() + 2 * EVERY), None);
        page.press(Button::Back);
        assert!(!page.is_open());
        assert_eq!(page.open(), Some(Order::Look));
        Ok(())
    }

    #[test]
    fn a_version_is_told_once() -> TestResult {
        let mut page = page()?;
        page.learn(Some(release("0.1.3")?), Instant::now());
        assert!(page.has_news());
        assert_eq!(page.tell(), Some(Order::Keep));
        assert!(!page.has_news());
        let mut again = Page::new(page.choice.clone(), page.version);
        again.learn(Some(release("0.1.3")?), Instant::now());
        assert!(!again.has_news());
        again.learn(Some(release("0.1.4")?), Instant::now());
        assert!(again.has_news());
        again.open();
        assert!(!again.has_news());
        Ok(())
    }

    #[test]
    fn an_older_release_is_no_update() -> TestResult {
        let mut page = page()?;
        page.learn(Some(release("0.1.1")?), Instant::now());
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
        assert_eq!(page.choose(Focus::Acting), Some(Order::Install));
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
        page.open();
        page.learn(None, Instant::now());
        page.press(Button::Right);
        assert_eq!(page.focus(), Focus::Acting);
        assert_eq!(page.press(Button::Confirm), Some(Order::Look));
        assert_eq!(page.focus(), Focus::Leaving);
        page.press(Button::Confirm);
        assert!(!page.is_open());
        Ok(())
    }
}
