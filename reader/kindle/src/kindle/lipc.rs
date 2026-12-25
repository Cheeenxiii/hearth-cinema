//! The service through which the programs of a Kindle talk to each other, by the
//! commands that come with its system.

use std::io::{self, BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

use tracing::warn;

use crate::device::Event;

#[derive(Debug, Clone, Copy)]
pub struct Property {
    of: &'static str,
    name: &'static str,
}

impl Property {
    pub const fn new(of: &'static str, name: &'static str) -> Self {
        Self { of, name }
    }

    /// `None` when the system does not tell.
    pub fn text(self) -> Option<String> {
        let told = Command::new("lipc-get-prop")
            .args([self.of, self.name])
            .stderr(Stdio::null())
            .output();
        match told {
            Ok(told) if told.status.success() => {
                let text = String::from_utf8(told.stdout).ok()?;
                Some(text.trim().to_owned())
            }
            Ok(_) => None,
            Err(error) => {
                warn!(%error, name = self.name, "the system cannot be asked");
                None
            }
        }
    }

    pub fn number(self) -> Option<i32> {
        self.text()?.parse().ok()
    }

    pub fn set(self, value: i32) {
        let set = Command::new("lipc-set-prop")
            .args(["-i", self.of, self.name, &value.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match set {
            Ok(status) if status.success() => {}
            Ok(status) => warn!(%status, name = self.name, "the system refused a change"),
            Err(error) => warn!(%error, name = self.name, "the system cannot be told"),
        }
    }
}

/// Tells what happens until it is dropped.
pub struct Watch(Child);

impl Drop for Watch {
    fn drop(&mut self) {
        if let Err(error) = self.0.kill().and_then(|()| self.0.wait()) {
            warn!(%error, "a watch on the system did not end");
        }
    }
}

/// Has these events of a service told, on a thread of its own.
pub fn watch(
    service: &'static str,
    events: &'static str,
    tell: Sender<Event>,
    meaning: impl Fn(&str) -> Event + Send + 'static,
) -> io::Result<Watch> {
    // Without an end of its own: it gives each event as it comes.
    let mut watch = Command::new("lipc-wait-event")
        .args(["-m", "-s", "0", service, events])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let told = watch.stdout.take();
    let watch = Watch(watch);
    let told = told.ok_or(io::ErrorKind::BrokenPipe)?;
    thread::Builder::new()
        .name("system".to_owned())
        .spawn(move || {
            for line in BufReader::new(told).lines().map_while(Result::ok) {
                // Its name, then what it is about.
                let name = line.split_whitespace().next().unwrap_or_default();
                if tell.send(meaning(name)).is_err() {
                    return;
                }
            }
        })?;
    Ok(watch)
}
