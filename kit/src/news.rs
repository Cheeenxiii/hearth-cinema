//! What a player notices in the versions of an application, as `changelog/`
//! tells it in each language: a section for each version, the newest first,
//! with a part for each application by its name, and parts for them all.

use crate::releases::Version;

/// How the name of an application starts, and no other heading does.
const NAME: &str = "Hearth ";

/// What is new for `application` in the versions that `wanted` accepts, one
/// sentence each, the newest first.
pub fn read(changelog: &str, application: &str, wanted: impl Fn(Version) -> bool) -> Vec<String> {
    let mut is_wanted = false;
    let mut is_its_own = false;
    let mut news = Vec::new();
    for line in changelog.lines() {
        if let Some(version) = line.strip_prefix("## ") {
            is_wanted = version.parse().is_ok_and(&wanted);
            is_its_own = false;
        } else if let Some(name) = line.strip_prefix("### ") {
            is_its_own = name == application || !name.starts_with(NAME);
        } else if let Some(sentence) = line.strip_prefix("- ")
            && is_wanted
            && is_its_own
        {
            news.push(sentence.to_owned());
        }
    }
    news
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGLISH: &str = include_str!("../../changelog/en.md");
    const FRENCH: &str = include_str!("../../changelog/fr.md");

    const SOME: &str = "\
# What is new

- Not of a version.

## 0.3.0

They come out together.

### Hearth Cinema

- Films.

### Hearth Music

- Songs.

### For all

- Smoother.

## 0.2.0

### Hearth Cinema

- Series.
";

    #[test]
    fn an_application_tells_of_itself_and_of_what_all_share()
    -> Result<(), crate::releases::NotAVersion> {
        let first: Version = "0.2.0".parse()?;
        assert_eq!(
            read(SOME, "Hearth Cinema", |_| true),
            ["Films.", "Smoother.", "Series."]
        );
        assert_eq!(
            read(SOME, "Hearth Music", |it| it > first),
            ["Songs.", "Smoother."]
        );
        assert_eq!(read(SOME, "Hearth Cinema", |it| it == first), ["Series."]);
        assert!(read("not a changelog", "Hearth Cinema", |_| true).is_empty());
        Ok(())
    }

    #[test]
    fn a_translation_tells_all_that_the_changelog_does() {
        let shape = |changelog: &str| {
            let versions = changelog
                .lines()
                .filter_map(|line| line.strip_prefix("## "));
            versions
                .filter_map(|name| name.parse::<Version>().ok())
                .flat_map(|version| {
                    ["Hearth Cinema", "Hearth Reader", "Hearth Music"].map(|application| {
                        let news = read(changelog, application, |it| it == version);
                        (version, application, news.len())
                    })
                })
                .collect::<Vec<_>>()
        };
        assert!(!shape(ENGLISH).is_empty());
        assert_eq!(shape(ENGLISH), shape(FRENCH));
    }
}
