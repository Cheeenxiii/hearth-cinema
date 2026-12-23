//! The languages of the interface.

// `TRANSLATIONS`, every translation of the interface by its language.
include!(concat!(env!("OUT_DIR"), "/translations.rs"));

/// The translation into a language, in the form QTranslator loads; empty when
/// there is none.
pub fn translation(language: &str) -> &'static [u8] {
    TRANSLATIONS
        .iter()
        .find(|(translated, _)| *translated == language)
        .map_or(&[], |(_, translation)| translation)
}

#[cfg(test)]
mod tests {
    use super::translation;

    #[test]
    fn the_source_text_has_its_plural_forms() {
        assert!(!translation("en").is_empty());
        assert!(translation("tlh").is_empty());
    }
}
