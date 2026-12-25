//! hearth-reader: comics, manga, webtoons and novels on a television, with a
//! controller.

pub mod app;
pub mod bridge;
pub mod table;

#[cfg(test)]
mod tests {
    #[test]
    fn the_servers_are_told_the_version_of_the_application() {
        assert_eq!(hearth_reader_core::VERSION, env!("CARGO_PKG_VERSION"));
    }
}
