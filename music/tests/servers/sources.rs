//! Follows the drives and the server together.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hearth_music::device::{self, Device};
use hearth_music::downloads::Copies;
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
        let (name, content) = match &*request.path {
            "/rest/getStarred2" => ("starred2", json!({})),
            "/rest/getPlaylists" => (
                "playlists",
                json!({ "playlist": [{ "id": "night", "name": "Night" }] }),
            ),
            "/rest/getPlaylist" if song == "listed" => (
                "playlist",
                json!({ "entry": [{ "id": song, "title": song }] }),
            ),
            "/rest/getPlaylist" => ("playlist", json!({})),
            _ => ("searchResult3", json!({ "song": songs })),
        };
        (200, told("ok", name, content))
    })?;
    Ok(sign_in(
        &find(&address)?,
        "Ada",
        &Password("secret".to_owned()),
    )?)
}

fn open(account: Option<Account>) -> std::io::Result<(Sources, Receiver<Told>)> {
    open_in(Place::Directories(Vec::new()), account)
}

fn open_in(place: Place, account: Option<Account>) -> std::io::Result<(Sources, Receiver<Told>)> {
    let (tell, news) = mpsc::channel();
    let tell = Mutex::new(tell);
    let tell = move |told| {
        let tell = tell.lock().unwrap_or_else(PoisonError::into_inner);
        // The test may have ended.
        let _ = tell.send(told);
    };
    let sources = Sources::open(
        place,
        account,
        Vec::new(),
        Vec::new(),
        Copies::default(),
        SHORTLY,
        Arc::new(tell),
    )?;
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
            Told::Records { .. } | Told::Drives { .. } | Told::Device { .. } => {}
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
fn the_songs_of_the_device_come_once_its_owner_agrees() -> Outcome {
    static IS_GIVEN: AtomicBool = AtomicBool::new(false);
    const SONG: &str = r#"[{ "_data": "/storage/emulated/0/Music/x.mp3", "title": "Low" }]"#;
    let device = Device {
        read: || IS_GIVEN.load(Ordering::SeqCst).then(|| SONG.to_owned()),
        cover: |_, _| None,
        ask: || {},
    };
    let (_sources, news) = open_in(Place::Drives(Some(device)), None)?;
    until(&news, &[])?;
    IS_GIVEN.store(true, Ordering::SeqCst);
    device::tell_change();
    loop {
        if let Told::Records { records, .. } = news.recv_timeout(PATIENCE)? {
            let titles: Vec<_> = records
                .all()
                .iter()
                .map(|it| it.song().title.clone())
                .collect();
            if titles == ["Low"] {
                return Ok(());
            }
        }
    }
}

#[test]
fn the_playlists_come_after_the_songs() -> Outcome {
    let (_sources, news) = open(Some(account("listed", |_| None)?))?;
    until(&news, &["listed"])?;
    let Told::Records { records, .. } = news.recv_timeout(PATIENCE)? else {
        return Err("no playlists".into());
    };
    let titles = records.playlists().iter().map(|it| it.title.as_deref());
    assert_eq!(titles.collect::<Vec<_>>(), [Some("Night")]);
    Ok(())
}

#[test]
fn the_list_has_what_the_server_is_still_to_be_told() -> Outcome {
    let (sources, news) = open(None)?;
    until(&news, &[])?;
    let listed = vec![("listed".to_owned(), true)];
    sources.link(Some(account("listed", |_| None)?), listed)?;
    until(&news, &["listed"])?;
    let titles = || match news.recv_timeout(PATIENCE) {
        Ok(Told::Records { records, .. }) => {
            let playlists = records.playlists().iter();
            Some(playlists.map(|it| it.title.clone()).collect::<Vec<_>>())
        }
        _ => None,
    };
    let night = Some("Night".to_owned());
    assert_eq!(titles(), Some(vec![None, night.clone()]));
    sources.put_in_list(vec!["listed".to_owned()], false);
    assert_eq!(titles(), Some(vec![night.clone()]));
    // What is kept here is in the same list.
    sources.show_list(vec!["listed".to_owned()]);
    assert_eq!(titles(), Some(vec![None, night]));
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
    sources.link(Some(account("new", |_| None)?), Vec::new())?;
    until(&news, &["new"])?;
    drop(go_on);
    assert!(news.recv_timeout(10 * SHORTLY).is_err());
    sources.link(None, Vec::new())?;
    until(&news, &[])?;
    Ok(())
}
