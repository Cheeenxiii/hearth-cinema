//! Reads servers that give the answers of real ones, cut down to the fields that
//! are read.

mod account;
mod jellyfin;
#[path = "../../../kit/tests/server/mod.rs"]
mod server;
mod sources;
mod subsonic;

use std::io::Read;

use hearth_music::server::Server;

type Outcome = Result<(), Box<dyn std::error::Error>>;

const PICTURE: &[u8] = b"\xff\xd8 a picture";

/// The answer that a part of a song is, whatever is asked.
fn part() -> std::io::Result<String> {
    let answer = "HTTP/1.1 206 \r\nContent-Type: audio/flac\r\nContent-Length: 4\r\n\
        Content-Range: bytes 3-6/9\r\nLast-Modified: Monday\r\n\r\ntide";
    server::give(answer.into())
}

/// Reads that part.
fn check_part(server: &dyn Server) -> Outcome {
    let mut part = server.part("song1", 3, 4, Some("Monday"))?;
    assert_eq!((part.start, part.size), (3, 9));
    assert_eq!(part.version.as_deref(), Some("Monday"));
    let mut content = String::new();
    part.content.read_to_string(&mut content)?;
    assert_eq!(content, "tide");
    Ok(())
}

/// The answer that a picture is, whatever is asked.
fn picture() -> std::io::Result<String> {
    let mut answer = format!(
        "HTTP/1.1 200 \r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
        PICTURE.len()
    )
    .into_bytes();
    answer.extend(PICTURE);
    server::give(answer)
}
