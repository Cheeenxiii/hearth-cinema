//! The Phosphor icons of the interface: those of Hearth, and those that its
//! applications add.

use hearth_design::icons;

/// The side of the square that the path data is drawn in.
pub const VIEW: f32 = icons::VIEW_BOX_SIZE as f32;

const BOOK_OPEN: &str = include_str!("../../../kit-ui/assets/phosphor/book-open-bold.svg");
const MAGNIFYING_GLASS: &str =
    include_str!("../../../kit-ui/assets/phosphor/magnifying-glass-bold.svg");

/// The path data of an icon; empty for a name without one.
pub fn path(name: &str) -> &'static str {
    match name {
        "book-open" => path_data(BOOK_OPEN),
        "magnifying-glass" => path_data(MAGNIFYING_GLASS),
        _ => icons::path(name).unwrap_or_default(),
    }
}

fn path_data(svg: &'static str) -> &'static str {
    svg.split_once(" d=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("", |(path, _)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icons_of_the_screens_have_a_path() {
        for name in ["book-open", "gear-six", "magnifying-glass", "power"] {
            assert!(path(name).starts_with('M'), "{name}");
        }
        assert_eq!(path("unknown"), "");
    }
}
