//! Signs in to a server that gives the answers of Jellyfin 12.4, cut down to
//! the fields that are read.

mod server;

use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use hearth_kit::jellyfin::{Application, Error, Server, Session, Trial};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::{ServerConfig, ServerConnection};
use serde_json::{Value, json};
use server::{Answer, Request, give, serve};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const APPLICATION: Application = Application {
    name: "Test",
    version: "1",
};

fn session() -> serde_json::Result<Session> {
    serde_json::from_value(json!({ "viewer": "sam", "token": "secret" }))
}

fn sign_in(request: &Request) -> Answer {
    let signed_in = json!({ "AccessToken": "secret", "User": { "Id": "sam" } });
    match request.path.as_str() {
        "/Users/AuthenticateByName"
            if request.body == json!({ "Username": "Sam", "Pw": "right" }) =>
        {
            (200, signed_in)
        }
        "/QuickConnect/Initiate" => (200, json!({ "Code": "123456", "Secret": "typed" })),
        "/QuickConnect/Connect" => (
            200,
            json!({ "Authenticated": request.query == "secret=typed" }),
        ),
        "/Users/AuthenticateWithQuickConnect" if request.body == json!({ "Secret": "typed" }) => {
            (200, signed_in)
        }
        _ => (401, Value::Null),
    }
}

#[test]
fn a_viewer_signs_in_with_a_password_or_a_code() -> TestResult {
    let server = Server::new(APPLICATION, &serve(sign_in)?, "device");
    assert!(server.sign_in("Sam", "right")? == session()?);
    assert!(matches!(
        server.sign_in("Sam", "wrong"),
        Err(Error::Refused)
    ));
    let code = server.new_code()?;
    assert_eq!(code.code, "123456");
    assert!(
        matches!(server.sign_in_with(&code)?, Trial::SignedIn(signed_in) if signed_in == session()?)
    );
    Ok(())
}

#[test]
fn the_server_is_told_which_application_asks() -> TestResult {
    let address = serve(|request| {
        let told = &request.authorization;
        let is_told = told.contains(r#"Client="Test""#) && told.contains(r#"Version="1""#);
        (if is_told { 200 } else { 400 }, json!([]))
    })?;
    assert!(
        Server::new(APPLICATION, &address, "device")
            .accounts()?
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_closed_account_is_not_a_wrong_password() -> TestResult {
    let server = Server::new(APPLICATION, &serve(|_| (403, Value::Null))?, "device");
    assert!(matches!(
        server.sign_in("Sam", "right"),
        Err(Error::Forbidden)
    ));
    Ok(())
}

#[test]
fn an_answer_cut_short_is_a_lost_connection() -> TestResult {
    let plain = b"\r\n[";
    let compressed = b"Content-Encoding: gzip\r\n\r\n\x1f\x8b\x08\0\0\0\0\0\0\x03\x8b";
    for rest in [&plain[..], compressed] {
        let answer = [b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n", rest].concat();
        let server = Server::new(APPLICATION, &give(answer)?, "device");
        assert!(matches!(server.accounts(), Err(Error::Unreachable(_))));
    }
    Ok(())
}

#[test]
fn a_certificate_that_nobody_signed_is_not_trusted() -> TestResult {
    let name = "localhost";
    let own = rcgen::generate_simple_self_signed([name.to_owned()])?;
    let key = PrivatePkcs8KeyDer::from(own.signing_key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![own.cert.der().clone()], key.into())?;
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    thread::spawn(move || -> Result<(), rustls::Error> {
        for mut stream in listener.incoming().flatten() {
            let mut connection = ServerConnection::new(Arc::clone(&config))?;
            // It fails, as the client leaves.
            let _ = connection.complete_io(&mut stream);
        }
        Ok(())
    });
    assert!(matches!(
        Server::at(APPLICATION, &format!("{name}:{port}"), "device"),
        Err(Error::Untrusted(_))
    ));
    Ok(())
}

#[test]
fn a_code_waits_until_it_expires() -> TestResult {
    for (status, expired) in [(200, false), (404, true)] {
        let address = serve(move |request| match request.path.as_str() {
            "/QuickConnect/Initiate" => (200, json!({ "Code": "123456", "Secret": "waiting" })),
            _ => (status, json!({ "Authenticated": false })),
        })?;
        let server = Server::new(APPLICATION, &address, "device");
        match server.sign_in_with(&server.new_code()?)? {
            Trial::Waiting => assert!(!expired),
            Trial::Expired => assert!(expired),
            Trial::SignedIn(_) => panic!("nobody typed the code"),
        }
    }
    Ok(())
}

#[test]
fn a_server_is_known_by_the_address_it_sends_to() -> TestResult {
    // The server's own redirections, then that of a proxy.
    for sends_to in ["/tv/web/", "/tv/api-docs/swagger", "/tv/System/Info/Public"] {
        let address = serve(move |request| match request.path.as_str() {
            "/System/Info/Public" => (302, json!(sends_to)),
            "/tv/api-docs/swagger" => (301, json!("/tv/api-docs/swagger/index.html")),
            "/tv/System/Info/Public" => (
                200,
                json!({
                    "ProductName": "Jellyfin Server",
                    "StartupWizardCompleted": true,
                }),
            ),
            _ => (200, json!("A page")),
        })?;
        let server = Server::at(APPLICATION, &address, "device")?;
        assert_eq!(server.address(), format!("{address}/tv"));
    }
    Ok(())
}

#[test]
fn a_server_that_starts_is_not_another_one() -> TestResult {
    let late = json!({ "ProductName": "Jellyfin Server", "StartupWizardCompleted": false });
    let starting = [502, 503, 504].map(|status| (status, Value::Null));
    for (status, answer) in starting.into_iter().chain([(200, late)]) {
        let address = serve(move |_| (status, answer.clone()))?;
        assert!(matches!(
            Server::at(APPLICATION, &address, "device"),
            Err(Error::Starting)
        ));
    }
    Ok(())
}

#[test]
fn another_server_is_told_from_no_server() -> TestResult {
    let other = serve(|_| (200, json!("Welcome")))?;
    assert!(matches!(
        Server::at(APPLICATION, &other, "device"),
        Err(Error::AnotherServer)
    ));
    let closed = TcpListener::bind("127.0.0.1:0")?.local_addr()?;
    assert!(matches!(
        Server::at(APPLICATION, &closed.to_string(), "device"),
        Err(Error::Unreachable(_))
    ));
    Ok(())
}
