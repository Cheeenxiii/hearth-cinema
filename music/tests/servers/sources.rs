//! Follows the drives and the server together.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hearth_music::linking::Trouble;
use hearth_music::server::account::{Account, Password, find, sign_in};
use hearth_music::sources::{Place, Sources, Told};
use serde_json::{Value, json};

use crate::Outcome;
use crate::server::{Request, serve};

const PATIENCE: Duration = Duration::from_secs(10);
const SHORTLY: Duration = Duration::from_millis(20);

fn told(status: &str, name: &str, content: Value) -> Value {
    json!({ "subsonic-response": { "status": status, "type": "navidrome", name: content } })
}

/// A server that gives this song, unless `code` tells that it fails.
fn account(
    song: &'static str,
    code: impl Fn(&Request) -> Option<u32> + Send + 'static,
) -> Result<Account, Box<dyn std::error::Error>> {
    let address = serve(move |request| {
        let is_listing = request.path == "/rest/search3";
        if is_listing && let Some(code) = code(request) {
            let error = json!({ "code": code, "message": "No" });
            return (200, told("failed", "error", error));
        }
        let songs = if is_listing && request.query.contains("songOffset=0") {
            json!([{ "id": song, "title": song }])
        } else {
            json!([])
        };
        (200, told("ok", "searchResult3", json!({ "song": songs })))
    })?;
    Ok(sign_in(
        &find(&address)?,
        "Ada",
        &Password("secret".to_owned()),
    )?)
}

fn open(account: Option<Account>) -> std::io::Result<(Sources, Receiver<Told>)> {
    let (tell, news) = mpsc::channel();
    let tell = Mutex::new(tell);
    let tell = move |told| {
        let tell = tell.lock().unwrap_or_else(PoisonError::into_inner);
        // The test may have ended.
        let _ = tell.send(told);
    };
    let nowhere = Place::Directories(Vec::new());
    let sources = Sources::open(nowhere, account, SHORTLY, Arc::new(tell))?;
    Ok((sources, news))
}

/// Waits for these songs, once nothing else is awaited. Gives the troubles that were
/// told before.
fn until(news: &Receiver<Told>, songs: &[&str]) -> Result<Vec<Trouble>, mpsc::RecvTimeoutError> {
    let mut troubles = Vec::new();
    loop {
        match news.recv_timeout(PATIENCE)? {
            Told::Server(trouble) => troubles.extend(trouble),
            Told::Records {
                records,
                awaits_server: false,
            } => {
                let all = records.all();
                if all
                    .iter()
                    .map(|it| &*it.song().id)
                    .eq(songs.iter().copied())
                {
                    return Ok(troubles);
                }
            }
            Told::Records { .. } => {}
        }
    }
}

#[test]
fn a_server_that_failed_is_asked_again() -> Outcome {
    let asked = AtomicU32::new(0);
    let fails_once = move |_: &Request| (asked.fetch_add(1, Ordering::Relaxed) == 0).then_some(0);
    let (_sources, news) = open(Some(account("low", fails_once)?))?;
    assert_eq!(until(&news, &["low"])?, [Trouble::Failed]);
    Ok(())
}

#[test]
fn a_server_that_refuses_the_listener_is_left_alone() -> Outcome {
    let asked = Arc::new(AtomicU32::new(0));
    let count = Arc::clone(&asked);
    let refuses = move |_: &Request| {
        count.fetch_add(1, Ordering::Relaxed);
        Some(40)
    };
    let (_sources, news) = open(Some(account("low", refuses)?))?;
    assert_eq!(until(&news, &[])?, [Trouble::Refused]);
    assert!(news.recv_timeout(10 * SHORTLY).is_err());
    assert_eq!(asked.load(Ordering::Relaxed), 1);
    Ok(())
}

#[test]
fn a_server_that_is_stuck_does_not_delay_the_next() -> Outcome {
    let (go_on, stuck) = mpsc::channel::<()>();
    let (reach, reached) = mpsc::channel();
    let waits = move |_: &Request| {
        let _ = reach.send(());
        // Until the end of the test.
        let _ = stuck.recv();
        None
    };
    let (sources, news) = open(Some(account("old", waits)?))?;
    reached.recv_timeout(PATIENCE)?;
    sources.link(Some(account("new", |_| None)?))?;
    until(&news, &["new"])?;
    drop(go_on);
    assert!(news.recv_timeout(10 * SHORTLY).is_err());
    sources.link(None)?;
    until(&news, &[])?;
    Ok(())
}
