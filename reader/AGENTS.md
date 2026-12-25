# AGENTS.md

Working rules for Hearth Reader, besides those [of the repository](../AGENTS.md).

- A controller alone is enough for everything, and so is a finger. No gesture on a page closes the book, and leaving the application is always asked twice.
- What the screens show and do is decided in `src/state.rs`, and how a book is read in `src/reading.rs`, or `src/novel/reading.rs` for a novel, without Qt, files or servers. The QML only draws it.
- A server or a drive is a `Shelf` (`src/shelf.rs`). Nothing else depends on the kind of a server, and a reader only meets its name where they link it.
- Books are never written to.

## Verification

As in the [rules of the repository](../AGENTS.md). To read from a real Komga, Kavita and Jellyfin, with Docker:

```sh
reader/tests/servers/start.py /tmp/comics
HEARTH_READER_SERVERS="localhost:25600 localhost:5000 localhost:8096" cargo test -p hearth-reader --test servers a_reader_reads_from_each_server -- --ignored
```
