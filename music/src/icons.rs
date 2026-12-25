//! The Phosphor icons that `Hearth.Design` does not have.

/// The path data of an icon; empty for a name without one.
pub fn path(name: &str) -> &'static str {
    match name {
        "microphone-stage" => {
            path_data(include_str!("../assets/phosphor/microphone-stage-bold.svg"))
        }
        "music-notes" => path_data(include_str!("../assets/phosphor/music-notes-fill.svg")),
        "pause" => path_data(include_str!("../assets/phosphor/pause-fill.svg")),
        "queue" => path_data(include_str!("../assets/phosphor/queue-bold.svg")),
        "repeat" => path_data(include_str!("../assets/phosphor/repeat-bold.svg")),
        "repeat-once" => path_data(include_str!("../assets/phosphor/repeat-once-bold.svg")),
        "shuffle" => path_data(include_str!("../assets/phosphor/shuffle-bold.svg")),
        "skip-back" => path_data(include_str!("../assets/phosphor/skip-back-fill.svg")),
        "skip-forward" => path_data(include_str!("../assets/phosphor/skip-forward-fill.svg")),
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
            "microphone-stage",
            "music-notes",
            "pause",
            "queue",
            "repeat",
            "repeat-once",
            "shuffle",
            "skip-back",
            "skip-forward",
        ] {
            assert!(path(name).starts_with('M'), "{name}");
        }
        assert_eq!(path("unknown"), "");
    }
}
