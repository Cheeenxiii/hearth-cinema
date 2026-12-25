//! Reads servers that give the answers of real ones, cut down to the fields that
//! are read.

mod account;
mod jellyfin;
#[path = "../../../kit/tests/server/mod.rs"]
mod server;
mod sources;
mod subsonic;

type Outcome = Result<(), Box<dyn std::error::Error>>;

const PICTURE: &[u8] = b"\xff\xd8 a picture";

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
