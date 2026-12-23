//! The Phosphor icons that `Hearth.Design` does not have.

/// The path data of an icon; empty for a name without one.
pub fn path(name: &str) -> &'static str {
    match name {
        "arrow-counter-clockwise" => path_data(include_str!(
            "../assets/phosphor/arrow-counter-clockwise-bold.svg"
        )),
        "broadcast" => path_data(include_str!("../assets/phosphor/broadcast-bold.svg")),
        "cards-three" => path_data(include_str!("../assets/phosphor/cards-three-bold.svg")),
        "magnifying-glass" => {
            path_data(include_str!("../assets/phosphor/magnifying-glass-bold.svg"))
        }
        "pause" => path_data(include_str!("../assets/phosphor/pause-fill.svg")),
        "skip-forward" => path_data(include_str!("../assets/phosphor/skip-forward-fill.svg")),
        "subtitles" => path_data(include_str!("../assets/phosphor/subtitles-fill.svg")),
        "television" => path_data(include_str!(
            "../assets/phosphor/television-simple-bold.svg"
        )),
        "waveform" => path_data(include_str!("../assets/phosphor/waveform-bold.svg")),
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
        for name in [
            "arrow-counter-clockwise",
            "broadcast",
            "cards-three",
            "magnifying-glass",
            "pause",
            "skip-forward",
            "subtitles",
            "television",
            "waveform",
        ] {
            assert!(path(name).starts_with('M'), "{name}");
        }
        assert_eq!(path("unknown"), "");
    }
}
