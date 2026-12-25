//! Finds and links a server as the listener does.

use hearth_kit::http;
use hearth_music::server::Error;
use hearth_music::server::account::{Account, Found, Password, find, sign_in};
use serde_json::{Value, json};

use crate::Outcome;
use crate::server::{Answer, Request, serve};

/// The answers of Navidrome 0.66, where every page that it does not know is its
/// front page.
fn navidrome(request: &Request) -> Answer {
    let lets_in = request.query.contains("u=Ada&t=");
    let error = json!({ "code": if lets_in { 40 } else { 10 }, "message": "No" });
    let told = json!({ "status": "failed", "type": "navidrome", "error": error });
    match request.path.as_str() {
        "/rest/ping" => (200, json!({ "subsonic-response": told })),
        _ => (200, json!("<html>")),
    }
}

fn jellyfin(request: &Request) -> Answer {
    match request.path.as_str() {
        "/System/Info/Public" => (
            200,
            json!({ "ProductName": "Jellyfin Server", "StartupWizardCompleted": true }),
        ),
        "/Users/AuthenticateByName" => (
            200,
            json!({ "AccessToken": "key", "User": { "Id": "ada" } }),
        ),
        _ => (404, Value::Null),
    }
}

#[test]
fn a_server_is_found_whatever_its_kind() -> Outcome {
    let subsonic = serve(navidrome)?;
    match find(&format!("{subsonic}/"))? {
        Found::Subsonic(found) => {
            assert_eq!((found.address, &*found.name), (subsonic, "Navidrome"));
        }
        Found::Jellyfin(_) => panic!("it is another server"),
    }
    let found = find(&serve(jellyfin)?)?;
    assert!(matches!(&found, Found::Jellyfin(_)));
    assert_eq!(found.name(), "Jellyfin");
    let another = find(&serve(|_| (200, json!({ "status": "ok" })))?);
    assert!(matches!(another, Err(http::Error::AnotherServer)));
    Ok(())
}

#[test]
fn what_lets_the_listener_in_is_kept_and_never_shown() -> Outcome {
    let found = find(&serve(jellyfin)?)?;
    let account = sign_in(&found, "Ada", &Password("secret".to_owned()))?;
    let kept: Account = serde_json::from_str(&serde_json::to_string(&account)?)?;
    assert_eq!(kept, account);
    assert!(!format!("{account:?}").contains("key"));
    Ok(())
}

#[test]
fn a_wrong_password_is_refused() -> Outcome {
    let found = find(&serve(navidrome)?)?;
    let refused = sign_in(&found, "Ada", &Password("wrong".to_owned()));
    assert!(matches!(refused, Err(Error::Http(http::Error::Refused))));
    Ok(())
}
