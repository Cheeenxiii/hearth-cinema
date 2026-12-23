//! The Phosphor icons that `Hearth.Design` does not have.

/// The path data of an icon; empty for a name without one.
pub fn path(name: &str) -> &'static str {
    match name {
        "arrow-counter-clockwise" => path_data(include_str!(
            "../assets/phosphor/arrow-counter-clockwise-bold.svg"
        )),
        "cards-three" => path_data(include_str!("../assets/phosphor/cards-three-bold.svg")),
        "pause" => path_data(include_str!("../assets/phosphor/pause-fill.svg")),
        _ => "",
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
    fn an_icon_has_a_path() {
        assert!(path("arrow-counter-clockwise").starts_with('M'));
        assert!(path("cards-three").starts_with('M'));
        assert!(path("pause").starts_with('M'));
        assert_eq!(path("unknown"), "");
    }
}
