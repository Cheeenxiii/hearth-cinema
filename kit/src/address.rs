//! From an address as someone types it, `192.168.1.5` or `media.example.org`, to a
//! server.

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::http::{Error, Result};

/// The first success, or else the error that says the most. Something else may
/// answer at one address while the server is at the next.
pub fn first<T>(attempts: impl Iterator<Item = Result<T>>) -> Result<T> {
    let mut most_telling = Error::AnotherServer;
    let mut told = 0;
    for attempt in attempts {
        let error = match attempt {
            Ok(found) => return Ok(found),
            Err(error @ (Error::Starting | Error::Untrusted(_))) => (3, error),
            Err(error @ Error::Unreachable(_)) => (1, error),
            // It answered, which says more than silence.
            Err(_) => (2, Error::AnotherServer),
        };
        if error.0 > told {
            (told, most_telling) = error;
        }
    }
    Err(most_telling)
}

/// The addresses that a typed one can stand for, the likeliest first. A server of
/// this kind that was given no port has the usual one.
pub fn addresses(typed: &str, usual_port: u16) -> Vec<String> {
    let typed = typed.trim().trim_end_matches('/');
    if typed.contains("://") {
        return vec![typed.to_owned()];
    }
    let (host, path) = typed.split_at(typed.find('/').unwrap_or(typed.len()));
    let host = match host.parse::<Ipv6Addr>() {
        Ok(address) => format!("[{address}]"),
        Err(_) => host.to_owned(),
    };
    let plain = format!("http://{host}{path}");
    let secure = format!("https://{host}{path}");
    let has_port = host
        .rsplit_once(':')
        .is_some_and(|(_, port)| port.parse::<u16>().is_ok());
    if has_port {
        return vec![plain, secure];
    }
    let usual = format!("http://{host}:{usual_port}{path}");
    let is_name = host.contains('.') && host.parse::<Ipv4Addr>().is_err();
    if is_name {
        vec![secure, usual, plain]
    } else {
        vec![usual, secure, plain]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_answers_beside_the_server_does_not_hide_it() {
        let untrusted = || Err(Error::Untrusted(ureq::Error::ConnectionFailed));
        let silent = || Err(Error::Unreachable(ureq::Error::ConnectionFailed));
        let at = |attempts: Vec<Result<u16>>| first(attempts.into_iter());

        assert!(matches!(at(vec![untrusted(), Ok(8096)]), Ok(8096)));
        assert!(matches!(at(vec![Err(Error::Starting), Ok(8096)]), Ok(8096)));
        assert!(matches!(
            at(vec![silent(), untrusted(), Err(Error::AnotherServer)]),
            Err(Error::Untrusted(_))
        ));
        assert!(matches!(
            at(vec![Err(Error::Refused), silent()]),
            Err(Error::AnotherServer)
        ));
        assert!(matches!(
            at(vec![silent(), silent()]),
            Err(Error::Unreachable(_))
        ));
    }

    #[test]
    fn a_typed_address_is_completed() {
        for (typed, expected) in [
            (
                "192.168.1.5",
                &[
                    "http://192.168.1.5:8096",
                    "https://192.168.1.5",
                    "http://192.168.1.5",
                ][..],
            ),
            (
                "media.example.org/tv/",
                &[
                    "https://media.example.org/tv",
                    "http://media.example.org:8096/tv",
                    "http://media.example.org/tv",
                ],
            ),
            ("nas:80", &["http://nas:80", "https://nas:80"]),
            (
                "fe80::1",
                &[
                    "http://[fe80::1]:8096",
                    "https://[fe80::1]",
                    "http://[fe80::1]",
                ],
            ),
            (
                "[fe80::1]:80",
                &["http://[fe80::1]:80", "https://[fe80::1]:80"],
            ),
            (
                " https://media.example.org ",
                &["https://media.example.org"],
            ),
        ] {
            assert_eq!(addresses(typed, 8096), expected, "{typed}");
        }
    }
}
